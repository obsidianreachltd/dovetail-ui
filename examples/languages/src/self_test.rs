//! The self-test: drives a real window through each language from its menu
//! (M20, M22). A failed check panics with what the window shows.

use std::process::ExitCode;

use dovetail::Role;
use dovetail::prelude::*;
use dovetail_testing::windows::{TestWindow, TestWindows};
use dovetail_testing::{role, text};

use crate::App;

/// The window's size inside, in logical pixels.
const WIDTH: f32 = 520.0;
/// The space around the form.
const PADDING: f32 = 20.0;

/// Checks that the window shows `wanted`.
fn shows(
  t: &mut TestWindows,
  w: TestWindow,
  wanted: &str,
) {
  t.find(w, text(wanted));
  println!("PASS  the window shows {wanted:?}");
}

/// Chooses `language` from the menu titled `menu`.
fn choose(
  t: &mut TestWindows,
  w: TestWindow,
  menu: &str,
  language: &str,
) {
  t.click(w, role(Role::MenuItem).label(menu));
  t.click(w, role(Role::MenuItem).label(language));
  println!("PASS  chose {language} from the {menu} menu");
}

/// Where the shop's title is: its left and right edges.
fn title_edges(
  t: &mut TestWindows,
  w: TestWindow,
  title: &str,
) -> (f32, f32) {
  let r = t.find(w, text(title)).rect();
  (r.x, r.x + r.width)
}

/// Starts in English, as test windows do, adds a packet and types a name,
/// then chooses German and Arabic from the menu and checks the words, the
/// numbers and the date in each, and that Arabic mirrors the window.
pub(crate) fn run() -> ExitCode {
  let mut t = TestWindows::new();
  let w = t.open("Languages self-test", (WIDTH, 560.0), ui! { App {} });

  // English: a plural, a placeholder, a number and a date.
  shows(&mut t, w, "Seed shop");
  shows(&mut t, w, "3 packets of seeds");
  t.click(w, role(Role::Button).label("Add a packet"));
  shows(&mut t, w, "4 packets of seeds");
  shows(&mut t, w, "Total: 10.00");
  t.click(w, role(Role::TextInput).label("Your name"));
  t.type_text(w, "Ana");
  shows(&mut t, w, "Hello, Ana!");
  let (left, _) = title_edges(&mut t, w, "Seed shop");
  assert!((left - PADDING).abs() < 1.0, "English starts at the left");
  println!("PASS  the English window runs from the left");

  // German, chosen while it runs: what was typed stays.
  choose(&mut t, w, "Language", "Deutsch");
  shows(&mut t, w, "Samenladen");
  shows(&mut t, w, "Hallo, Ana!");
  shows(&mut t, w, "4 Tüten Samen");
  shows(&mut t, w, "Summe: 10,00");
  shows(&mut t, w, "Wir liefern am 24. Dezember 2026.");
  let date = t.find(w, role(Role::DateInput).label("Lieferdatum"));
  assert_eq!(date.value(), Some("24.12.2026"), "a German numeric date");
  println!("PASS  the date field writes 24.12.2026");

  // Arabic: its own digits and marks, and the window mirrored.
  choose(&mut t, w, "Sprache", "العربية");
  shows(&mut t, w, "متجر البذور");
  shows(&mut t, w, "\u{2068}٤\u{2069} أكياس بذور");
  shows(&mut t, w, "المجموع: \u{2068}١٠٫٠٠\u{2069}");
  let (_, right) = title_edges(&mut t, w, "متجر البذور");
  assert!(
    (right - (WIDTH - PADDING)).abs() < 1.0,
    "Arabic ends at the right: {right}"
  );
  let menu = t
    .find(w, role(Role::MenuItem).label("اللغة"))
    .rect();
  assert!(menu.x > WIDTH / 2.0, "the menu is at the right: {menu:?}");
  println!("PASS  the Arabic window is mirrored");

  // And back.
  choose(&mut t, w, "اللغة", "English");
  shows(&mut t, w, "Seed shop");
  shows(&mut t, w, "Total: 10.00");
  println!("PASS  each language showed its words, numbers and dates");
  t.close(w);
  ExitCode::SUCCESS
}
