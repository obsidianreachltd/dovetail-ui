//! M29: the standard dialog that shows a panic's report on the next
//! start. Its buttons, its read-only report, what assistive tools read,
//! and its words in German and Arabic.

extern crate dovetail_core as dovetail;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use dovetail::{CrashReport, Locale, NamedKey, Role, View, use_state};
use dovetail_controls::{Column, CrashReportDialog, Text};
use dovetail_macros::{component, ui};
use dovetail_testing::{Options, TestUi, role, text};

const REPORT: &str = "Board Editor 1.0, Dovetail 0.1.0, windows x86_64\n\
                      The program panicked at src/board.rs:12:5:\n\
                      index out of bounds\n";

/// A folder with one report in it, and the report as listed.
fn written(name: &str) -> (PathBuf, CrashReport) {
  let dir = std::env::temp_dir().join(format!(
    "dovetail-crash-dialog-{name}-{}",
    std::process::id()
  ));
  let _ = std::fs::remove_dir_all(&dir);
  dovetail::log::write_crash_report(&dir, REPORT).unwrap();
  let report = dovetail::crash_reports_in(&dir)
    .into_iter()
    .next()
    .expect("the report");
  (dir, report)
}

#[component]
fn Start(report: CrashReport) -> View {
  let shown = use_state(|| true);
  let inside = if shown.get() {
    ui! { CrashReportDialog { report: report, on_close: move |()| shown.set(false) } }
  } else {
    ui! { Text { value: "closed" } }
  };
  ui! { Column { { inside } } }
}

fn open(
  report: CrashReport,
  options: Options,
) -> TestUi {
  TestUi::with_options(ui! { Start { report: report } }, options)
}

fn big() -> Options {
  Options {
    size: (800.0, 600.0).into(),
    ..Options::default()
  }
}

#[test]
fn the_dialog_says_what_happened_and_shows_the_report_read_only() {
  let (dir, report) = written("shows");
  let mut ui = open(report, big());
  let dialog = ui.find(role(Role::Dialog));
  assert_eq!(dialog.label(), Some("The program stopped unexpectedly"));
  let report_box = role(Role::MultilineTextInput).label("Report");
  let found = ui.find(report_box.clone());
  assert!(found.node().read_only, "assistive tools are told");
  assert_eq!(found.value(), Some(REPORT));
  // The first button takes focus, so Enter would close.
  assert_eq!(
    ui.focused()
      .and_then(|f| f.label().map(str::to_owned))
      .as_deref(),
    Some("Close")
  );
  // Typing in the report changes nothing.
  ui.click(report_box.clone());
  ui.press(dovetail::KeyEvent::named(NamedKey::End));
  ui.type_text("more");
  ui.key(NamedKey::Backspace);
  assert_eq!(ui.find(report_box).value(), Some(REPORT));
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn copy_puts_the_report_on_the_clipboard_and_open_folder_shows_its_folder() {
  let (dir, report) = written("copy");
  let asked: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
  let into = Rc::clone(&asked);
  dovetail::host::set_folder_opener(Some(Rc::new(move |p: &Path| {
    into.borrow_mut().push(p.to_owned());
    true
  })));
  let mut ui = open(report, big());
  ui.click(role(Role::Button).label("Copy"));
  assert_eq!(ui.clipboard().as_deref(), Some(REPORT));
  ui.find(role(Role::Button).label("Copied"));
  ui.click(role(Role::Button).label("Open folder"));
  assert_eq!(*asked.borrow(), std::slice::from_ref(&dir));
  dovetail::host::set_folder_opener(None);
  // Neither closes the dialog, nor marks the report seen.
  ui.find(role(Role::Dialog));
  assert_eq!(dovetail::crash_reports_in(&dir).len(), 1);
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn close_and_escape_mark_the_report_seen() {
  for (name, by_escape) in [("close", false), ("escape", true)] {
    let (dir, report) = written(name);
    let mut ui = open(report, big());
    if by_escape {
      ui.key(NamedKey::Escape);
    } else {
      ui.click(role(Role::Button).label("Close"));
    }
    assert!(!ui.has(role(Role::Dialog)), "{name}");
    ui.find(text("closed"));
    assert!(dovetail::crash_reports_in(&dir).is_empty(), "{name}: seen");
    let _ = std::fs::remove_dir_all(&dir);
  }
}

#[test]
fn the_dialog_speaks_german_and_arabic() {
  for (tag, title, close) in [
    (
      "de-DE",
      "Das Programm wurde unerwartet beendet",
      "Schließen",
    ),
    // The name is kept apart from the right-to-left words around it.
    (
      "ar-EG",
      "توقف \u{2068}البرنامج\u{2069} بشكل غير متوقع",
      "إغلاق",
    ),
  ] {
    let (dir, report) = written(tag);
    let locale = Locale::parse(tag).unwrap();
    let ui = open(report, big().in_locale(locale));
    assert_eq!(ui.find(role(Role::Dialog)).label(), Some(title), "{tag}");
    ui.find(role(Role::Button).label(close));
    let _ = std::fs::remove_dir_all(&dir);
  }
}
