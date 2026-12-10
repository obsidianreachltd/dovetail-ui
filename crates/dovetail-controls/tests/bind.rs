//! M37 "Done when" item 4 (D0049): a `CheckBox`, `Toggle`, `Select` and
//! `TextField` each take a signal or a setting through `bind`, show it,
//! and set it. With `TestUi`: no window or GPU.

extern crate dovetail_core as dovetail;

use std::cell::Cell;

use dovetail::{Binding, Role, Settings, View, use_state};
use dovetail_controls::{CheckBox, Column, Select, Text, TextField, Toggle};
use dovetail_macros::{component, ui};
use dovetail_testing::{TestUi, role, text};
use dovetail_theme::ThemeMode;

/// The values of the modes in the Theme menu's order.
const MODES: [ThemeMode; 3] = [
  ThemeMode::System,
  ThemeMode::Light,
  ThemeMode::Dark,
];

/// Settings bound to each control, and the settings' text below them.
#[component]
fn Preferences() -> View {
  let kept = use_state(Settings::new).get();
  let frost = kept.setting("garden.frost", false);
  let tips = kept.setting("garden.tips", true);
  let name = kept.setting("garden.name", String::from("Plot"));
  let mode = kept.setting("theme", ThemeMode::System);
  ui! {
    Column {
      CheckBox { label: "Frost warnings", bind: frost }
      Toggle { label: "Tips", bind: tips }
      TextField { label: "Garden name", bind: name }
      Select {
        options: vec!["System".into(), "Light".into(), "Dark".into()],
        label: "Theme",
        bind: Binding::index_in(mode, MODES),
      }
      Text {
        value: format!(
          "kept: {} {} {} {}",
          frost.get(),
          tips.get(),
          name.get(),
          mode.get()
        ),
      }
    }
  }
}

#[test]
fn bound_controls_show_their_settings_and_keep_what_is_chosen() {
  let mut ui = TestUi::new(ui! { Preferences {} });
  let frost = role(Role::CheckBox).label("Frost warnings");
  assert_eq!(ui.find(frost.clone()).is_on(), Some(false));
  assert_eq!(
    ui.find(role(Role::Switch).label("Tips")).is_on(),
    Some(true)
  );

  ui.click(frost.clone());
  assert_eq!(ui.find(frost).is_on(), Some(true));
  ui.click(role(Role::Switch).label("Tips"));

  ui.focus(role(Role::TextInput).label("Garden name"));
  ui.type_text(" 2");

  ui.click(role(Role::ComboBox).label("Theme"));
  ui.click(role(Role::ListBoxOption).label("Dark"));

  assert!(
    ui.has(text(format!("kept: true false Plot 2 {}", ThemeMode::Dark))),
    "every setting is kept"
  );
  assert!(ui.has(role(Role::ComboBox).label("Theme")));
}

thread_local! {
  static SAME: Cell<Option<bool>> = const { Cell::new(None) };
}

#[test]
fn bindings_made_again_from_the_same_value_are_equal() {
  #[component]
  fn Check() -> View {
    let on = use_state(|| false);
    let other = use_state(|| false);
    let kept = use_state(Settings::new).get();
    let mode = kept.setting("theme", ThemeMode::System);
    SAME.set(Some(
      Binding::from(on) == Binding::from(on)
        && Binding::from(on) != Binding::from(other)
        && Binding::index_in(mode, MODES) == Binding::index_in(mode, MODES)
        && Binding::index_in(mode, MODES)
          != Binding::index_in(mode, [ThemeMode::Dark])
        && Binding::<bool>::default() == Binding::default()
        && Binding::<bool>::default() != Binding::from(on),
    ));
    View::Empty
  }
  let _ui = TestUi::new(ui! { Check {} });
  assert_eq!(SAME.get(), Some(true));
}

#[test]
fn a_bound_signal_is_set_and_on_change_still_called() {
  #[component]
  fn Both() -> View {
    let on = use_state(|| false);
    let calls = use_state(|| 0);
    ui! {
      Column {
        Toggle {
          label: "Tips",
          bind: on,
          on_change: move |_| calls.update(|n| *n += 1),
        }
        Text { value: format!("on {} calls {}", on.get(), calls.get()) }
      }
    }
  }
  let mut ui = TestUi::new(ui! { Both {} });
  ui.click(role(Role::Switch).label("Tips"));
  assert!(ui.has(text("on true calls 1")));
}
