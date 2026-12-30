//! Saving on a task's thread (D0066): the user goes on editing meanwhile,
//! and closing, other saves and recovery copies stay right.

// The macros refer to the core as `::dovetail`.
extern crate dovetail_core as dovetail;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use dovetail_core::Tree;
use dovetail_core::host::{
  run_rescues, run_task_messages, take_close_requests,
};
use dovetail_documents::{
  After, Document, DocumentError, DocumentKind, Question, Recovery, owned,
};

type List = Vec<String>;

/// Holds the tasks back while they make a document's bytes, so that a test
/// can act during a save.
#[derive(Clone, Default)]
struct Gate {
  shut: Arc<AtomicBool>,
  waiting: Arc<AtomicUsize>,
  threads: Arc<Mutex<Vec<ThreadId>>>,
}

impl Gate {
  fn shut(&self) {
    self.shut.store(true, Ordering::SeqCst);
  }

  fn open(&self) {
    self.shut.store(false, Ordering::SeqCst);
  }

  fn pass(&self) {
    self
      .threads
      .lock()
      .unwrap()
      .push(std::thread::current().id());
    self.waiting.fetch_add(1, Ordering::SeqCst);
    while self.shut.load(Ordering::SeqCst) {
      std::thread::sleep(Duration::from_millis(1));
    }
    self.waiting.fetch_sub(1, Ordering::SeqCst);
  }
}

fn to_bytes(list: &List) -> Result<Vec<u8>, String> {
  match list.iter().find(|i| i.starts_with('?')) {
    Some(item) => Err(format!("{item} is not decided")),
    None => Ok(list.join("\n").into_bytes()),
  }
}

/// A list of lines saved on a task, which refuses an item starting with
/// `?` and panics at one starting with `!`.
fn kind(gate: &Gate) -> DocumentKind<List> {
  let gate = gate.clone();
  DocumentKind::new(
    "List",
    &["list"],
    Vec::new,
    to_bytes,
    |bytes| -> Result<List, String> {
      let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
      Ok(text.lines().map(str::to_owned).collect())
    },
  )
  .for_task(move |list: &List| {
    let (list, gate) = (list.clone(), gate.clone());
    move || {
      gate.pass();
      assert!(!list.iter().any(|i| i.starts_with('!')), "a bad item");
      to_bytes(&list)
    }
  })
}

fn folder(name: &str) -> PathBuf {
  let dir = std::env::temp_dir().join(format!(
    "dovetail-saving-test-{name}-{}",
    std::process::id()
  ));
  let _ = std::fs::remove_dir_all(&dir);
  std::fs::create_dir_all(&dir).unwrap();
  dir
}

fn add(
  doc: Document<List>,
  item: &str,
) {
  let item = item.to_owned();
  doc.edit(format!("Add {item}"), move |l| l.push(item));
}

fn wait_until(
  what: &str,
  done: impl Fn() -> bool,
) {
  let start = Instant::now();
  while !done() {
    assert!(
      start.elapsed() < Duration::from_secs(10),
      "waited for {what}"
    );
    run_task_messages();
    std::thread::sleep(Duration::from_millis(2));
  }
}

/// A document with a file, and one edit since.
fn edited(
  gate: &Gate,
  path: &std::path::Path,
) -> (Tree, Document<List>) {
  let (tree, doc) = {
    let gate = gate.clone();
    owned(move || Document::new(kind(&gate)))
  };
  add(doc, "one");
  doc.file().save_to(path).unwrap();
  add(doc, "two");
  (tree, doc)
}

fn read(path: &std::path::Path) -> String {
  std::fs::read_to_string(path).unwrap()
}

#[test]
fn editing_goes_on_during_a_save_and_stays_unsaved() {
  let dir = folder("edit");
  let path = dir.join("a.list");
  let gate = Gate::default();
  let (_tree, doc) = edited(&gate, &path);
  let file = doc.file();
  assert!(!file.is_saving());
  gate.shut();
  file.save(None);
  assert!(file.is_saving());
  assert!(file.is_dirty(), "not saved until it is written");
  assert_eq!(read(&path), "one");
  add(doc, "three");
  gate.open();
  wait_until("the save", || !file.is_saving());
  assert_eq!(read(&path), "one\ntwo", "as it was when Save was chosen");
  assert!(file.is_dirty(), "the later edit is not saved");
  file.history().undo();
  assert!(!file.is_dirty(), "undone back to what was saved");
  let ui = std::thread::current().id();
  assert!(
    gate
      .threads
      .lock()
      .unwrap()
      .iter()
      .all(|t| *t != ui)
  );
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn undoing_to_the_old_file_during_a_save_leaves_unsaved_changes() {
  let dir = folder("undo");
  let path = dir.join("a.list");
  let gate = Gate::default();
  let (_tree, doc) = edited(&gate, &path);
  let file = doc.file();
  gate.shut();
  file.save(None);
  file.history().undo();
  // The file is about to change under it, so closing waits, then asks.
  take_close_requests();
  file.ask(After::Close);
  assert!(take_close_requests().is_empty());
  gate.open();
  wait_until("the save", || !file.is_saving());
  assert!(file.is_dirty());
  assert_eq!(file.question(), Some(Question::Unsaved(After::Close)));
  assert!(take_close_requests().is_empty());
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closing_waits_for_the_save() {
  let dir = folder("close");
  let path = dir.join("a.list");
  let gate = Gate::default();
  let (_tree, doc) = edited(&gate, &path);
  let file = doc.file();
  take_close_requests();
  gate.shut();
  file.save(None);
  file.ask(After::Close);
  assert_eq!(
    file.question(),
    None,
    "what is being saved is not asked about"
  );
  assert!(take_close_requests().is_empty());
  gate.open();
  wait_until("the save", || !file.is_saving());
  assert_eq!(take_close_requests(), [file.close_guard()]);
  assert_eq!(read(&path), "one\ntwo");
  let _ = std::fs::remove_dir_all(&dir);
}

/// Don't save is about the newer edits: the save chosen before still ends.
#[test]
fn dont_save_does_not_cut_a_running_save_short() {
  let dir = folder("dont-save");
  let path = dir.join("a.list");
  let gate = Gate::default();
  let (_tree, doc) = edited(&gate, &path);
  let file = doc.file();
  take_close_requests();
  gate.shut();
  file.save(None);
  add(doc, "three");
  file.ask(After::Close);
  assert_eq!(file.question(), Some(Question::Unsaved(After::Close)));
  file.carry_out(After::Close);
  assert!(take_close_requests().is_empty());
  gate.open();
  wait_until("the save", || !file.is_saving());
  assert_eq!(take_close_requests(), [file.close_guard()]);
  assert_eq!(read(&path), "one\ntwo");
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_and_close_asks_again_about_later_edits() {
  let dir = folder("save-close");
  let path = dir.join("a.list");
  let gate = Gate::default();
  let (_tree, doc) = edited(&gate, &path);
  let file = doc.file();
  take_close_requests();
  gate.shut();
  file.save(Some(After::Close));
  add(doc, "three");
  gate.open();
  wait_until("the save", || !file.is_saving());
  assert_eq!(file.question(), Some(Question::Unsaved(After::Close)));
  file.save(Some(After::Close));
  wait_until("the second save", || !file.is_saving());
  assert_eq!(take_close_requests(), [file.close_guard()]);
  assert_eq!(read(&path), "one\ntwo\nthree");
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_save_says_why_and_does_not_close() {
  let dir = folder("failed");
  let path = dir.join("a.list");
  let gate = Gate::default();
  let (_tree, doc) = edited(&gate, &path);
  let file = doc.file();
  take_close_requests();
  let fails = |item: &str, refused: bool, why: &str| {
    add(doc, item);
    file.save(Some(After::Close));
    wait_until("the save", || !file.is_saving());
    let Some(Question::Failed(e)) = file.question() else {
      panic!("a failure: {:?}", file.question());
    };
    assert_eq!(matches!(e, DocumentError::Refused { .. }), refused, "{e}");
    assert!(e.to_string().contains(why), "{e}");
    assert!(file.is_dirty());
    assert!(take_close_requests().is_empty(), "the window stays");
    assert_eq!(read(&path), "one", "the file is as it was");
    file.history().undo();
  };
  fails("?eggs", true, "?eggs is not decided");
  fails("!eggs", false, "a bad item");
  // The folder is gone, so nothing can be written.
  std::fs::rename(&dir, dir.with_extension("moved")).unwrap();
  file.save(None);
  wait_until("the save", || !file.is_saving());
  assert!(matches!(
    file.question(),
    Some(Question::Failed(DocumentError::Save { .. }))
  ));
  let _ = std::fs::remove_dir_all(dir.with_extension("moved"));
}

/// A newer save that is written first is not replaced by an older one.
#[test]
fn the_newest_save_wins() {
  let dir = folder("order");
  let (path, other) = (dir.join("a.list"), dir.join("b.list"));
  let gate = Gate::default();
  let (_tree, doc) = edited(&gate, &path);
  let file = doc.file();
  gate.shut();
  file.save(None);
  add(doc, "three");
  file.save(None);
  // Saved at once, while two older saves are still running.
  add(doc, "four");
  file.save_to(&path).unwrap();
  assert!(!file.is_dirty());
  gate.open();
  wait_until("the saves", || !file.is_saving());
  assert_eq!(read(&path), "one\ntwo\nthree\nfour");
  assert!(!file.is_dirty());

  // An older save to another file does not take the document there.
  gate.shut();
  add(doc, "five");
  dovetail_core::host::set_file_dialogs(Some(std::rc::Rc::new(Choose(
    other.clone(),
  ))));
  file.save_as(None);
  dovetail_core::host::set_file_dialogs(None);
  assert_eq!(file.path().as_deref(), Some(path.as_path()));
  file.save_to(&path).unwrap();
  gate.open();
  wait_until("the save", || !file.is_saving());
  assert_eq!(file.path(), Some(path));
  assert!(other.exists(), "it was asked for, so it is written");
  let _ = std::fs::remove_dir_all(&dir);
}

struct Choose(PathBuf);

impl dovetail_core::host::FileDialogs for Choose {
  fn show(
    &self,
    _: dovetail_core::FileDialog,
    done: dovetail_core::Callback<Option<PathBuf>>,
  ) -> Result<(), dovetail_core::NoDialog> {
    done.call(Some(self.0.clone()));
    Ok(())
  }
}

/// Save during a first Save As goes to the file that was chosen.
#[test]
fn save_during_save_as_uses_the_new_file() {
  let dir = folder("save-as");
  let path = dir.join("new.list");
  let gate = Gate::default();
  let (_tree, doc) = {
    let gate = gate.clone();
    owned(move || Document::new(kind(&gate)))
  };
  let file = doc.file();
  add(doc, "one");
  dovetail_core::host::set_file_dialogs(Some(std::rc::Rc::new(Choose(
    path.clone(),
  ))));
  gate.shut();
  file.save(None);
  dovetail_core::host::set_file_dialogs(None);
  // Chosen twice with nothing changed, it is saved once.
  file.save(None);
  add(doc, "two");
  file.save(None);
  assert_eq!(file.question(), None, "no file is asked for again");
  wait_until("both tasks", || gate.waiting.load(Ordering::SeqCst) == 2);
  gate.open();
  wait_until("the saves", || !file.is_saving());
  assert_eq!(gate.threads.lock().unwrap().len(), 2);
  assert_eq!(read(&path), "one\ntwo");
  assert_eq!(file.path(), Some(path));
  assert!(!file.is_dirty());
  let _ = std::fs::remove_dir_all(&dir);
}

/// A document opened in place of the one being saved keeps its own state.
#[test]
fn a_save_does_not_change_the_document_that_came_after() {
  let dir = folder("replaced");
  let path = dir.join("a.list");
  let gate = Gate::default();
  let (_tree, doc) = edited(&gate, &path);
  let file = doc.file();
  gate.shut();
  file.save(None);
  file.new_document();
  add(doc, "new");
  gate.open();
  wait_until("the save", || !file.is_saving());
  assert_eq!(read(&path), "one\ntwo");
  assert_eq!(file.path(), None);
  assert!(file.is_dirty());
  let _ = std::fs::remove_dir_all(&dir);
}

/// The save outlives the component that made the document (D0046).
#[test]
fn a_save_ends_after_its_document_goes() {
  let dir = folder("gone");
  let path = dir.join("a.list");
  let gate = Gate::default();
  let (tree, doc) = edited(&gate, &path);
  gate.shut();
  doc.file().save(None);
  drop(tree);
  gate.open();
  wait_until("the file", || read(&path) == "one\ntwo");
  let _ = std::fs::remove_dir_all(&dir);
}

/// Recovery copies are written on a task too, and saving removes one that
/// is still being written.
#[test]
fn recovery_copies_are_written_on_a_task() {
  let dir = folder("recovery");
  let path = dir.join("a.list");
  let gate = Gate::default();
  let recovery = Recovery::new(dir.join("recovery"))
    .with_delays(Duration::from_millis(10), Duration::from_secs(5));
  let (tree, doc) = {
    let (gate, recovery) = (gate.clone(), recovery.clone());
    owned(move || {
      let doc = Document::new(kind(&gate));
      doc.file().keep_recovery(recovery);
      doc
    })
  };
  let file = doc.file();
  let in_task = || gate.waiting.load(Ordering::SeqCst) == 1;
  gate.shut();
  add(doc, "one");
  wait_until("the first copy to start", in_task);
  // An edit while it is written gets a copy after it.
  add(doc, "two");
  std::thread::sleep(Duration::from_millis(30));
  run_task_messages();
  gate.open();
  let kept = || {
    file
      .snapshot_file()
      .is_some_and(|f| read(&f).ends_with("\n\none\ntwo"))
  };
  wait_until("a copy of both", kept);

  // Saved while a copy is being written: none is left.
  gate.shut();
  add(doc, "three");
  wait_until("another copy to start", in_task);
  file.save_to(&path).unwrap();
  assert_eq!(file.snapshot_file(), None);
  gate.open();
  wait_until("the copy's task", || {
    gate.waiting.load(Ordering::SeqCst) == 0
      && dovetail_core::host::tasks_running() == 0
  });
  assert_eq!(file.snapshot_file(), None, "saved work is not kept again");

  // A panic does not wait for the task.
  gate.shut();
  add(doc, "four");
  wait_until("a copy to start", in_task);
  assert_eq!(run_rescues(), ["a recovery copy of a List was written"]);
  drop(tree);
  gate.open();
  wait_until("the task to let go", || recovery.found().len() == 1);
  assert_eq!(recovery.found()[0].bytes, b"one\ntwo\nthree\nfour");
  let _ = std::fs::remove_dir_all(&dir);
}
