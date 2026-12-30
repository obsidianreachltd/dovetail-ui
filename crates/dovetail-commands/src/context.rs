//! Context menus (M15, D0021): a menu of commands opened where the user
//! right-clicks, or with the Menu key or Shift+F10.

use dovetail::{
  Callback, Children, Element, ElementKind, KeyHandler, Layer, Point, Signal,
  Style, View, use_state,
};
use dovetail_locale::tr;
use dovetail_macros::component;

use crate::commands::Commands;
use crate::menu::{Drawn, OpenMenu};
use crate::views::MenuItem;

/// Gives what is inside it a menu of commands. A right-click inside opens
/// it at the pointer, and the Menu key or Shift+F10 opens it below the
/// focused element.
///
/// The items are the same [`MenuItem`]s as a [`crate::MenuBar`]'s, with
/// the commands' names and shortcuts. Disabled commands are greyed out and
/// cannot be chosen. In the open menu the arrow keys move the highlight,
/// Enter chooses, and Escape or a click outside closes it. Right opens a
/// submenu and Left closes it; right to left, the two swap.
#[component]
pub fn ContextMenu(
  commands: Commands,
  items: Vec<MenuItem>,
  #[prop(into, default = tr!("context-menu"))] label: String,
  children: Children,
) -> View {
  let open = use_state(|| None::<(f32, f32)>);
  let state = OpenMenu::new();
  let mut inside: Vec<View> = children;
  if let Some(at) = open.get() {
    inside.extend(menu(commands, &items, &label, at, open, state));
  }
  Element::new(ElementKind::Box)
    .on_context_menu(Callback::new(move |at: Point| {
      state.start(commands, None);
      open.set(Some(at.into()));
    }))
    .children(inside)
    .into()
}

/// The open menu at (`x`, `y`) in the window, and a backdrop behind it
/// that closes it.
fn menu(
  commands: Commands,
  items: &[MenuItem],
  label: &str,
  (x, y): (f32, f32),
  open: Signal<Option<(f32, f32)>>,
  state: OpenMenu,
) -> [View; 2] {
  let close = Callback::new(move |()| open.set(None));
  let drawn = Drawn { commands, state, close: close.clone() };
  let direction = dovetail_locale::layout_direction();
  let keys = {
    let (items, drawn) = (items.to_vec(), drawn.clone());
    KeyHandler::new(move |event| {
      drawn.key(&items, &dovetail_locale::mirror_key(event, direction))
    })
  };
  let backdrop: View = Element::new(ElementKind::Box)
    .style(Style {
      layer: Some(Layer::Fill),
      ..Style::default()
    })
    .on_press(close)
    .into();
  let panel = drawn.panel(items, label, Layer::At(x, y), keys);
  [backdrop, panel.into()]
}
