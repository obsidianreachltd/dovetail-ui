//! What a test can check of the log and of panics (M29, D0045):
//! `TestUi::logged` returns what was logged on the test's thread, and
//! `TestUi::rescue` runs the rescues a panic would.

use dovetail::log::Level;
use dovetail::prelude::*;
use dovetail_testing::{TestUi, label};

#[component]
fn Saver() -> View {
  dovetail::detail!("app", "built");
  ui! {
    Column {
      Button {
        text: "Save",
        on_click: move |_| dovetail::warning!("files", "board.txt could not be saved"),
      }
      Button {
        text: "Open",
        on_click: move |_| dovetail::info!("files", "opened board.txt"),
      }
    }
  }
}

fn messages(records: &[dovetail::log::Record]) -> Vec<String> {
  records
    .iter()
    .map(|r| format!("{} {}: {}", r.level, r.part, r.message))
    .collect()
}

#[test]
fn a_test_reads_what_its_components_logged() {
  let mut ui = TestUi::new(ui! { Saver {} });
  // The first build logged a detail, which the default filter does not
  // keep, but a test sees.
  assert_eq!(messages(&ui.logged(Level::Detail)), ["detail app: built"]);
  assert!(ui.logged(Level::Info).is_empty());
  ui.click(label("Open"));
  ui.click(label("Save"));
  assert_eq!(
    messages(&ui.logged(Level::Warning)),
    ["warning files: board.txt could not be saved"]
  );
  assert_eq!(
    messages(&ui.logged(Level::Info)),
    [
      "info files: opened board.txt",
      "warning files: board.txt could not be saved",
    ]
  );
}

#[test]
fn each_test_sees_only_its_own_messages() {
  let ui = TestUi::new(ui! { Saver {} });
  let other = std::thread::spawn(|| {
    dovetail::error!("app", "from another thread");
    let ui = TestUi::new(ui! { Saver {} });
    dovetail::error!("app", "from the other test");
    messages(&ui.logged(Level::Error))
  })
  .join()
  .unwrap();
  assert_eq!(other, ["error app: from the other test"]);
  assert!(ui.logged(Level::Error).is_empty());
}

#[component]
fn Careful() -> View {
  let edits = use_state(|| 0);
  // Kept while the component lives: the rescue saves the count.
  use_state(move || {
    dovetail::on_panic(move || {
      let n = edits.try_map(|n| *n).ok()?;
      (n > 0).then(|| format!("{n} edits were kept"))
    })
  });
  ui! {
    Button { text: "Edit", on_click: move |_| edits.update(|n| *n += 1) }
  }
}

#[test]
fn a_test_runs_the_rescues_a_panic_would() {
  let mut ui = TestUi::new(ui! { Careful {} });
  assert!(ui.rescue().is_empty(), "nothing to keep yet");
  ui.click(label("Edit"));
  ui.click(label("Edit"));
  assert_eq!(ui.rescue(), ["2 edits were kept"]);
}
