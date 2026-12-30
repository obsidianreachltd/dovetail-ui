//! Dovetail's own dialog chooses a folder where the system has none
//! (D0063).

extern crate dovetail_core as dovetail;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use dovetail::{
  Callback, FileDialog, FileDialogKind, FileFilter, Role, View, use_state,
};
use dovetail_documents::{Document, DocumentFrame, DocumentKind, Question};
use dovetail_macros::{component, ui};
use dovetail_testing::{TestUi, role};

thread_local! {
  static SHOWN: Cell<Option<Document<String>>> = const { Cell::new(None) };
}

#[component]
fn Notes() -> View {
  let doc = use_state(|| {
    Document::new(DocumentKind::new(
      "Note",
      &["note"],
      String::new,
      |text: &String| text.clone().into_bytes(),
      |_| -> Result<String, String> { Ok(String::new()) },
    ))
  })
  .get();
  SHOWN.set(Some(doc));
  ui! { DocumentFrame { file: doc.file(), app: "Notes" } }
}

/// What a dialog answered: nothing yet, or its answer.
type Answer = Rc<RefCell<Option<Option<PathBuf>>>>;

/// Shows `dialog` in the frame.
fn show(dialog: FileDialog) -> (TestUi, Answer) {
  let mut ui = TestUi::new(ui! { Notes {} });
  let answer = Answer::default();
  let done = {
    let answer = answer.clone();
    Callback::new(move |path| *answer.borrow_mut() = Some(path))
  };
  let file = SHOWN.get().expect("shown").file();
  file.set_question(Some(Question::ChooseFile(dialog, done)));
  ui.update();
  (ui, answer)
}

/// A folder holding the folders `inner` (with `deep` in it) and `.hidden`,
/// and a file.
fn tree(name: &str) -> PathBuf {
  let dir = std::env::temp_dir()
    .join(format!("dovetail-choose-{name}-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  for made in ["inner/deep", ".hidden"] {
    std::fs::create_dir_all(dir.join(made)).expect("a folder");
  }
  std::fs::write(dir.join("a.note"), "a").expect("a file");
  dir
}

#[test]
fn a_press_goes_into_a_folder_and_choose_gives_it() {
  let dir = tree("press");
  // A name and a filter mean nothing for a folder.
  let dialog = FileDialog::choose_folder("Export to")
    .folder(&dir)
    .name("a.note")
    .filter(FileFilter::new("Notes", &["note"]));
  assert_eq!(dialog.kind, FileDialogKind::Folder);
  let (mut ui, answer) = show(dialog);

  let option = || role(Role::ListBoxOption);
  assert_eq!(ui.find_all(option()).len(), 1, "{}", ui.describe());
  ui.click(option().label("inner"));
  assert_eq!(*answer.borrow(), None, "nothing is chosen yet");
  assert_eq!(ui.find_all(option()).len(), 1, "{}", ui.describe());
  ui.find(option().label("deep"));

  ui.click(role(Role::Button).label("Choose"));
  let chosen = answer
    .borrow()
    .clone()
    .flatten()
    .expect("a folder");
  // Compared as paths, so the separator at the end does not matter.
  assert_eq!(chosen, dir.join("inner"));
  assert!(ui.find_all(role(Role::Dialog)).is_empty(), "it closed");
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_path_that_is_not_a_folder_is_not_chosen() {
  let dir = tree("missing");
  let gone = dir.join("gone");
  let (mut ui, answer) =
    show(FileDialog::choose_folder("Export to").folder(gone));
  ui.click(role(Role::Button).label("Choose"));
  assert_eq!(*answer.borrow(), None, "the dialog stays");
  ui.click(role(Role::Button).label("Cancel"));
  assert_eq!(*answer.borrow(), Some(None));
  let _ = std::fs::remove_dir_all(&dir);
}
