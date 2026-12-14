//! Views: what a component's build returns.

use std::any::{Any, TypeId};
use std::fmt;
use std::rc::Rc;

use crate::element::Element;
use crate::reactive::{ComponentId, Owned};
use crate::tree::BuildContext;

/// A reusable part of a UI.
///
/// A component has typed properties, its [`Component::Props`], and builds a
/// [`View`] from them. It keeps state between builds with
/// [`BuildContext::use_state`]. Built-in and third-party components use this
/// same trait.
///
/// `#[component]` writes this for a function. By hand it looks like this:
///
/// ```
/// use dovetail_core::{BuildContext, Component, Tree, View};
///
/// #[derive(PartialEq)]
/// struct GreetingProps {
///   name: String,
/// }
///
/// struct Greeting;
///
/// impl Component for Greeting {
///   type Props = GreetingProps;
///
///   fn build(props: &GreetingProps, _: &mut BuildContext<'_>) -> View {
///     View::text(format!("Hello, {}", props.name))
///   }
/// }
///
/// let mut tree = Tree::new();
/// tree.mount(View::component::<Greeting>(GreetingProps { name: "Ada".into() }));
/// assert_eq!(tree.output(tree.root().unwrap()), Some(&View::text("Hello, Ada")));
/// ```
pub trait Component: 'static {
  /// The component's inputs. Children are passed as a property of type
  /// [`Children`]. A component is built again only when its properties
  /// change, or when state it read changes.
  type Props: PartialEq + 'static;

  /// Builds the component's view.
  fn build(
    props: &Self::Props,
    cx: &mut BuildContext<'_>,
  ) -> View;
}

/// The views a component receives as children.
pub type Children = Vec<View>;

/// Tells items in a list apart, so each keeps its component instance and
/// state when the list changes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ViewKey(KeyValue);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum KeyValue {
  Number(u64),
  Text(Rc<str>),
}

impl ViewKey {
  /// The number the key was made from, if it was made from one (M16).
  pub fn number(&self) -> Option<u64> {
    match &self.0 {
      KeyValue::Number(n) => Some(*n),
      KeyValue::Text(_) => None,
    }
  }

  /// The text the key was made from, if it was made from text (M16).
  pub fn text(&self) -> Option<&str> {
    match &self.0 {
      KeyValue::Number(_) => None,
      KeyValue::Text(t) => Some(t),
    }
  }
}

impl From<u64> for ViewKey {
  fn from(value: u64) -> Self {
    ViewKey(KeyValue::Number(value))
  }
}

impl From<u32> for ViewKey {
  fn from(value: u32) -> Self {
    ViewKey(KeyValue::Number(value.into()))
  }
}

impl From<usize> for ViewKey {
  fn from(value: usize) -> Self {
    ViewKey(KeyValue::Number(value as u64))
  }
}

impl From<&str> for ViewKey {
  fn from(value: &str) -> Self {
    ViewKey(KeyValue::Text(value.into()))
  }
}

impl From<String> for ViewKey {
  fn from(value: String) -> Self {
    ViewKey(KeyValue::Text(value.into()))
  }
}

/// A description of part of a UI. Cheap to clone.
///
/// A component's build returns one. Lists are fragments, and a key keeps
/// each item's state when the list changes:
///
/// ```
/// use dovetail_core::{BuildContext, Component, Tree, View};
///
/// struct Item;
///
/// impl Component for Item {
///   type Props = String;
///
///   fn build(name: &String, _: &mut BuildContext<'_>) -> View {
///     View::text(name.as_str())
///   }
/// }
///
/// struct List;
///
/// impl Component for List {
///   type Props = Vec<String>;
///
///   fn build(names: &Vec<String>, _: &mut BuildContext<'_>) -> View {
///     View::fragment([
///       View::when(names.is_empty(), || View::text("No layers")),
///       View::fragment(names.iter().map(|name| {
///         View::component::<Item>(name.clone()).keyed(name.as_str())
///       })),
///     ])
///   }
/// }
///
/// let mut tree = Tree::new();
/// tree.mount(View::component::<List>(vec!["Top".into(), "Bottom".into()]));
/// let items = tree.children(tree.root().unwrap());
/// assert_eq!(items.len(), 2);
/// assert_eq!(tree.output(items[1]), Some(&View::text("Bottom")));
/// ```
#[derive(Clone, PartialEq, Debug, Default)]
pub enum View {
  /// Nothing.
  #[default]
  Empty,
  /// Plain text.
  Text(Rc<str>),
  /// An image or icon (M17), placed as text is.
  Picture(crate::Picture),
  /// A box that layout places and painting draws.
  Element(Rc<Element>),
  /// A component with its properties.
  Component(ComponentView),
  /// Several views in order, for example a list.
  Fragment(Rc<[View]>),
}

impl View {
  /// A text view.
  pub fn text(text: impl Into<Rc<str>>) -> View {
    View::Text(text.into())
  }

  /// A component view with its properties.
  pub fn component<C: Component>(props: C::Props) -> View {
    View::Component(ComponentView {
      type_id: TypeId::of::<C>(),
      type_name: std::any::type_name::<C>(),
      key: None,
      props: Rc::new(props),
      build: build_erased::<C>,
      props_eq: props_eq_erased::<C>,
    })
  }

  /// Several views in order.
  pub fn fragment(views: impl IntoIterator<Item = View>) -> View {
    View::Fragment(views.into_iter().collect())
  }

  /// Gives a component view a key. A key has no effect on other views.
  pub fn keyed(
    self,
    key: impl Into<ViewKey>,
  ) -> View {
    match self {
      View::Component(mut c) => {
        c.key = Some(key.into());
        View::Component(c)
      },
      other => other,
    }
  }

  /// Shows a view only when `condition` is true.
  pub fn when(
    condition: bool,
    view: impl FnOnce() -> View,
  ) -> View {
    if condition { view() } else { View::Empty }
  }
}

impl From<&str> for View {
  fn from(text: &str) -> Self {
    View::text(text)
  }
}

impl From<String> for View {
  fn from(text: String) -> Self {
    View::text(text)
  }
}

/// A component and its properties, with its type erased.
#[derive(Clone)]
pub struct ComponentView {
  pub(crate) type_id: TypeId,
  type_name: &'static str,
  pub(crate) key: Option<ViewKey>,
  pub(crate) props: Rc<dyn Any>,
  pub(crate) build: fn(&dyn Any, &mut BuildContext<'_>) -> View,
  props_eq: fn(&dyn Any, &dyn Any) -> bool,
}

impl ComponentView {
  /// The component's type name, for messages and debugging.
  pub fn type_name(&self) -> &'static str {
    self.type_name
  }

  /// The component's key, if it has one.
  pub fn key(&self) -> Option<&ViewKey> {
    self.key.as_ref()
  }

  /// The properties, if the component is of type `C`.
  pub fn props<C: Component>(&self) -> Option<&C::Props> {
    self.props.downcast_ref()
  }

  pub(crate) fn same_props(
    &self,
    other: &ComponentView,
  ) -> bool {
    self.type_id == other.type_id
      && (self.props_eq)(&*self.props, &*other.props)
  }
}

impl PartialEq for ComponentView {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    self.key == other.key && self.same_props(other)
  }
}

impl fmt::Debug for ComponentView {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    let mut d = f.debug_struct(self.type_name);
    if let Some(key) = &self.key {
      d.field("key", key);
    }
    d.finish_non_exhaustive()
  }
}

fn build_erased<C: Component>(
  props: &dyn Any,
  cx: &mut BuildContext<'_>,
) -> View {
  let props = props
    .downcast_ref::<C::Props>()
    .expect("properties match the component type");
  C::build(props, cx)
}

fn props_eq_erased<C: Component>(
  a: &dyn Any,
  b: &dyn Any,
) -> bool {
  match (a.downcast_ref::<C::Props>(), b.downcast_ref::<C::Props>()) {
    (Some(a), Some(b)) => a == b,
    _ => false,
  }
}

/// A typed event handler. A child component calls it to send a value to
/// the component that gave it.
///
/// A callback belongs to the component that was its [`owner`] when it was
/// made: the one building, or the owner of the callback running then. It
/// runs as that component, so the timers and tasks it starts end when that
/// component is removed (D0046).
///
/// Two callbacks are equal only if they are the same handler, so a parent
/// that makes a new handler in each build also builds its child again.
///
/// ```
/// use dovetail_core::{BuildContext, Callback, Component, Element, ElementKind};
/// use dovetail_core::{Role, Tree, View};
///
/// // A child that sends 1 to its parent when it is pressed.
/// struct AddOne;
///
/// impl Component for AddOne {
///   type Props = Callback<u32>;
///
///   fn build(on_add: &Callback<u32>, _: &mut BuildContext<'_>) -> View {
///     let on_add = on_add.clone();
///     Element::new(ElementKind::Box)
///       .role(Role::Button)
///       .on_press(Callback::new(move |()| on_add.call(1)))
///       .children([View::text("Add one")])
///       .into()
///   }
/// }
///
/// struct Total;
///
/// impl Component for Total {
///   type Props = ();
///
///   fn build(_: &(), cx: &mut BuildContext<'_>) -> View {
///     let total = cx.use_state(|| 0);
///     View::fragment([
///       View::text(format!("Total: {}", total.get())),
///       View::component::<AddOne>(Callback::new(move |n: u32| {
///         total.update(|t| *t += n);
///       })),
///     ])
///   }
/// }
///
/// let mut tree = Tree::new();
/// tree.mount(View::component::<Total>(()));
/// let root = tree.root().unwrap();
/// // Press the button, as a window does on a click.
/// let add = tree.children(root)[0];
/// let Some(View::Element(button)) = tree.output(add) else { panic!() };
/// button.on_press.as_ref().unwrap().call(());
/// tree.update();
/// let Some(View::Fragment(parts)) = tree.output(root) else { panic!() };
/// assert_eq!(parts[0], View::text("Total: 1"));
/// ```
///
/// [`owner`]: crate::owner
pub struct Callback<T>(Rc<Owned<dyn Fn(T)>>);

impl<T> Callback<T> {
  /// A callback that runs `handler`, owned by the component that is the
  /// [`owner`](crate::owner) now.
  pub fn new(handler: impl Fn(T) + 'static) -> Self {
    Callback(Rc::new(Owned::new(handler)))
  }

  /// Sends `value` to the handler, which runs as the callback's owner.
  pub fn call(
    &self,
    value: T,
  ) {
    self.0.with(|run| run(value));
  }

  /// The component this callback belongs to, if any.
  pub fn owner(&self) -> Option<ComponentId> {
    self.0.owner
  }
}

impl<T> Clone for Callback<T> {
  fn clone(&self) -> Self {
    Callback(Rc::clone(&self.0))
  }
}

impl<T> PartialEq for Callback<T> {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    Rc::ptr_eq(&self.0, &other.0)
  }
}

impl<T> fmt::Debug for Callback<T> {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str("Callback")
  }
}

impl<T, F: Fn(T) + 'static> From<F> for Callback<T> {
  fn from(handler: F) -> Self {
    Callback::new(handler)
  }
}
