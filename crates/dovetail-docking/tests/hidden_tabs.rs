//! Tabs that do not fit in a stack's bar (D0059): a button at its end
//! lists them, docked or floating.

extern crate dovetail_core as dovetail;

use std::cell::Cell;

use dovetail::{KeyEvent, Modifiers, NamedKey, Point, Role, View, use_state};
use dovetail_docking::{
  Axis, Dock, DockArea, DockLayout, Node, PanelInfo, Place, TabStack,
};
use dovetail_macros::{component, ui};
use dovetail_testing::{Find, TestUi, role, text};

const SHEETS: usize = 12;

thread_local! {
  static DOCK: Cell<Option<Dock>> = const { Cell::new(None) };
}

fn id(n: usize) -> String {
  format!("sheet-{n}")
}

/// Files on the left, and twelve closable sheets on the right.
#[component]
fn App() -> View {
  let dock = use_state(|| {
    let ids: Vec<String> = (1..=SHEETS).map(id).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut panels = vec![PanelInfo::new("files", "Files")];
    panels.extend(
      (1..=SHEETS)
        .map(|n| PanelInfo::new(&id(n), format!("Sheet {n}")).closable(true)),
    );
    let layout = DockLayout::new(Node::split(
      Axis::Horizontal,
      vec![
        (0.3, Node::Tabs(TabStack::one("files"))),
        (0.7, Node::Tabs(TabStack::of(&ids))),
      ],
    ));
    let dock =
      Dock::new(panels, layout, |id| View::text(format!("{id} content")));
    dock.on_close_panel(move |id| {
      dock.remove_panel(id);
    });
    dock
  })
  .get();
  DOCK.set(Some(dock));
  ui! { DockArea { dock: dock } }
}

fn start() -> (TestUi, Dock) {
  let mut ui = TestUi::new(ui! { App {} });
  ui.set_size((700.0, 500.0));
  (ui, DOCK.get().expect("built"))
}

fn tab(n: usize) -> Find {
  role(Role::Tab).label(format!("Sheet {n}"))
}

fn item(n: usize) -> Find {
  role(Role::MenuItem).label(format!("Sheet {n}"))
}

fn button() -> Find {
  role(Role::Button).label("Hidden tabs")
}

/// Sheet `n`'s tab, and its close button, are inside its bar.
fn in_view(
  ui: &TestUi,
  n: usize,
) -> bool {
  let tab = ui.find(tab(n)).rect();
  let close = ui
    .find(role(Role::Button).label(format!("Close Sheet {n}")))
    .rect();
  ui.find_all(role(Role::TabList))
    .iter()
    .any(|bar| {
      let bar = bar.rect();
      tab.x >= bar.x - 0.01 && close.x + close.width <= bar.x + bar.width + 0.01
    })
}

#[test]
fn a_hidden_tab_is_chosen_from_the_list() {
  let (mut ui, dock) = start();
  // Only the stack whose tabs do not fit has a button.
  assert_eq!(ui.find_all(button()).len(), 1);
  assert!(in_view(&ui, 1) && !in_view(&ui, 10));
  ui.click(button());
  assert!(!ui.has(item(1)));
  ui.click(item(10));
  assert!(ui.has(text("sheet-10 content")));
  assert_eq!(
    dock.layout().find("sheet-10").map(|(_, i)| i),
    Some(9),
    "it stays where it was among the tabs"
  );
  assert!(in_view(&ui, 10));
  assert_eq!(
    ui.focused()
      .and_then(|f| f.label().map(str::to_owned)),
    Some("Sheet 10".to_owned())
  );
}

#[test]
fn a_tab_chosen_another_way_comes_into_view() {
  let (mut ui, dock) = start();
  // From the application, which leaves focus alone.
  dock.activate("sheet-12");
  ui.update();
  assert!(in_view(&ui, 12) && !in_view(&ui, 1));
  // With Ctrl+Page Down in the panel, round to the first.
  dock.focus_panel("sheet-12");
  ui.update();
  let ctrl = Modifiers { control: true, ..Modifiers::default() };
  ui.press(KeyEvent::named(NamedKey::PageDown).with_modifiers(ctrl));
  assert!(ui.has(text("sheet-1 content")));
  assert!(in_view(&ui, 1));
}

#[test]
fn the_button_goes_when_enough_tabs_close() {
  let (mut ui, dock) = start();
  for n in (3..=SHEETS).rev() {
    dock.remove_panel(&id(n));
  }
  ui.update();
  assert!(!ui.has(button()));
  assert!(in_view(&ui, 1) && in_view(&ui, 2));
}

#[test]
fn a_floating_stack_lists_its_hidden_tabs() {
  let (mut ui, dock) = start();
  dock.move_panel("sheet-1", Place::Float(None));
  let (stack, _) = dock.layout().find("sheet-1").expect("floating");
  for n in 2..=SHEETS {
    let place = Place::Tabs { stack: stack.clone(), index: usize::MAX };
    dock.move_panel(&id(n), place);
  }
  dock.activate("sheet-1");
  ui.update();
  assert!(!ui.has(button()), "the main window has Files alone");
  let window = ui.window_titled("Sheet 1");
  ui.switch_to(window);
  ui.click(button());
  ui.click(item(11));
  assert!(ui.has(text("sheet-11 content")));
  assert!(in_view(&ui, 11));
}

#[test]
fn a_tab_still_drops_at_the_end_and_among_tabs_that_do_not_fit() {
  let (mut ui, dock) = start();
  let from = ui.find(tab(2)).centre();
  let first = ui.find(tab(1)).rect();
  ui.drag(from, Point::new(first.x + 4.0, from.y));
  assert_eq!(dock.layout().find("sheet-2").map(|(_, i)| i), Some(0));

  // On the button, which is part of the bar: after the last.
  let from = ui.find(tab(2)).centre();
  let to = ui.find(button()).centre();
  ui.drag(from, to);
  assert_eq!(
    dock.layout().find("sheet-2").map(|(_, i)| i),
    Some(SHEETS - 1)
  );
}
