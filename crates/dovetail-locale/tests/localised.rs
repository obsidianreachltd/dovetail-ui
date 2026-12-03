//! The locale in the tree (M22's step 3): the system's by default, one an
//! application chooses, nested overrides, readers built again when the
//! locale changes, and the direction of the layout.

extern crate dovetail_core as dovetail;

use std::cell::RefCell;

use dovetail::{
  LayoutDirection, Locale, Signal, SystemSettings, Tree, View,
  set_system_settings, use_state,
};
use dovetail_locale::{
  Localised, direction_of, format_locale, layout_direction, locale,
};
use dovetail_macros::{component, ui};
use dovetail_testing::{Options, TestUi};

thread_local! {
  /// What each reader saw, in build order: its name, and its locales for
  /// messages and formats.
  static SEEN: RefCell<Vec<(&'static str, String, String)>> = const { RefCell::new(Vec::new()) };
  /// The root's chosen locale, which the tests change.
  static CHOSEN: RefCell<Option<Signal<Option<Locale>>>> = const { RefCell::new(None) };
}

fn tag(t: &str) -> Locale {
  Locale::parse(t).unwrap()
}

fn seen() -> Vec<(&'static str, String, String)> {
  SEEN.with_borrow_mut(std::mem::take)
}

fn system(
  messages: &str,
  formats: &str,
) {
  set_system_settings(SystemSettings {
    locale: tag(messages),
    format_locale: tag(formats),
    ..SystemSettings::default()
  });
}

#[component]
fn Reader(name: &'static str) -> View {
  let (m, f) = (locale(), format_locale());
  SEEN.with_borrow_mut(|s| s.push((name, m.to_string(), f.to_string())));
  View::Empty
}

#[component]
fn Root() -> View {
  let chosen = use_state(|| None::<Locale>);
  CHOSEN.with_borrow_mut(|c| *c = Some(chosen));
  ui! {
    Localised {
      locale: chosen.get(),
      Reader { name: "outer" }
      Localised {
        locale: Some(tag("de-AT")),
        Reader { name: "inner" }
      }
    }
  }
}

fn chosen() -> Signal<Option<Locale>> {
  CHOSEN.with_borrow(|c| c.unwrap())
}

fn row(
  name: &'static str,
  m: &str,
  f: &str,
) -> (&'static str, String, String) {
  (name, m.to_owned(), f.to_owned())
}

#[test]
fn readers_follow_the_system_until_a_locale_is_chosen() {
  system("en-GB", "de-DE");
  let mut tree = Tree::new();
  tree.mount(ui! { Root {} });
  assert_eq!(
    seen(),
    [
      row("outer", "en-GB", "de-DE"),
      row("inner", "de-AT", "de-AT")
    ]
  );

  // The user changes the system's language: only the outer reader, which
  // follows the system, is built again.
  system("fr-FR", "de-DE");
  tree.update();
  assert_eq!(seen(), [row("outer", "fr-FR", "de-DE")]);

  // The application chooses Arabic for both.
  chosen().set(Some(tag("ar-EG")));
  tree.update();
  assert_eq!(seen(), [row("outer", "ar-EG", "ar-EG")]);

  // A chosen locale no longer follows the system.
  system("ja-JP", "ja-JP");
  tree.update();
  assert_eq!(seen(), []);
}

#[test]
fn without_a_localised_the_system_locale_is_read() {
  system("pt-BR", "pt-PT");
  let mut tree = Tree::new();
  tree.mount(ui! { Reader { name: "alone" } });
  assert_eq!(seen(), [row("alone", "pt-BR", "pt-PT")]);
  system("sv", "sv");
  tree.update();
  assert_eq!(seen(), [row("alone", "sv", "sv")]);
}

#[test]
fn right_to_left_locales_run_layouts_right_to_left() {
  for (t, rtl) in [
    ("ar", true),
    ("he-IL", true),
    ("fa", true),
    ("ur-PK", true),
    ("en", false),
    ("ja", false),
    ("zz", false),
  ] {
    let expected = if rtl {
      LayoutDirection::RightToLeft
    } else {
      LayoutDirection::LeftToRight
    };
    assert_eq!(direction_of(tag(t)), expected, "{t}");
  }
}

#[component]
fn Direction() -> View {
  let d = layout_direction();
  SEEN.with_borrow_mut(|s| {
    s.push(("direction", format!("{d:?}"), String::new()))
  });
  View::Empty
}

#[test]
fn a_test_window_can_run_in_a_locale() {
  let ui = TestUi::with_options(
    ui! { Direction {} },
    Options::default().in_locale(tag("he-IL")),
  );
  assert_eq!(seen(), [row("direction", "RightToLeft", "")]);
  drop(ui);
}
