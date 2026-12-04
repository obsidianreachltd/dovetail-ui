//! M32 step 8: the pointer's shape over controls, and the hover and
//! pressed looks of buttons, links and tabs.

extern crate dovetail_core as dovetail;

use std::time::Duration;

use dovetail::{
  Color, CursorIcon, Modifiers, PointerButton, Role, View, use_state,
};
use dovetail_controls::{
  Button, ColourPicker, Column, IconButton, Link, Tabs, Text, TextField,
};
use dovetail_image::icons;
use dovetail_macros::{component, ui};
use dovetail_testing::{Find, TestUi, label, role};

#[component]
fn Panel() -> View {
  let tab = use_state(|| 0usize);
  ui! {
    Column {
      Button { text: "Save" }
      Button { text: "Off", enabled: false }
      IconButton { icon: icons::close(), label: "Close" }
      IconButton { icon: icons::close(), label: "Quiet", tooltip: false }
      Link { text: "Help" }
      Link { text: "Gone", enabled: false }
      TextField { value: "text", label: "Name" }
      Tabs {
        tabs: vec!["One".to_string(), "Two".to_string()],
        selected: tab.get(),
        on_change: move |i| tab.set(i),
        Text { value: "inside" }
      }
      ColourPicker { value: Color { r: 0.0, g: 0.5, b: 1.0, a: 1.0 } }
    }
  }
}

fn panel() -> TestUi {
  TestUi::new(ui! { Panel {} })
}

/// The background of the element `search` finds, as laid out.
fn background(
  ui: &TestUi,
  search: Find,
) -> Color {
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

/// Whether the element `search` finds draws its text underlined.
fn underlined(
  ui: &TestUi,
  search: Find,
) -> bool {
  let key = ui
    .find(search)
    .node()
    .key
    .clone()
    .expect("an element");
  ui.layout()
    .element(&key)
    .expect("laid out")
    .rich_text
    .as_ref()
    .is_some_and(|r| r.spans.iter().any(|s| s.style.underline))
}

#[test]
fn text_fields_links_and_the_colour_area_ask_for_their_cursors() {
  let mut ui = panel();
  assert_eq!(ui.cursor_over(label("Name")), CursorIcon::Text);
  assert_eq!(
    ui.cursor_over(role(Role::Link).label("Help")),
    CursorIcon::Pointer
  );
  assert_eq!(
    ui.cursor_over(role(Role::Link).label("Gone")),
    CursorIcon::Default,
    "disabled"
  );
  assert_eq!(
    ui.cursor_over(label("Saturation and brightness")),
    CursorIcon::Crosshair
  );
  assert_eq!(
    ui.cursor_over(role(Role::Button).label("Save")),
    CursorIcon::Default
  );
}

#[test]
fn a_button_lights_under_the_pointer_and_deepens_while_pressed() {
  let mut ui = panel();
  let save = || role(Role::Button).label("Save");
  let normal = background(&ui, save());
  ui.hover(save());
  ui.advance(Duration::from_secs(1));
  let lit = background(&ui, save());
  assert_ne!(lit, normal, "lit");
  let at = ui.find(save()).centre();
  ui.pointer_down(at, PointerButton::Primary, Modifiers::default());
  let pressed = background(&ui, save());
  assert_ne!(pressed, lit, "pressed");
  // Off it with the button held, it is no longer pressed.
  ui.hover(role(Role::Link).label("Help"));
  ui.advance(Duration::from_secs(1));
  assert_eq!(background(&ui, save()), normal);
  ui.pointer_up(PointerButton::Primary, Modifiers::default());
  // A disabled button does not light.
  let off = role(Role::Button).label("Off");
  let dim = background(&ui, off.clone());
  ui.hover(off.clone());
  ui.advance(Duration::from_secs(1));
  assert_eq!(background(&ui, off), dim);
}

#[test]
fn an_icon_button_shows_its_name_as_a_tooltip_unless_told_not_to() {
  let mut ui = panel();
  let close = || role(Role::Button).label("Close");
  assert_eq!(background(&ui, close()), Color::TRANSPARENT);
  ui.hover(close());
  ui.advance(Duration::from_secs(1));
  assert_ne!(background(&ui, close()), Color::TRANSPARENT, "lit");
  assert!(
    ui.try_find(role(Role::Tooltip).label("Close"))
      .is_ok()
  );
  // Away first: the tooltip, below its button, covers the next one.
  ui.leave();
  assert!(ui.try_find(role(Role::Tooltip)).is_err(), "gone");
  ui.hover(role(Role::Button).label("Quiet"));
  ui.advance(Duration::from_secs(1));
  assert!(ui.try_find(role(Role::Tooltip)).is_err(), "no tooltip");
}

#[test]
fn a_link_is_underlined_while_the_pointer_is_over_it() {
  let mut ui = panel();
  let help = || role(Role::Link).label("Help");
  assert!(!underlined(&ui, help()));
  ui.hover(help());
  assert!(underlined(&ui, help()));
  ui.leave();
  assert!(!underlined(&ui, help()));
}

#[test]
fn a_tab_that_is_not_chosen_lights_under_the_pointer() {
  let mut ui = panel();
  let two = || role(Role::Tab).label("Two");
  let dim = background(&ui, two());
  ui.hover(two());
  assert_ne!(background(&ui, two()), dim);
  ui.leave();
  assert_eq!(background(&ui, two()), dim);
}
