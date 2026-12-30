//! Documents for Dovetail UI (M11): saving, opening, unsaved changes,
//! recovery after a crash, and long-running work (decision D0017).
//!
//! - [`Document`] holds an application's data outside every widget. The
//!   data changes only through [`Document::edit`], which makes an undoable
//!   step, so every edit can be a command.
//! - [`DocumentKind`] says how the data is written to a file and read back:
//!   the format is the application's own. [`DocumentKind::for_task`] saves
//!   large documents on another thread.
//! - [`DocumentFile`] knows the document's file and whether it has unsaved
//!   changes. [`DocumentFile::add_commands`] defines New, Open, Save, Save
//!   As, Undo and Redo.
//! - [`DocumentFrame`] goes round the window's content. It sets the
//!   window's title, asks before closing with unsaved changes, and shows
//!   the document's questions.
//! - [`Recovery`] keeps snapshots of unsaved work, and finds what a program
//!   that stopped left behind.
//! - [`TaskProgress`] shows a task's progress, from
//!   `dovetail_core::spawn_task`, with a Cancel button.
//! - [`TaskbarTask`] shows a task's progress on the taskbar button or dock
//!   icon, and [`Badge`] a count (M23).
//!
//! Open and Save As use the system's file dialogs where there are some,
//! and a dialog of Dovetail's own elsewhere.
//!
//! A document of notes, one to a line: edited, undone, saved and opened
//! again.
//!
//! ```
//! use dovetail_documents::{Document, DocumentKind};
//!
//! /// Notes are saved one to a line.
//! fn notes() -> DocumentKind<Vec<String>> {
//!   DocumentKind::new(
//!     "Notes",
//!     &["notes"],
//!     Vec::new,
//!     |notes: &Vec<String>| notes.join("\n").into_bytes(),
//!     |bytes| -> Result<Vec<String>, String> {
//!       let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
//!       Ok(text.lines().map(str::to_owned).collect())
//!     },
//!   )
//! }
//!
//! // An application makes it while a component builds, with
//! // `use_state(|| Document::new(notes())).get()`.
//! # let (_tree, doc) = dovetail_documents::owned(|| Document::new(notes()));
//! doc.edit("Add note", |n| n.push("Buy milk".into()));
//! doc.edit("Add note", |n| n.push("Call Ann".into()));
//! doc.file().history().undo();
//! assert_eq!(doc.get(), ["Buy milk"]);
//!
//! let name = format!("todo-{}.notes", std::process::id());
//! let path = std::env::temp_dir().join(name);
//! doc.file().save_to(&path).unwrap();
//! assert!(!doc.file().is_dirty());
//!
//! # let (_other, other) = dovetail_documents::owned(|| Document::new(notes()));
//! other.file().open_from(&path).unwrap();
//! assert_eq!(other.get(), doc.get());
//! # std::fs::remove_file(&path).unwrap();
//! ```

// The macros refer to the core as `::dovetail`.
extern crate dovetail_core as dovetail;

dovetail_locale::messages!(complete);

mod document;
mod error;
mod recent;
mod recovery;
mod saving;
mod taskbar;
mod views;

pub use document::{
  After, Document, DocumentFile, DocumentKind, FileState, IntoSaved, Question,
};
pub use error::{DocumentError, FormatError};
pub use recent::{MENU_FILES, RecentFiles};
pub use recovery::{Recovered, Recovery};
pub use taskbar::{Badge, TaskState, TaskbarTask};
pub use views::{DocumentFrame, TaskProgress};

/// State for tests: made while a component builds, as all state must be,
/// and kept while the returned tree lives.
#[doc(hidden)]
pub fn owned<T: Clone + 'static>(
  make: impl FnOnce() -> T + 'static
) -> (dovetail::Tree, T) {
  use std::any::Any;
  use std::cell::RefCell;

  type Maker = Box<dyn FnOnce() -> Box<dyn Any>>;
  thread_local! {
    static MAKE: RefCell<Option<Maker>> = RefCell::new(None);
    static MADE: RefCell<Option<Box<dyn Any>>> = RefCell::new(None);
  }
  struct Host;
  impl dovetail::Component for Host {
    type Props = ();

    fn build(
      _: &(),
      _: &mut dovetail::BuildContext<'_>,
    ) -> dovetail::View {
      if let Some(make) = MAKE.with_borrow_mut(Option::take) {
        let made = make();
        MADE.with_borrow_mut(|m| *m = Some(made));
      }
      dovetail::View::Empty
    }
  }
  MAKE.with_borrow_mut(|m| {
    *m = Some(Box::new(move || Box::new(make()) as Box<dyn Any>));
  });
  let mut tree = dovetail::Tree::new();
  tree.mount(dovetail::View::component::<Host>(()));
  let made = MADE
    .with_borrow_mut(Option::take)
    .expect("made while building")
    .downcast::<T>()
    .expect("the type asked for");
  (tree, *made)
}
