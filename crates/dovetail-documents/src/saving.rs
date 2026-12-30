//! Saving on a task's thread (D0066), for kinds that can copy their data
//! there with [`DocumentKind::for_task`](crate::DocumentKind::for_task).
//!
//! Each save has a number and a task of its own, which starts at once. The
//! numbers keep an older save from replacing the file, or the document's
//! state, that a newer one left.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use dovetail::{Callback, TaskEnd, spawn_task};

use crate::document::{After, DocumentFile, Question, TaskBytes};
use crate::error::DocumentError;

/// What to do once no save is running.
#[derive(Clone, Debug)]
pub(crate) enum Then {
  /// Do it, or ask first if there are unsaved changes by then.
  Ask(After),
  /// Do it: the user has already chosen not to save the rest.
  CarryOut(After),
}

/// A save whose task has not ended.
struct Running {
  number: u64,
  path: PathBuf,
  version: u64,
}

/// A document's saves.
#[derive(Default)]
pub(crate) struct Saves {
  /// The number the next save gets.
  next: u64,
  /// Saves with a lower number no longer change the document's file or
  /// what counts as saved: a newer one did, or the document was replaced.
  settled: u64,
  running: Vec<Running>,
  pub(crate) then: Option<Then>,
  order: WriteOrder,
}

impl Saves {
  /// Leaves the document's state alone when the saves made so far end.
  pub(crate) fn settle(&mut self) {
    self.settled = self.next;
  }

  /// The newest running save that is still of this document.
  fn newest(&self) -> Option<&Running> {
    self
      .running
      .last()
      .filter(|r| r.number >= self.settled)
  }
}

/// The newest save written to each file, shared with the tasks. It is held
/// while a file is written, so one document's saves are written in turn.
#[derive(Clone, Default)]
pub(crate) struct WriteOrder(Arc<Mutex<HashMap<PathBuf, u64>>>);

impl WriteOrder {
  /// Writes `bytes` to `path`, unless a newer save already did.
  pub(crate) fn write(
    &self,
    path: &Path,
    number: u64,
    bytes: &[u8],
  ) -> io::Result<()> {
    let mut written = self
      .0
      .lock()
      .unwrap_or_else(PoisonError::into_inner);
    if written.get(path).is_some_and(|n| *n > number) {
      return Ok(());
    }
    dovetail::write_whole(path, bytes)?;
    written.insert(path.to_owned(), number);
    Ok(())
  }
}

impl DocumentFile {
  /// True while a save runs on a task's thread, for an application that
  /// shows it. A component that reads it is built again when it changes.
  /// It is only ever true for a kind with
  /// [`for_task`](crate::DocumentKind::for_task).
  pub fn is_saving(self) -> bool {
    self.0.map(|s| !s.saves.running.is_empty())
  }

  /// True while the newest save is of the document as it is now.
  pub(crate) fn is_saving_this(self) -> bool {
    self.0.map(|s| {
      s.saves
        .newest()
        .is_some_and(|r| r.version == s.version)
    })
  }

  /// The file the newest save is writing, which is the document's once it
  /// ends.
  pub(crate) fn saving_path(self) -> Option<PathBuf> {
    self
      .0
      .map(|s| s.saves.newest().map(|r| r.path.clone()))
  }

  /// Does `then` once no save is running.
  pub(crate) fn after_saves(
    self,
    then: Then,
  ) {
    self.0.update(|s| s.saves.then = Some(then));
  }

  /// A new save's number, and the order it is written in.
  pub(crate) fn new_save(self) -> (u64, WriteOrder) {
    let mut number = 0;
    self.0.update(|s| {
      number = s.saves.next;
      s.saves.next += 1;
    });
    (number, self.0.map(|s| s.saves.order.clone()))
  }

  /// Saves to `path` on a task's thread, then does `after`, asking first if
  /// the document was changed meanwhile.
  pub(crate) fn save_on_task(
    self,
    path: &Path,
    to_bytes: TaskBytes,
    after: Option<After>,
  ) {
    self.set_question(None);
    if let Some(after) = after {
      self.after_saves(Then::Ask(after));
    }
    if self.is_saving_this() && self.saving_path().as_deref() == Some(path) {
      return;
    }
    let (number, order) = self.new_save();
    let path = path.to_owned();
    self.0.update(|s| {
      let version = s.version;
      s.saves
        .running
        .push(Running { number, path: path.clone(), version });
    });
    // With no owner: the user asked for the save, so it is written even if
    // the component that made the document goes (D0046).
    dovetail::with_owner(None, || {
      let to = path.clone();
      spawn_task(
        move |_| {
          let bytes = to_bytes().map_err(|e| DocumentError::Refused {
            path: to.clone(),
            source: Arc::from(e),
          })?;
          order
            .write(&to, number, &bytes)
            .map_err(|e| save_error(&to, e))
        },
        None,
        Callback::new(move |end| {
          self.save_ended(
            number,
            match end {
              TaskEnd::Done(()) => Ok(()),
              TaskEnd::Failed(e) => Err(e),
              TaskEnd::Panicked(why) => {
                Err(save_error(&path, io::Error::other(why)))
              },
              // Nothing cancels a save.
              TaskEnd::Cancelled => {
                Err(save_error(&path, io::ErrorKind::Interrupted.into()))
              },
            },
          );
        }),
      )
    });
  }

  /// A save's task ended.
  fn save_ended(
    self,
    number: u64,
    result: Result<(), DocumentError>,
  ) {
    let Ok(owner) = self.0.try_map(|s| s.owner) else {
      // The document went while it was saved, so no one can be asked.
      if let Err(e) = result {
        dovetail::error!("documents", "{e}");
      }
      return;
    };
    let mut saved = None;
    self.0.update(|s| {
      let Some(at) = s
        .saves
        .running
        .iter()
        .position(|r| r.number == number)
      else {
        return;
      };
      let run = s.saves.running.remove(at);
      if result.is_err() {
        s.saves.then = None;
        return;
      }
      if number >= s.saves.settled {
        s.saves.settled = number + 1;
        s.path = Some(run.path.clone());
        s.saved = run.version;
      }
      saved = Some(run.path);
    });
    if let Some(path) = saved {
      self.note_recent(&path);
      // Removes the snapshot, or keeps the edits made meanwhile.
      self.changed();
    }
    if let Err(e) = result {
      self.set_question(Some(Question::Failed(e)));
    }
    if self.is_saving() {
      return;
    }
    let mut then = None;
    self.0.update(|s| then = s.saves.then.take());
    // As the component that made the document, not as no component.
    dovetail::with_owner(owner, || match then {
      Some(Then::Ask(after)) => self.ask(after),
      Some(Then::CarryOut(after)) => self.carry_out(after),
      None => {},
    });
  }

  /// Writes a snapshot because edits stopped or went on for long: on a
  /// task's thread when the kind can, and here otherwise.
  pub(crate) fn write_snapshot_soon(self) {
    let Some(copy) = self.0.map(|s| s.ops.for_task.clone()) else {
      self.write_snapshot();
      return;
    };
    if !self.is_dirty() {
      return;
    }
    let mut writer = None;
    self.0.update(|s| {
      let Some(snaps) = s.snapshots.as_mut() else {
        return;
      };
      if snaps.writing {
        snaps.again = true;
        return;
      }
      snaps.writing = true;
      snaps.pending_since = None;
      writer = Some(snaps.writer(s.kind.clone(), s.path.clone()));
    });
    let Some(writer) = writer else {
      return;
    };
    let to_bytes = copy();
    let owner = self.0.map(|s| s.owner);
    dovetail::with_owner(owner, || {
      spawn_task(
        move |_| {
          let bytes = to_bytes().map_err(|e| e.to_string())?;
          writer.write(&bytes).map_err(|e| e.to_string())
        },
        None,
        Callback::new(move |end| {
          if let TaskEnd::Failed(why) | TaskEnd::Panicked(why) = end {
            dovetail::warning!(
              "documents",
              "unsaved work could not be kept: {why}"
            );
          }
          let mut again = false;
          self.0.update(|s| {
            if let Some(snaps) = s.snapshots.as_mut() {
              snaps.writing = false;
              again = std::mem::take(&mut snaps.again);
            }
          });
          if again {
            self.write_snapshot_soon();
          }
        }),
      )
    });
  }
}

fn save_error(
  path: &Path,
  source: io::Error,
) -> DocumentError {
  DocumentError::Save {
    path: path.to_owned(),
    source: Arc::new(source),
  }
}
