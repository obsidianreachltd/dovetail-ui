//! The text of a document's dialogs wraps, so all of it can be read.

extern crate dovetail_core as dovetail;

use std::cell::Cell;

use dovetail::{Callback, Progress, Role, View, use_state};
use dovetail_documents::{
  Document, DocumentFrame, DocumentKind, Question, TaskProgress,
};
use dovetail_layout::Content;
use dovetail_macros::{component, ui};
use dovetail_testing::{TestUi, role};

const REASON: &str = "it holds a part that is not decided yet, and a file \
                      with one of those cannot be opened again";

thread_local! {
  static SHOWN: Cell<Option<Document<String>>> = const { Cell::new(None) };
}

/// A document that always refuses to be saved, in its frame.
#[component]
fn Refusing() -> View {
  let doc = use_state(|| {
    Document::new(DocumentKind::new(
      "Note",
      &["note"],
      String::new,
      |_: &String| -> Result<Vec<u8>, String> { Err(REASON.into()) },
      |_| -> Result<String, String> { Ok(String::new()) },
    ))
  })
  .get();
  SHOWN.set(Some(doc));
  ui! { DocumentFrame { file: doc.file(), app: "Notes" } }
}

/// Checks that the text holding `part` is on several lines, inside the
/// dialog.
#[track_caller]
fn wraps_inside(
  ui: &TestUi,
  part: &str,
) {
  let panel = ui.find(role(Role::Dialog)).rect();
  let text = ui
    .layout()
    .boxes()
    .iter()
    .find(|b| {
      matches!(&b.content, Content::Text { text, .. } if text.contains(part))
    })
    .unwrap_or_else(|| panic!("no {part:?} in {}", ui.describe()))
    .rect;
  assert!(
    text.x >= panel.x && text.x + text.width <= panel.x + panel.width,
    "{text:?} is outside {panel:?}"
  );
  assert!(text.height > 30.0, "{text:?} is one line");
}

#[test]
fn a_long_reason_for_a_failure_stays_in_the_dialog() {
  let mut ui = TestUi::new(ui! { Refusing {} });
  let file = SHOWN.get().expect("shown").file();
  // The reason comes after a path with nowhere to break.
  let path = std::env::temp_dir()
    .join("dovetail_a_folder_with_a_long_name".repeat(4))
    .join("a.note");
  let error = file.save_to(&path).expect_err("refused");
  file.set_question(Some(Question::Failed(error)));
  ui.update();
  wraps_inside(&ui, REASON);
}

#[test]
fn a_long_progress_message_stays_in_the_dialog() {
  let progress = Progress {
    message: format!("Reading {}", "a_long_name_".repeat(12)),
    ..Progress::default()
  };
  let ui = TestUi::new(ui! {
    TaskProgress {
      title: "Reading",
      progress: Some(progress),
      on_cancel: Callback::new(|()| {}),
    }
  });
  wraps_inside(&ui, "a_long_name_");
}
