//! Closable panels: the user asks to close one from its tab, with the
//! close button, a middle click or its menu, and the application decides.

extern crate dovetail_core as dovetail;

use std::cell::{Cell, RefCell};

use dovetail::{
  KeyEvent, Modifiers, NamedKey, Point, PointerButton, Role, View, use_state,
};
use dovetail_docking::{
  Axis, Dock, DockArea, DockLayout, Node, PanelInfo, Place, StackAt, TabStack,
};
use dovetail_macros::{component, ui};
use dovetail_testing::{Find, TestUi, role};

thread_local! {
  static DOCK: Cell<Option<Dock>> = const { Cell::new(None) };
  /// The panels the user asked to close.
  static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
  /// Whether the application refuses to close them.
  static REFUSE: Cell<bool> = const { Cell::new(false) };
}

/// Files, a tool panel, on the left; closable Sheet 1 and Sheet 2 on the
/// right. `handled` sets a handler.
#[component]
fn App(handled: bool) -> View {
  let dock = use_state(|| {
    let dock = Dock::new(
      vec![
        PanelInfo::new("files", "Files"),
        PanelInfo::new("sheet-1", "Sheet 1").closable(true),
        PanelInfo::new("sheet-2", "Sheet 2").closable(true),
      ],
      DockLayout::new(Node::split(
        Axis::Horizontal,
        vec![
          (0.4, Node::Tabs(TabStack::one("files"))),
          (0.6, Node::Tabs(TabStack::of(&["sheet-1", "sheet-2"]))),
        ],
      )),
      |id| View::text(format!("{id} content")),
    );
    if handled {
      dock.on_close_panel(move |id| {
        ASKED.with_borrow_mut(|a| a.push(id.to_owned()));
        if !REFUSE.get() {
          dock.remove_panel(id);
        }
      });
    }
    dock
  })
  .get();
  DOCK.set(Some(dock));
  ui! { DockArea { dock: dock } }
}

fn start() -> (TestUi, Dock) {
  let ui = TestUi::new(ui! { App { handled: true } });
  (ui, DOCK.get().expect("built"))
}

fn asked() -> Vec<String> {
  ASKED.with_borrow(Clone::clone)
}

fn tab(title: &str) -> Find {
  role(Role::Tab).label(title)
}

fn close_button(title: &str) -> Find {
  role(Role::Button).label(format!("Close {title}"))
}

fn middle_click(
  ui: &mut TestUi,
  at: Point,
) {
  let none = Modifiers::default();
  ui.pointer_down(at, PointerButton::Middle, none);
  ui.pointer_up(PointerButton::Middle, none);
}

/// Opens the menu of the tab called `title` from the keyboard.
fn open_menu(
  ui: &mut TestUi,
  title: &str,
) {
  ui.click(tab(title));
  ui.press(
    KeyEvent::named(NamedKey::F10)
      .with_modifiers(Modifiers { shift: true, ..Modifiers::default() }),
  );
  ui.find(role(Role::Menu).label("Tab"));
}

#[test]
fn the_close_button_asks_and_the_application_closes() {
  let (mut ui, dock) = start();
  ui.click(close_button("Sheet 2"));
  assert_eq!(asked(), ["sheet-2"]);
  assert_eq!(dock.layout().panels(), ["files", "sheet-1"]);
  assert!(!ui.has(tab("Sheet 2")));
  assert!(!ui.has(close_button("Sheet 2")));
}

/// The tab's menu opens under a pointer that rests where Close will be
/// (D0062): Enter still chooses its first item.
#[test]
fn a_still_pointer_does_not_choose_close() {
  let (mut ui, dock) = start();
  open_menu(&mut ui, "Sheet 1");
  let close = || role(Role::MenuItem).label("Close");
  let at = ui.find(close()).centre();
  ui.key(NamedKey::Escape);
  assert!(!ui.has(close()));
  ui.move_to(at, Modifiers::default());
  ui.focus(tab("Sheet 1"));
  ui.press(
    KeyEvent::named(NamedKey::F10)
      .with_modifiers(Modifiers { shift: true, ..Modifiers::default() }),
  );
  assert_eq!(ui.find(close()).centre(), at, "it opened under the pointer");
  ui.key(NamedKey::Enter);
  assert!(asked().is_empty(), "nothing was asked to close");
  assert_eq!(dock.layout().floating.len(), 1, "the first item floats it");
}

#[test]
fn a_panel_the_application_keeps_stays_as_it_was() {
  let (mut ui, dock) = start();
  REFUSE.set(true);
  let before = dock.layout();
  // Not the tab shown: asking does not show it.
  ui.click(close_button("Sheet 2"));
  assert_eq!(asked(), ["sheet-2"]);
  assert_eq!(dock.layout(), before);
  assert!(ui.has(tab("Sheet 2")));
}

#[test]
fn a_middle_click_asks_to_close() {
  let (mut ui, dock) = start();
  let at = ui.find(tab("Sheet 2")).centre();
  middle_click(&mut ui, at);
  assert_eq!(asked(), ["sheet-2"]);
  // On the close button too.
  let at = ui.find(close_button("Sheet 1")).centre();
  middle_click(&mut ui, at);
  assert_eq!(asked(), ["sheet-2", "sheet-1"]);
  assert_eq!(dock.layout().panels(), ["files"]);
}

#[test]
fn a_middle_press_let_go_elsewhere_does_not_close() {
  let (mut ui, _) = start();
  let from = ui.find(tab("Sheet 2")).centre();
  let to = ui.find(tab("Sheet 1")).centre();
  let none = Modifiers::default();
  ui.pointer_down(from, PointerButton::Middle, none);
  ui.move_to(to, none);
  assert!(!ui.dragging(), "only the main button drags");
  ui.pointer_up(PointerButton::Middle, none);
  assert!(asked().is_empty());
}

#[test]
fn a_press_on_the_close_button_does_not_drag_the_tab() {
  let (mut ui, dock) = start();
  let before = dock.layout();
  let from = ui.find(close_button("Sheet 2")).centre();
  let none = Modifiers::default();
  ui.pointer_down(from, PointerButton::Primary, none);
  for step in 1..=5u8 {
    ui.move_to((from.x, from.y + f32::from(step) * 20.0), none);
    assert!(!ui.dragging());
  }
  ui.pointer_up(PointerButton::Primary, none);
  assert!(asked().is_empty(), "let go away from it");
  assert_eq!(dock.layout(), before);
}

#[test]
fn a_closable_tab_still_drags() {
  let (mut ui, dock) = start();
  let from = ui.find(tab("Sheet 2")).centre();
  let to = ui.find(tab("Files")).centre();
  let none = Modifiers::default();
  ui.pointer_down(from, PointerButton::Primary, none);
  ui.move_to((from.x - 10.0, from.y), none);
  assert!(ui.dragging());
  ui.move_to(to, none);
  ui.pointer_up(PointerButton::Primary, none);
  let at = |panel: &str| dock.layout().find(panel).map(|(at, _)| at);
  assert_eq!(at("sheet-2"), at("files"));
}

#[test]
fn the_menu_closes_from_the_keyboard() {
  let (mut ui, dock) = start();
  open_menu(&mut ui, "Sheet 2");
  assert!(ui.has(role(Role::MenuItem).label("Float")));
  ui.key(NamedKey::ArrowDown);
  ui.key(NamedKey::Enter);
  assert_eq!(asked(), ["sheet-2"]);
  assert!(!ui.has(role(Role::Menu)));
  // Focus was in the panel's stack: it goes to the one in its place.
  let focused = ui
    .focused()
    .and_then(|f| f.label().map(str::to_owned));
  assert_eq!(focused.as_deref(), Some("Sheet 1"));

  // Round to the first item again.
  open_menu(&mut ui, "Sheet 1");
  ui.key(NamedKey::ArrowDown);
  ui.key(NamedKey::ArrowDown);
  ui.key(NamedKey::Enter);
  assert_eq!(asked(), ["sheet-2"]);
  assert!(matches!(
    dock.layout().find("sheet-1"),
    Some((StackAt::Floating(_), _))
  ));
}

#[test]
fn the_close_button_works_from_the_keyboard() {
  let (mut ui, _) = start();
  ui.click(tab("Sheet 1"));
  ui.key(NamedKey::Tab);
  let focused = ui
    .focused()
    .and_then(|f| f.label().map(str::to_owned));
  assert_eq!(focused.as_deref(), Some("Close Sheet 1"));
  ui.key(NamedKey::Enter);
  assert_eq!(asked(), ["sheet-1"]);
}

#[test]
fn a_panel_that_is_not_closable_offers_no_way_to_close() {
  let (mut ui, _) = start();
  assert!(!ui.has(close_button("Files")));
  let at = ui.find(tab("Files")).centre();
  middle_click(&mut ui, at);
  open_menu(&mut ui, "Files");
  assert!(!ui.has(role(Role::MenuItem).label("Close")));
  assert!(asked().is_empty());
}

#[test]
fn without_a_handler_nothing_offers_to_close() {
  let mut ui = TestUi::new(ui! { App { handled: false } });
  assert!(!ui.has(close_button("Sheet 1")));
  open_menu(&mut ui, "Sheet 1");
  assert!(!ui.has(role(Role::MenuItem).label("Close")));
}

#[test]
fn a_floating_panel_closes_the_same_ways() {
  type Way = fn(&mut TestUi);
  let ways: [Way; 3] = [
    |ui| ui.click(close_button("Sheet 2")),
    |ui| {
      let at = ui.find(tab("Sheet 2")).centre();
      middle_click(ui, at);
    },
    |ui| {
      ui.right_click(tab("Sheet 2"));
      ui.click(role(Role::MenuItem).label("Close"));
    },
  ];
  for way in ways {
    ASKED.take();
    let (mut ui, dock) = start();
    dock.move_panel("sheet-2", Place::Float(None));
    ui.update();
    let window = ui.window_titled("Sheet 2");
    ui.switch_to(window);
    way(&mut ui);
    ui.switch_to_main();
    assert_eq!(asked(), ["sheet-2"]);
    assert!(dock.layout().floating.is_empty());
    assert!(ui.windows().iter().all(|w| w.title != "Sheet 2"));
  }
}

/// D0058: closing the window is not closing its panels.
#[test]
fn closing_a_floating_window_docks_a_closable_panel() {
  let (mut ui, dock) = start();
  dock.move_panel("sheet-2", Place::Float(None));
  ui.update();
  let window = ui.window_titled("Sheet 2");
  ui.close(window);
  assert!(asked().is_empty());
  assert!(matches!(
    dock.layout().find("sheet-2"),
    Some((StackAt::Docked(_), _))
  ));
}
