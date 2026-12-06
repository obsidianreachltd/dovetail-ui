//! M32 step 6: splitters between docked panels show a double arrow, move
//! with keys, share equally on a double-click, and tell assistive tools
//! which way they run and where they are; a dragged tab shows a closed
//! hand.

extern crate dovetail_core as dovetail;

use std::cell::Cell;

use dovetail::{
  AccessAction, CursorIcon, Modifiers, NamedKey, PointerButton, Role, View,
  use_state,
};
use dovetail_docking::{
  Axis, Dock, DockArea, DockLayout, Node, PanelInfo, TabStack,
};
use dovetail_macros::{component, ui};
use dovetail_session::Request;
use dovetail_testing::{TestUi, role};

thread_local! {
  static DOCK: Cell<Option<Dock>> = const { Cell::new(None) };
}

/// Board, and Inspector with Console behind it, half each, side by side
/// or one above the other.
#[component]
fn App(axis: Axis) -> View {
  let dock = use_state(|| {
    Dock::new(
      vec![
        PanelInfo::new("board", "Board"),
        PanelInfo::new("inspector", "Inspector"),
        PanelInfo::new("console", "Console"),
      ],
      DockLayout::new(Node::split(
        axis,
        vec![
          (0.5, Node::Tabs(TabStack::one("board"))),
          (0.5, Node::Tabs(TabStack::of(&["inspector", "console"]))),
        ],
      )),
      |id| View::text(id.to_string()),
    )
  })
  .get();
  DOCK.set(Some(dock));
  ui! { DockArea { dock: dock } }
}

fn app(axis: Axis) -> TestUi {
  TestUi::new(ui! { App { axis: axis } })
}

/// The first part's share of the split.
fn first_share() -> f32 {
  let dock = DOCK.get().expect("built");
  match dock.layout().root {
    Some(Node::Split(split)) => split.parts()[0].0,
    other => panic!("not a split: {other:?}"),
  }
}

fn splitter() -> dovetail_testing::Find {
  role(Role::Splitter).label("Resize Board and Inspector")
}

/// The window is 800 wide: less the dock's edges and the splitter, the
/// two parts share 782 logical pixels.
const FREE: f32 = 800.0 - 6.0 * 3.0;

fn near(
  a: f32,
  b: f32,
) -> bool {
  (a - b).abs() < 1e-4
}

#[test]
fn a_splitter_shows_a_double_arrow_along_the_way_it_moves() {
  let mut ui = app(Axis::Horizontal);
  assert_eq!(ui.cursor_over(splitter()), CursorIcon::ColResize);
  assert_eq!(
    ui.cursor_over(role(Role::TabPanel).label("Board")),
    CursorIcon::Default
  );
  let mut ui = app(Axis::Vertical);
  assert_eq!(ui.cursor_over(splitter()), CursorIcon::RowResize);
}

#[test]
fn a_dragged_splitter_keeps_its_cursor_when_the_pointer_runs_ahead() {
  let mut ui = app(Axis::Horizontal);
  let at = ui.find(splitter()).centre();
  ui.pointer_down(at, PointerButton::Primary, Modifiers::default());
  // Far past where the splitter can go.
  ui.move_to((790.0, at.y), Modifiers::default());
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::ColResize));
  ui.pointer_up(PointerButton::Primary, Modifiers::default());
  assert!(first_share() > 0.9, "moved to its most: {}", first_share());
}

#[test]
fn arrow_keys_home_and_end_move_a_focused_splitter() {
  let mut ui = app(Axis::Horizontal);
  ui.focus(splitter());
  assert!(ui.find(splitter()).is_focused(), "a splitter takes focus");
  ui.key(NamedKey::ArrowRight);
  assert!(near(first_share(), 0.5 + 16.0 / FREE), "{}", first_share());
  ui.key(NamedKey::ArrowLeft);
  ui.key(NamedKey::ArrowLeft);
  assert!(near(first_share(), 0.5 - 16.0 / FREE), "{}", first_share());
  ui.key(NamedKey::Home);
  assert!(near(first_share(), 48.0 / FREE), "least: {}", first_share());
  ui.key(NamedKey::End);
  assert!(
    near(first_share(), 1.0 - 48.0 / FREE),
    "most: {}",
    first_share()
  );
  // Up and Down are for splitters between rows.
  ui.key(NamedKey::ArrowUp);
  assert!(near(first_share(), 1.0 - 48.0 / FREE));
}

#[test]
fn a_double_click_shares_the_space_equally_again() {
  let mut ui = app(Axis::Vertical);
  ui.focus(splitter());
  ui.key(NamedKey::ArrowDown);
  ui.key(NamedKey::ArrowDown);
  assert!(first_share() > 0.5);
  ui.double_click(splitter());
  assert!(near(first_share(), 0.5), "{}", first_share());
}

#[test]
fn assistive_tools_read_which_way_and_where_and_move_it() {
  let mut ui = app(Axis::Horizontal);
  let found = ui.find(splitter());
  let node = found.node();
  assert_eq!(node.orientation, Some(dovetail::Axis::Vertical));
  match node.numeric {
    Some(dovetail_session::Numeric::Range { value, min, max, .. }) => {
      assert!(near(value, 50.0), "{value}");
      assert!(near(min, 48.0 / FREE * 100.0), "{min}");
      assert!(near(max, 100.0 - 48.0 / FREE * 100.0), "{max}");
    },
    other => panic!("no range: {other:?}"),
  }
  assert!(node.actions.increment && node.actions.decrement);
  let key = node.key.clone().expect("an element");
  ui.session_mut()
    .carry_out(Request::Edit(key.clone(), AccessAction::Increment));
  ui.update();
  assert!(near(first_share(), 0.5 + 16.0 / FREE), "{}", first_share());
  ui.session_mut()
    .carry_out(Request::Edit(key, AccessAction::SetNumber(25.0)));
  ui.update();
  assert!(near(first_share(), 0.25), "{}", first_share());
}

#[test]
fn a_dragged_tab_shows_a_closed_hand() {
  let mut ui = app(Axis::Horizontal);
  let at = ui.find(role(Role::Tab).label("Board")).centre();
  assert_eq!(
    ui.cursor_over(role(Role::Tab).label("Board")),
    CursorIcon::Default
  );
  ui.pointer_down(at, PointerButton::Primary, Modifiers::default());
  ui.move_to((at.x + 30.0, at.y + 30.0), Modifiers::default());
  assert!(ui.dragging());
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Grabbing));
  ui.key(NamedKey::Escape);
  assert!(!ui.dragging());
}

/// The background of the element `search` finds, as laid out.
fn background(
  ui: &TestUi,
  search: dovetail_testing::Find,
) -> dovetail::Color {
  let key = ui
    .find(search)
    .node()
    .key
    .clone()
    .expect("an element");
  ui.layout()
    .element(&key)
    .expect("laid out")
    .style
    .background
}

#[test]
fn splitters_and_tabs_light_up_under_the_pointer() {
  let mut ui = app(Axis::Horizontal);
  // A tab that is not chosen.
  let tab = || role(Role::Tab).label("Console");
  let line = background(&ui, splitter());
  let dim_tab = background(&ui, tab());
  ui.hover(splitter());
  ui.advance(std::time::Duration::from_secs(1));
  assert_ne!(background(&ui, splitter()), line, "lit");
  ui.hover(tab());
  ui.advance(std::time::Duration::from_secs(1));
  assert_eq!(background(&ui, splitter()), line, "dim again");
  assert_ne!(background(&ui, tab()), dim_tab, "the tab is lit");
  ui.leave();
  assert_eq!(background(&ui, tab()), dim_tab);
}

#[test]
fn a_tab_bar_button_deepens_while_pressed() {
  let mut ui = app(Axis::Horizontal);
  // Board's stack's button: each stack has one.
  let found = ui.find_all(role(Role::Button).label("Float"))[0].clone();
  let key = found.node().key.clone().expect("an element");
  let at = found.centre();
  let fill = |ui: &TestUi| {
    ui.layout()
      .element(&key)
      .expect("laid out")
      .style
      .background
  };
  let dim = fill(&ui);
  ui.move_to(at, Modifiers::default());
  let lit = fill(&ui);
  assert_ne!(lit, dim, "lit");
  ui.pointer_down(at, PointerButton::Primary, Modifiers::default());
  assert_ne!(fill(&ui), lit, "pressed");
  // Off it with the button held, so letting go does not float the panel.
  ui.hover(role(Role::TabPanel).label("Board"));
  assert_eq!(fill(&ui), dim, "neither pressed nor lit");
  ui.pointer_up(PointerButton::Primary, Modifiers::default());
  assert_eq!(
    ui.find_all(role(Role::Button).label("Float"))
      .len(),
    2,
    "still docked"
  );
}
