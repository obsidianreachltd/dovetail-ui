//! M32 step 16: a dock tab dragged out of its tab bar tears off into a
//! floating window that follows the pointer, docks again where it is let go
//! over a tab bar or a panel, stays floating outside the window, and goes
//! back with Escape. A tab's menu floats and docks it from the keyboard.

extern crate dovetail_core as dovetail;

use std::cell::Cell;

use dovetail::{
  DragEnd, KeyEvent, Modifiers, NamedKey, PointerButton, Role, View, use_state,
};
use dovetail_docking::{
  Axis, Dock, DockArea, DockLayout, Node, PanelInfo, StackAt, TabStack,
};
use dovetail_macros::{component, ui};
use dovetail_testing::{TestUi, role};

thread_local! {
  static DOCK: Cell<Option<Dock>> = const { Cell::new(None) };
}

/// Board on the left; Inspector with Console behind it on the right.
#[component]
fn App() -> View {
  let dock = use_state(|| {
    Dock::new(
      vec![
        PanelInfo::new("board", "Board"),
        PanelInfo::new("inspector", "Inspector"),
        PanelInfo::new("console", "Console"),
      ],
      start(),
      |id| View::text(id.to_string()),
    )
  })
  .get();
  DOCK.set(Some(dock));
  ui! { DockArea { dock: dock } }
}

fn start() -> DockLayout {
  DockLayout::new(Node::split(
    Axis::Horizontal,
    vec![
      (0.5, Node::Tabs(TabStack::one("board"))),
      (0.5, Node::Tabs(TabStack::of(&["inspector", "console"]))),
    ],
  ))
}

fn dock() -> Dock {
  DOCK.get().expect("built")
}

/// Where `panel` is now.
fn at(panel: &str) -> Option<StackAt> {
  dock().layout().find(panel).map(|(at, _)| at)
}

fn floating(panel: &str) -> bool {
  matches!(at(panel), Some(StackAt::Floating(_)))
}

/// Presses on `panel`'s tab, and moves the pointer to `to` in steps,
/// holding the button.
fn drag_tab(
  ui: &mut TestUi,
  panel: &str,
  to: (f32, f32),
) {
  let from = ui.find(role(Role::Tab).label(panel)).centre();
  let none = Modifiers::default();
  ui.pointer_down(from, PointerButton::Primary, none);
  for i in 1..=6u8 {
    let t = f32::from(i) / 6.0;
    let p = (from.x + (to.0 - from.x) * t, from.y + (to.1 - from.y) * t);
    ui.move_to(p, none);
  }
}

fn let_go(ui: &mut TestUi) {
  ui.pointer_up(PointerButton::Primary, Modifiers::default());
}

#[test]
fn a_tab_dragged_out_of_its_bar_tears_off_into_a_window_that_follows() {
  let mut ui = TestUi::new(ui! { App {} });
  let board = ui
    .find(role(Role::TabPanel).label("Board"))
    .centre();
  drag_tab(&mut ui, "Console", (board.x, board.y));
  assert!(ui.dragging());
  assert!(floating("console"), "torn off while still dragged");
  assert!(
    ui.windows().iter().any(|w| w.title == "Console"),
    "its window is open: {:?}",
    ui.windows()
  );
  assert!(
    ui.windows()
      .iter()
      .all(|w| w.keep_in_front && !w.modal),
    "it stays in front of the main window, which still takes input"
  );
  // Let go outside the window: it stays floating there.
  ui.move_to((-60.0, board.y), Modifiers::default());
  let_go(&mut ui);
  assert!(matches!(ui.drag_end(), Some(DragEnd::Outside { .. })));
  assert!(floating("console"));
}

#[test]
fn a_torn_off_tab_let_go_over_a_panel_joins_its_tabs() {
  let mut ui = TestUi::new(ui! { App {} });
  let board = ui
    .find(role(Role::TabPanel).label("Board"))
    .centre();
  drag_tab(&mut ui, "Console", (board.x, board.y));
  assert!(floating("console"), "torn off while still dragged");
  let_go(&mut ui);
  assert_eq!(ui.drag_end(), Some(DragEnd::Dropped));
  assert_eq!(at("console"), at("board"));
  assert!(dock().layout().floating.is_empty(), "its window went");
}

#[test]
fn a_tab_moved_along_its_own_bar_does_not_tear_off() {
  let mut ui = TestUi::new(ui! { App {} });
  let console = ui.find(role(Role::Tab).label("Console"));
  // Onto the right half of Console's tab: Inspector goes after it.
  let to = (
    console.centre().x + console.node().bounds.expect("laid out").width / 4.0,
    console.centre().y,
  );
  drag_tab(&mut ui, "Inspector", to);
  assert!(!floating("inspector"));
  let_go(&mut ui);
  assert_eq!(ui.drag_end(), Some(DragEnd::Dropped));
  assert!(!floating("inspector"));
  let layout = dock().layout();
  let (stack, _) = layout.find("console").expect("there");
  let tabs = layout.tabs(&stack).expect("a stack");
  assert_eq!(
    tabs.panels(),
    [
      "console".to_string(),
      "inspector".into()
    ]
  );
}

#[test]
fn a_torn_off_tab_docks_where_it_is_let_go_over_a_tab_bar() {
  let mut ui = TestUi::new(ui! { App {} });
  let board = ui
    .find(role(Role::TabPanel).label("Board"))
    .centre();
  let board_tab = ui.find(role(Role::Tab).label("Board")).centre();
  drag_tab(&mut ui, "Console", (board.x, board.y));
  assert!(floating("console"));
  // On to Board's tab bar, past its tab.
  ui.move_to((board_tab.x + 60.0, board_tab.y), Modifiers::default());
  let_go(&mut ui);
  assert_eq!(ui.drag_end(), Some(DragEnd::Dropped));
  assert!(!floating("console"));
  assert_eq!(at("console"), at("board"));
  assert!(dock().layout().floating.is_empty(), "its window went");
}

#[test]
fn escape_puts_a_torn_off_tab_back() {
  let mut ui = TestUi::new(ui! { App {} });
  let board = ui
    .find(role(Role::TabPanel).label("Board"))
    .centre();
  drag_tab(&mut ui, "Console", (board.x, board.y));
  assert!(floating("console"));
  ui.key(NamedKey::Escape);
  assert!(!ui.dragging());
  assert_eq!(dock().layout().to_text(), start().to_text());
}

#[test]
fn a_tabs_menu_floats_it_and_docks_it_again() {
  let mut ui = TestUi::new(ui! { App {} });
  // Shift+F10 on a focused tab opens its menu.
  ui.click(role(Role::Tab).label("Console"));
  ui.press(
    KeyEvent::named(NamedKey::F10)
      .with_modifiers(Modifiers { shift: true, ..Modifiers::default() }),
  );
  ui.find(role(Role::Menu).label("Tab"));
  ui.click(role(Role::MenuItem).label("Float"));
  assert!(floating("console"));
  // In the floating window, the menu docks it.
  let w = ui.window_titled("Console");
  ui.switch_to(w);
  ui.right_click(role(Role::Tab).label("Console"));
  ui.key(NamedKey::Enter);
  ui.switch_to_main();
  assert!(!floating("console"));
}
