//! Panels added to a dock and removed from it while it runs.

extern crate dovetail_core as dovetail;

use std::cell::Cell;

use dovetail::{Role, View, use_state};
use dovetail_docking::{
  Axis, Dock, DockArea, DockLayout, Node, PanelInfo, Place, Side, StackAt,
  TabStack,
};
use dovetail_macros::{component, ui};
use dovetail_testing::{TestUi, role, text};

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
      DockLayout::new(Node::split(
        Axis::Horizontal,
        vec![
          (0.7, Node::Tabs(TabStack::one("board"))),
          (0.3, Node::Tabs(TabStack::of(&["inspector", "console"]))),
        ],
      )),
      |id| View::text(format!("{id} content")),
    )
  })
  .get();
  DOCK.set(Some(dock));
  ui! { DockArea { dock: dock } }
}

fn start() -> (TestUi, Dock) {
  let ui = TestUi::new(ui! { App {} });
  (ui, DOCK.get().expect("built"))
}

/// Last in the stack that holds `panel`.
fn after(
  dock: Dock,
  panel: &str,
) -> Place {
  let (stack, _) = dock.layout().find(panel).expect("there");
  Place::Tabs { stack, index: usize::MAX }
}

fn sheet() -> PanelInfo {
  PanelInfo::new("sheet", "Sheet")
}

#[test]
fn an_added_panel_is_shown_and_the_others_stay() {
  let (mut ui, dock) = start();
  dock.activate("console");
  assert!(dock.add_panel(sheet(), after(dock, "board")));
  ui.update();
  assert!(ui.has(role(Role::Tab).label("Sheet")));
  assert!(ui.has(text("sheet content")));
  assert!(ui.has(text("console content")), "still the tab shown");
  let layout = dock.layout();
  assert_eq!(layout.panels(), ["board", "sheet", "inspector", "console"]);
  let Some(Node::Split(split)) = &layout.root else {
    panic!("a split: {layout:?}");
  };
  assert!((split.parts()[0].0 - 0.7).abs() < 0.001, "sizes stay");

  // A later change keeps it.
  dock.activate("inspector");
  assert!(dock.layout().find("sheet").is_some());
}

#[test]
fn a_panel_that_is_there_is_not_added_again() {
  let (_ui, dock) = start();
  let before = dock.layout();
  let again = PanelInfo::new("console", "Other");
  assert!(!dock.add_panel(again, Place::Edge(Side::Left)));
  assert_eq!(dock.layout(), before);
  assert_eq!(dock.title("console"), "Console");
}

#[test]
fn a_place_that_is_not_there_gives_the_first_stack() {
  let (_ui, dock) = start();
  let gone = Place::Beside { stack: vec![7], side: Side::Top };
  assert!(dock.add_panel(sheet(), gone));
  let layout = dock.layout();
  let (at, _) = layout.find("sheet").expect("added");
  assert_eq!(at, StackAt::Docked(vec![0]));
  assert_eq!(layout.tabs(&at).unwrap().active_panel(), "sheet");
}

#[test]
fn a_removed_panel_goes_and_stays_away() {
  let (mut ui, dock) = start();
  assert!(dock.remove_panel("board"));
  assert!(!dock.remove_panel("board"), "it is gone");
  ui.update();
  assert!(!ui.has(role(Role::Tab).label("Board")));
  dock.activate("console");
  // An old layout does not bring it back, and nor does a move.
  let mut old = dock.layout();
  old.move_panel("board", Place::Edge(Side::Left));
  dock.set_layout(old);
  dock.move_panel("board", Place::Edge(Side::Left));
  assert_eq!(dock.layout().panels(), ["inspector", "console"]);
  assert!(
    matches!(dock.layout().root, Some(Node::Tabs(_))),
    "the split went"
  );
}

#[test]
fn a_floating_panel_opens_and_closes_its_window() {
  let (mut ui, dock) = start();
  assert!(dock.add_panel(sheet(), Place::Float(None)));
  ui.update();
  let open = |ui: &TestUi| ui.windows().iter().any(|w| w.title == "Sheet");
  assert!(open(&ui), "{:?}", ui.windows());
  assert!(dock.remove_panel("sheet"));
  ui.update();
  assert!(!open(&ui), "{:?}", ui.windows());
}

#[test]
fn every_panel_can_go_and_one_can_come_back() {
  let (mut ui, dock) = start();
  for panel in ["board", "inspector", "console"] {
    assert!(dock.remove_panel(panel));
  }
  ui.update();
  assert_eq!(dock.layout(), DockLayout::default());
  assert!(!ui.has(text("Drag a panel here")), "there is none to drag");
  let place = Place::Tabs { stack: StackAt::Docked(vec![]), index: 0 };
  assert!(dock.add_panel(sheet(), place));
  ui.update();
  assert!(ui.has(text("sheet content")));
}

/// The title of the panel or tab that has focus.
fn focused(ui: &TestUi) -> Option<String> {
  ui.focused()
    .and_then(|f| f.label().map(str::to_owned))
}

#[test]
fn focus_in_a_removed_panel_goes_to_the_one_in_its_place() {
  let (mut ui, dock) = start();
  dock.focus_panel("console");
  ui.update();
  assert_eq!(focused(&ui).as_deref(), Some("Console"));
  dock.remove_panel("console");
  ui.update();
  assert_eq!(focused(&ui).as_deref(), Some("Inspector"));
  // Its stack goes too: the nearest one takes focus.
  dock.remove_panel("inspector");
  ui.update();
  assert_eq!(focused(&ui).as_deref(), Some("Board"));
}

#[test]
fn focus_elsewhere_stays_when_a_panel_is_removed() {
  let (mut ui, dock) = start();
  dock.focus_panel("inspector");
  ui.update();
  dock.focus_panel("board");
  ui.update();
  dock.remove_panel("inspector");
  ui.update();
  assert_eq!(focused(&ui).as_deref(), Some("Board"));
}

/// A layout file gives back the places of panels the dock has when it is
/// read, and saves those added and removed after.
#[test]
fn the_kept_layout_follows_the_panels() {
  let path = std::env::temp_dir()
    .join(format!("dovetail-dock-panels-{}.txt", std::process::id()));
  let _ = std::fs::remove_file(&path);
  let read =
    || DockLayout::from_text(&std::fs::read_to_string(&path).unwrap()).unwrap();
  {
    let (_ui, dock) = start();
    dock.keep_in_file(&path).unwrap();
    dock.add_panel(sheet(), Place::Edge(Side::Bottom));
    assert_eq!(read(), dock.layout());
    dock.remove_panel("console");
    assert_eq!(read(), dock.layout());
  }
  let saved = read();
  let (_ui, dock) = start();
  dock.remove_panel("console");
  dock.add_panel(sheet(), after(dock, "board"));
  dock.keep_in_file(&path).unwrap();
  assert_eq!(dock.layout(), saved, "added first, so its place comes back");
  let _ = std::fs::remove_file(&path);
}
