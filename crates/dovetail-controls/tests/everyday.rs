//! M15 "Done when" item 2 and 3: check boxes, radio groups, drop-downs,
//! number fields, sliders, tabs, collapsible sections, links and tooltips,
//! used with the pointer and with the keyboard. These lay the controls out
//! and drive their handlers, with no window or GPU.

extern crate dovetail_core as dovetail;

use std::time::Duration;

use dovetail::{
  AccessAction, CheckState, KeyEvent, Modifiers, NamedKey, PointerEvent,
  PointerKind, Role, Tree, View, use_state,
};
use dovetail_controls::{
  CheckBox, Collapsible, Column, Link, NumberField, RadioGroup, Select, Slider,
  Tabs, Text, Tooltip,
};
use dovetail_layout::{BoxKey, Content, FixedPitch, Layout};
use dovetail_macros::{component, ui};
use dovetail_testing::{Options, TestUi, role};

fn options(names: &[&str]) -> Vec<String> {
  names.iter().map(|s| s.to_string()).collect()
}

/// Every M15 control, with its state shown as text so tests can read it.
#[component]
fn Panel() -> View {
  let checked = use_state(|| false);
  let mixed = use_state(|| true);
  let radio = use_state(|| Some(0usize));
  let choice = use_state(|| None::<usize>);
  let number = use_state(|| 5.0f32);
  let level = use_state(|| 50.0f32);
  let tab = use_state(|| 0usize);
  let open = use_state(|| false);
  let links = use_state(|| 0u32);
  ui! {
    Column {
      Text { value: format!("checked {}", checked.get()) }
      Text { value: format!("mixed {}", mixed.get()) }
      Text { value: format!("radio {:?}", radio.get()) }
      Text { value: format!("choice {:?}", choice.get()) }
      Text { value: format!("number {}", number.get()) }
      Text { value: format!("level {}", level.get()) }
      Text { value: format!("tab {}", tab.get()) }
      Text { value: format!("links {}", links.get()) }
      CheckBox { value: checked.get(), on_change: move |on| checked.set(on), label: "Wrap lines" }
      CheckBox { value: if mixed.get() { CheckState::Mixed } else { CheckState::Off }, on_change: move |on| mixed.set(!on), label: "All" }
      CheckBox { value: true, enabled: false, label: "Locked" }
      RadioGroup {
        options: options(&["Small", "Medium", "Large"]),
        selected: radio.get(),
        on_change: move |i| radio.set(Some(i)),
        label: "Size",
      }
      Select {
        options: options(&["Apple", "Banana", "Blueberry", "Cherry"]),
        selected: choice.get(),
        on_change: move |i| choice.set(Some(i)),
        label: "Fruit",
        placeholder: "Choose",
      }
      NumberField { value: number.get(), on_change: move |v| number.set(v), min: 0.0, max: 10.0, label: "Copies" }
      Slider { value: level.get(), on_change: move |v| level.set(v), step: 5.0, width: 216.0, label: "Volume" }
      Tabs {
        tabs: options(&["General", "Advanced"]),
        selected: tab.get(),
        on_change: move |i| tab.set(i),
        Text { value: format!("panel {}", tab.get()) }
      }
      Collapsible {
        title: "More",
        open: open.get(),
        on_change: move |o| open.set(o),
        Text { value: "hidden part" }
      }
      Link { text: "Help", on_click: move |_| links.update(|n| *n += 1) }
      Tooltip {
        text: "Saves the file",
        CheckBox { value: false, label: "Save" }
      }
    }
  }
}

struct Window {
  tree: Tree,
  layout: Layout,
}

impl Window {
  fn open() -> Self {
    let mut tree = Tree::new();
    tree.mount(ui! { Panel {} });
    let mut window = Self { tree, layout: Layout::new() };
    window.refresh();
    window
  }

  fn refresh(&mut self) {
    self.tree.update();
    self
      .layout
      .update(&self.tree, 800.0, 1200.0, &FixedPitch::default());
  }

  /// The text that starts with `start`.
  fn shown(
    &self,
    start: &str,
  ) -> String {
    self
      .layout
      .boxes()
      .iter()
      .find_map(|b| match &b.content {
        Content::Text { text, .. } if text.starts_with(start) => {
          Some(text.to_string())
        },
        _ => None,
      })
      .unwrap_or_else(|| panic!("no text starting {start:?}"))
  }

  fn has_text(
    &self,
    text: &str,
  ) -> bool {
    self.layout.boxes().iter().any(
      |b| matches!(&b.content, Content::Text { text: t, .. } if &**t == text),
    )
  }

  /// The elements with `role`, and `label` when it is not empty.
  fn all(
    &self,
    role: Role,
    label: &str,
  ) -> Vec<(BoxKey, dovetail::Element)> {
    self
      .layout
      .boxes()
      .iter()
      .filter_map(|b| match &b.content {
        Content::Element(e)
          if e.role == role
            && (label.is_empty() || e.label.as_deref() == Some(label)) =>
        {
          Some((b.key.clone(), (**e).clone()))
        },
        _ => None,
      })
      .collect()
  }

  fn one(
    &self,
    role: Role,
    label: &str,
  ) -> (BoxKey, dovetail::Element) {
    self
      .all(role, label)
      .into_iter()
      .next()
      .unwrap_or_else(|| panic!("no {role:?} {label:?}"))
  }

  fn press(
    &mut self,
    role: Role,
    label: &str,
  ) {
    let (_, e) = self.one(role, label);
    e.on_press
      .unwrap_or_else(|| panic!("{role:?} {label:?} cannot be pressed"))
      .call(());
    self.refresh();
  }

  /// A key, sent as if `key` had focus. True when something used it.
  fn key_at(
    &mut self,
    key: &BoxKey,
    event: KeyEvent,
  ) -> bool {
    let used = self.layout.dispatch_key(Some(key), &event);
    self.refresh();
    used
  }

  fn key(
    &mut self,
    role: Role,
    label: &str,
    event: KeyEvent,
  ) -> bool {
    let (key, _) = self.one(role, label);
    self.key_at(&key, event)
  }

  fn access(
    &mut self,
    role: Role,
    label: &str,
    action: AccessAction,
  ) {
    let (_, e) = self.one(role, label);
    e.on_access
      .expect("takes actions from tools")
      .call(action);
    self.refresh();
  }
}

fn named(key: NamedKey) -> KeyEvent {
  KeyEvent::named(key)
}

#[test]
fn a_check_box_turns_on_and_off_and_a_mixed_one_turns_on() {
  let mut w = Window::open();
  let (_, e) = w.one(Role::CheckBox, "Wrap lines");
  assert_eq!(
    (e.toggled, e.mixed, e.focusable),
    (Some(false), false, true)
  );
  w.press(Role::CheckBox, "Wrap lines");
  assert_eq!(w.shown("checked"), "checked true");
  // Space, with focus on it, presses it again.
  assert!(w.key(Role::CheckBox, "Wrap lines", named(NamedKey::Space)));
  assert_eq!(w.shown("checked"), "checked false");

  let (_, all) = w.one(Role::CheckBox, "All");
  assert!(all.mixed);
  w.press(Role::CheckBox, "All");
  assert_eq!(w.shown("mixed"), "mixed false");

  let (_, locked) = w.one(Role::CheckBox, "Locked");
  assert!(locked.disabled && !locked.focusable && locked.on_press.is_none());
}

#[test]
fn a_radio_group_moves_its_choice_with_the_pointer_and_the_arrows() {
  let mut w = Window::open();
  let buttons = w.all(Role::RadioButton, "");
  assert_eq!(buttons.len(), 3);
  // Only the chosen button is a Tab stop.
  let stops: Vec<bool> = buttons.iter().map(|(_, e)| e.focusable).collect();
  assert_eq!(stops, [true, false, false]);
  let large = buttons[2].1.on_press.clone().expect("pressable");
  large.call(());
  w.refresh();
  assert_eq!(w.shown("radio"), "radio Some(2)");
  // Down from the last goes round to the first; Up goes back.
  let chosen = w.all(Role::RadioButton, "")[2].0.clone();
  assert!(w.key_at(&chosen, named(NamedKey::ArrowDown)));
  assert_eq!(w.shown("radio"), "radio Some(0)");
  let chosen = w.all(Role::RadioButton, "")[0].0.clone();
  assert!(w.key_at(&chosen, named(NamedKey::ArrowUp)));
  assert_eq!(w.shown("radio"), "radio Some(2)");
  let toggled: Vec<Option<bool>> = w
    .all(Role::RadioButton, "")
    .iter()
    .map(|(_, e)| e.toggled)
    .collect();
  assert_eq!(toggled, [Some(false), Some(false), Some(true)]);
}

#[test]
fn a_drop_down_opens_and_chooses_with_the_pointer() {
  let mut w = Window::open();
  let (_, combo) = w.one(Role::ComboBox, "Fruit");
  assert_eq!(combo.expanded, Some(false));
  assert!(w.has_text("Choose"));
  w.press(Role::ComboBox, "Fruit");
  assert_eq!(w.one(Role::ComboBox, "Fruit").1.expanded, Some(true));
  assert_eq!(w.all(Role::ListBoxOption, "").len(), 4);
  let cherry = w.all(Role::ListBoxOption, "")[3].1.clone();
  cherry.on_press.expect("pressable").call(());
  w.refresh();
  assert_eq!(w.shown("choice"), "choice Some(3)");
  assert!(w.all(Role::ListBox, "").is_empty(), "the list closed");
  assert_eq!(
    w.one(Role::ComboBox, "Fruit")
      .1
      .text_value
      .as_deref(),
    Some("Cherry")
  );
}

#[test]
fn a_drop_down_works_from_the_keyboard_alone() {
  let mut w = Window::open();
  // Closed: Down chooses the first, letters jump and go round.
  assert!(w.key(Role::ComboBox, "Fruit", named(NamedKey::ArrowDown)));
  assert_eq!(w.shown("choice"), "choice Some(0)");
  assert!(w.key(Role::ComboBox, "Fruit", KeyEvent::character('b')));
  assert_eq!(w.shown("choice"), "choice Some(1)");
  assert!(w.key(Role::ComboBox, "Fruit", KeyEvent::character('b')));
  assert_eq!(w.shown("choice"), "choice Some(2)");
  // Enter opens; Down and Enter choose; Escape closes without choosing.
  assert!(w.key(Role::ComboBox, "Fruit", named(NamedKey::Enter)));
  assert!(!w.all(Role::ListBox, "Fruit").is_empty());
  assert!(w.key(Role::ComboBox, "Fruit", named(NamedKey::ArrowDown)));
  assert!(w.key(Role::ComboBox, "Fruit", named(NamedKey::Enter)));
  assert_eq!(w.shown("choice"), "choice Some(3)");
  assert!(w.all(Role::ListBox, "").is_empty());
  assert!(w.key(Role::ComboBox, "Fruit", named(NamedKey::Space)));
  assert!(w.key(Role::ComboBox, "Fruit", named(NamedKey::ArrowUp)));
  assert!(w.key(Role::ComboBox, "Fruit", named(NamedKey::Escape)));
  assert_eq!(w.shown("choice"), "choice Some(3)");
  assert!(w.all(Role::ListBox, "").is_empty());
}

#[test]
fn a_number_field_steps_with_keys_buttons_and_tools_within_its_range() {
  let mut w = Window::open();
  let (_, spin) = w.one(Role::SpinButton, "Copies");
  assert_eq!(spin.value, Some(5.0));
  let range = spin.range.expect("a range");
  assert_eq!((range.min, range.max, range.step), (0.0, 10.0, 1.0));
  // Up in the text field inside goes to the number field.
  assert!(w.key(Role::TextInput, "Copies", named(NamedKey::ArrowUp)));
  assert_eq!(w.shown("number"), "number 6");
  assert!(w.key(Role::TextInput, "Copies", named(NamedKey::PageUp)));
  assert_eq!(w.shown("number"), "number 10", "kept inside the range");
  w.press(Role::Button, "Decrease");
  assert_eq!(w.shown("number"), "number 9");
  w.access(Role::SpinButton, "Copies", AccessAction::SetNumber(2.4));
  assert_eq!(w.shown("number"), "number 2", "on a whole step");
  w.access(Role::SpinButton, "Copies", AccessAction::Increment);
  assert_eq!(w.shown("number"), "number 3");
  // Typing a number in range changes it; the field shows the new value.
  w.access(
    Role::TextInput,
    "Copies",
    AccessAction::SetValue("7".into()),
  );
  assert_eq!(w.shown("number"), "number 7");
  assert!(w.has_text("7"));
  // Out of range is not taken.
  w.access(
    Role::TextInput,
    "Copies",
    AccessAction::SetValue("70".into()),
  );
  assert_eq!(w.shown("number"), "number 7");
}

#[test]
fn a_slider_moves_with_the_keys_and_the_pointer() {
  let mut w = Window::open();
  assert!(w.key(Role::Slider, "Volume", named(NamedKey::ArrowRight)));
  assert_eq!(w.shown("level"), "level 55");
  assert!(w.key(Role::Slider, "Volume", named(NamedKey::PageDown)));
  assert_eq!(w.shown("level"), "level 5");
  assert!(w.key(Role::Slider, "Volume", named(NamedKey::End)));
  assert_eq!(w.shown("level"), "level 100");
  assert!(w.key(Role::Slider, "Volume", named(NamedKey::Home)));
  assert_eq!(w.shown("level"), "level 0");
  // A press a quarter of the way along the 200 pixels the thumb moves.
  let (_, slider) = w.one(Role::Slider, "Volume");
  slider
    .on_pointer
    .expect("takes the pointer")
    .handle(&{
      let mut event = PointerEvent::new(PointerKind::Down, 8.0 + 50.0, 10.0);
      (event.window_x, event.window_y) = (0.0, 0.0);
      event
    });
  w.refresh();
  assert_eq!(w.shown("level"), "level 25");
  let (_, slider) = w.one(Role::Slider, "Volume");
  assert_eq!(slider.value, Some(25.0));
}

#[test]
fn tabs_choose_with_the_pointer_and_the_arrows() {
  let mut w = Window::open();
  assert!(w.has_text("panel 0"));
  let tabs = w.all(Role::Tab, "");
  tabs[1]
    .1
    .on_press
    .clone()
    .expect("pressable")
    .call(());
  w.refresh();
  assert_eq!(w.shown("tab"), "tab 1");
  assert!(w.has_text("panel 1"));
  let chosen = w.all(Role::Tab, "")[1].0.clone();
  assert!(w.key_at(&chosen, named(NamedKey::ArrowRight)));
  assert_eq!(w.shown("tab"), "tab 0");
  assert_eq!(w.one(Role::TabPanel, "General").1.role, Role::TabPanel);
}

#[test]
fn a_collapsible_section_opens_and_a_link_presses() {
  let mut w = Window::open();
  assert!(!w.has_text("hidden part"));
  let (_, header) = w.one(Role::Button, "More");
  assert_eq!(header.expanded, Some(false));
  assert!(w.key(Role::Button, "More", named(NamedKey::Enter)));
  assert!(w.has_text("hidden part"));
  assert_eq!(w.one(Role::Button, "More").1.expanded, Some(true));

  w.press(Role::Link, "");
  assert!(w.key(Role::Link, "", named(NamedKey::Enter)));
  assert_eq!(w.shown("links"), "links 2");
}

/// The tooltip wrapper: the element with a description.
#[test]
fn a_tooltip_shows_on_focus_at_once_and_after_a_pause_on_hover() {
  // Through the window, with the test's clock (M20): no real waiting.
  let mut ui = TestUi::with_options(
    ui! { Panel {} },
    Options {
      size: (800.0, 1200.0).into(),
      ..Options::default()
    },
  );
  let save = role(Role::CheckBox).label("Save");
  let tip = role(Role::Tooltip).label("Saves the file");
  // Assistive tools read the tooltip as the control's description.
  assert_eq!(
    ui.find(save.clone())
      .node()
      .description
      .as_deref(),
    Some("Saves the file")
  );
  assert!(!ui.has(role(Role::Tooltip)));

  // Focus shows it at once, and it goes with focus.
  ui.focus(save.clone());
  ui.find(tip.clone());
  ui.focus(role(Role::CheckBox).label("Wrap lines"));
  assert!(!ui.has(role(Role::Tooltip)));

  // Hovering shows it only after the pause, half a second.
  ui.hover(save);
  ui.advance(Duration::from_millis(400));
  assert!(!ui.has(role(Role::Tooltip)), "too soon");
  ui.advance(Duration::from_millis(100));
  ui.find(tip);
  ui.leave();
  assert!(!ui.has(role(Role::Tooltip)));
}

#[component]
fn Price() -> View {
  let price = use_state(|| 1234.5f32);
  ui! {
    Column {
      Text { value: format!("price {}", price.get()) }
      NumberField { value: price.get(), on_change: move |v| price.set(v), max: 100_000.0, decimals: 2, width: 160.0, label: "Price" }
    }
  }
}

#[test]
fn a_number_field_writes_and_reads_numbers_in_the_locale() {
  let german = dovetail::Locale::parse("de-DE").unwrap();
  let mut ui = TestUi::with_options(
    ui! { Price {} },
    Options::default().in_locale(german),
  );
  let field = role(Role::TextInput).label("Price");
  assert_eq!(ui.find(field.clone()).value(), Some("1.234,50"));
  ui.focus(field.clone());
  ui.shortcut('a');
  ui.type_text("2,5");
  assert!(
    ui.has(dovetail_testing::text("price 2.5")),
    "{}",
    ui.describe()
  );
  // In German, "." groups thousands, so "2.5" is not a number: the "2"
  // typed first is kept.
  ui.shortcut('a');
  ui.type_text("2.5");
  assert!(ui.has(dovetail_testing::text("price 2")));
  ui.shortcut('a');
  ui.type_text("1.000");
  assert!(ui.has(dovetail_testing::text("price 1000")));
}

#[component]
fn Letters() -> View {
  let choice = use_state(|| Some(0usize));
  ui! {
    Select { options: options(&["x", "y", "z"]), bind: choice, label: "Letter" }
  }
}

#[test]
fn a_drop_down_opened_under_a_still_pointer_keeps_its_choice() {
  let mut ui = TestUi::new(ui! { Letters {} });
  let combo = || role(Role::ComboBox).label("Letter");
  let z = || role(Role::ListBoxOption).label("z");
  ui.focus(combo());
  ui.key(NamedKey::Space);
  let at = ui.find(z()).centre();
  ui.key(NamedKey::Escape);
  ui.move_to(at, Modifiers::default());
  ui.key(NamedKey::Space);
  assert_eq!(ui.find(z()).centre(), at, "it opened under the pointer");
  ui.key(NamedKey::Enter);
  assert_eq!(ui.find(combo()).value(), Some("x"));

  // Once the pointer moves, it chooses.
  ui.key(NamedKey::Space);
  ui.move_to((at.x + 1.0, at.y), Modifiers::default());
  ui.key(NamedKey::Enter);
  assert_eq!(ui.find(combo()).value(), Some("z"));
}
