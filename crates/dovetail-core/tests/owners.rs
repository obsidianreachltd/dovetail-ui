//! Who owns a callback, and so the timers and tasks it starts (M36,
//! D0046).

use std::cell::{Cell, RefCell};

use dovetail_core::{
  BuildContext, Callback, Component, ComponentId, Tree, View, owner, with_owner,
};

thread_local! {
  static PARENT: Cell<Option<ComponentId>> = const { Cell::new(None) };
  static CHILD: Cell<Option<ComponentId>> = const { Cell::new(None) };
  /// The callback the parent made in its build.
  static MADE: RefCell<Option<Callback<()>>> = const { RefCell::new(None) };
  /// The callback the child made in its build.
  static CHILD_MADE: RefCell<Option<Callback<()>>> = const { RefCell::new(None) };
  /// The owner each call saw.
  static SEEN: RefCell<Vec<Option<ComponentId>>> = const { RefCell::new(Vec::new()) };
}

fn seen() -> Vec<Option<ComponentId>> {
  SEEN.with_borrow_mut(std::mem::take)
}

fn note(_: ()) {
  SEEN.with_borrow_mut(|s| s.push(owner()));
}

struct Parent;

impl Component for Parent {
  type Props = ();

  fn build(
    (): &(),
    cx: &mut BuildContext<'_>,
  ) -> View {
    PARENT.set(Some(cx.id()));
    let on_click = Callback::new(note);
    MADE.set(Some(on_click.clone()));
    View::component::<Child>(on_click)
  }
}

struct Child;

impl Component for Child {
  type Props = Callback<()>;

  fn build(
    on_click: &Callback<()>,
    cx: &mut BuildContext<'_>,
  ) -> View {
    CHILD.set(Some(cx.id()));
    assert_eq!(owner(), Some(cx.id()), "a build runs as its component");
    // The child wraps the parent's handler, as a button does.
    let on_click = on_click.clone();
    CHILD_MADE.set(Some(Callback::new(move |()| {
      note(());
      on_click.call(());
      note(());
    })));
    View::Empty
  }
}

fn mounted() -> (Tree, ComponentId, ComponentId) {
  let mut tree = Tree::new();
  tree.mount(View::component::<Parent>(()));
  (tree, PARENT.get().unwrap(), CHILD.get().unwrap())
}

#[test]
fn a_callback_made_in_a_build_runs_as_its_component() {
  let (_tree, parent, _) = mounted();
  assert_eq!(owner(), None, "no owner outside a build");
  let made = MADE.with_borrow(|m| m.clone().unwrap());
  assert_eq!(made.owner(), Some(parent));
  made.call(());
  assert_eq!(seen(), [Some(parent)]);
  assert_eq!(owner(), None, "the owner is put back");
}

#[test]
fn a_callback_passed_to_a_child_runs_as_the_parent() {
  let (_tree, parent, child) = mounted();
  let wrapper = CHILD_MADE.with_borrow(|m| m.clone().unwrap());
  assert_eq!(wrapper.owner(), Some(child));
  wrapper.call(());
  // The child's code, then the parent's, then the child's again.
  assert_eq!(seen(), [Some(child), Some(parent), Some(child)]);
  assert_eq!(owner(), None);
}

#[test]
fn a_callback_made_while_another_runs_has_its_owner() {
  let (_tree, parent, _) = mounted();
  let later = RefCell::new(None);
  let made = MADE.with_borrow(|m| m.clone().unwrap());
  // As a click handler, running as its owner, makes a timer's callback.
  with_owner(made.owner(), || {
    *later.borrow_mut() = Some(Callback::new(note));
  });
  let later = later.into_inner().unwrap();
  assert_eq!(later.owner(), Some(parent));
  later.call(());
  assert_eq!(seen(), [Some(parent)]);
}

#[test]
fn a_callback_with_no_owner_runs_with_none_inside_a_build() {
  let free = Callback::new(note);
  assert_eq!(free.owner(), None);
  let (_tree, parent, _) = mounted();
  with_owner(Some(parent), || free.call(()));
  assert_eq!(seen(), [None]);
}

#[test]
fn with_owner_nests_and_puts_each_owner_back() {
  let (_tree, parent, child) = mounted();
  with_owner(Some(parent), || {
    assert_eq!(owner(), Some(parent));
    with_owner(Some(child), || assert_eq!(owner(), Some(child)));
    assert_eq!(owner(), Some(parent));
    with_owner(None, || assert_eq!(owner(), None));
    assert_eq!(owner(), Some(parent));
  });
  assert_eq!(owner(), None);
}

#[test]
fn a_panic_in_a_callback_puts_the_owner_back() {
  let (_tree, parent, _) = mounted();
  let broken = with_owner(Some(parent), || {
    Callback::new(|()| panic!("broken on purpose"))
  });
  let result =
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| broken.call(())));
  assert!(result.is_err());
  assert_eq!(owner(), None, "the owner is put back after a panic");
}

#[test]
fn a_panic_in_a_build_puts_the_owner_back() {
  struct Broken;
  impl Component for Broken {
    type Props = ();
    fn build(
      (): &(),
      _: &mut BuildContext<'_>,
    ) -> View {
      panic!("broken on purpose")
    }
  }
  let result = std::panic::catch_unwind(|| {
    let mut tree = Tree::new();
    tree.mount(View::component::<Broken>(()));
  });
  assert!(result.is_err());
  assert_eq!(owner(), None);
}

#[test]
fn element_handlers_run_as_the_component_that_made_them() {
  use dovetail_core::{
    KeyEvent, KeyHandler, PointerEvent, PointerHandler, PointerKind,
  };
  let (_tree, parent, _) = mounted();
  let (key, pointer) = with_owner(Some(parent), || {
    (
      KeyHandler::new(|_| {
        note(());
        true
      }),
      PointerHandler::new(|_| note(())),
    )
  });
  assert!(key.handle(&KeyEvent::character('a')));
  pointer.handle(&PointerEvent::new(PointerKind::Down, 1.0, 1.0));
  assert_eq!(seen(), [Some(parent), Some(parent)]);
  assert_eq!(owner(), None);
}
