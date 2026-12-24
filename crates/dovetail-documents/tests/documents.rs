//! The document model without a window: edits and undo, unsaved changes,
//! saving and opening, the file commands and questions, and recovery.

// The macros refer to the core as `::dovetail`.
extern crate dovetail_core as dovetail;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use dovetail_commands::Commands;
use dovetail_core::host::{
  FileDialogs, run_rescues, run_task_messages, set_file_dialogs,
  take_close_requests, take_kept_open,
};
use dovetail_core::{Callback, FileDialog, NoDialog};
use dovetail_documents::{
  After, Document, DocumentKind, Question, Recovery, owned,
};

type List = Vec<String>;

/// A list of lines, saved one per line. A line starting with `!` cannot
/// be read.
fn kind() -> DocumentKind<List> {
  DocumentKind::new(
    "List",
    &["list"],
    Vec::new,
    |l: &List| l.join("\n").into_bytes(),
    |bytes| -> Result<List, String> {
      let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
      if text.starts_with('!') {
        return Err("not a list".into());
      }
      Ok(text.lines().map(str::to_owned).collect())
    },
  )
}

fn folder(name: &str) -> PathBuf {
  let dir = std::env::temp_dir().join(format!(
    "dovetail-documents-test-{name}-{}",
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

#[test]
fn edits_undo_and_unsaved_changes() {
  let (_tree, doc) = owned(|| Document::new(kind()));
  let file = doc.file();
  assert!(!file.is_dirty());
  assert_eq!(file.title("Lists"), "Untitled - Lists");
  add(doc, "milk");
  add(doc, "eggs");
  assert_eq!(doc.get(), ["milk", "eggs"]);
  assert!(file.is_dirty());
  assert_eq!(file.title("Lists"), "Untitled* - Lists");
  let history = file.history();
  assert_eq!(history.undo_name().as_deref(), Some("Add eggs"));
  history.undo();
  history.undo();
  assert!(doc.get().is_empty());
  assert!(!file.is_dirty(), "undone back to the start is unchanged");
  history.redo();
  assert!(file.is_dirty());

  let dir = folder("undo");
  let path = dir.join("shop.list");
  file.save_to(&path).unwrap();
  assert!(!file.is_dirty());
  assert_eq!(file.title("Lists"), "shop.list - Lists");
  history.undo();
  assert!(file.is_dirty(), "undone past the save");
  history.redo();
  assert!(!file.is_dirty(), "redone back to what was saved");
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn typing_in_one_field_undoes_as_one_step() {
  let (_tree, doc) = owned(|| Document::new(kind()));
  let file = doc.file();
  add(doc, "to");
  for typed in ["tom", "toma", "tomato"] {
    doc.edit_joined("Rename", "item 0", move |l| l[0] = typed.into());
  }
  // Another field's key starts a step of its own.
  doc.edit_joined("Add note", "item 1", |l| l.push("note".into()));
  assert_eq!(doc.get(), ["tomato", "note"]);
  let history = file.history();
  history.undo();
  assert_eq!(doc.get(), ["tomato"]);
  history.undo();
  assert_eq!(doc.get(), ["to"], "the typing is one step");
  assert!(file.is_dirty());
  history.undo();
  assert!(!file.is_dirty(), "back to the start is unchanged");
  history.redo();
  history.redo();
  assert_eq!(doc.get(), ["tomato"], "redone to the end of the typing");
}

#[test]
fn saving_and_opening_give_the_same_document() {
  let dir = folder("round-trip");
  let path = dir.join("a.list");
  let (_a, first) = owned(|| Document::new(kind()));
  for item in ["one", "two", "three \u{2713}"] {
    add(first, item);
  }
  first.file().save_to(&path).unwrap();
  assert_eq!(first.file().path().as_deref(), Some(path.as_path()));

  let (_b, second) = owned(|| Document::new(kind()));
  add(second, "something else");
  second.file().open_from(&path).unwrap();
  assert_eq!(second.get(), first.get());
  assert!(!second.file().is_dirty());
  assert!(!second.file().history().can_undo(), "a new history");
  assert_eq!(second.file().name(), "a.list");
  // No file is left over from saving.
  let names: Vec<_> = std::fs::read_dir(&dir)
    .unwrap()
    .flatten()
    .map(|e| e.file_name())
    .collect();
  assert_eq!(names, ["a.list"]);
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn failures_change_nothing() {
  let dir = folder("failures");
  let (_tree, doc) = owned(|| Document::new(kind()));
  add(doc, "kept");
  let missing = dir.join("no such folder").join("x.list");
  let e = doc.file().save_to(&missing).unwrap_err();
  assert!(matches!(e, dovetail_documents::DocumentError::Save { .. }));
  assert!(e.to_string().contains("could not be saved"), "{e}");
  assert!(std::error::Error::source(&e).is_some());
  assert!(doc.file().is_dirty());
  assert_eq!(doc.file().path(), None);

  let bad = dir.join("bad.list");
  std::fs::write(&bad, "!broken").unwrap();
  let e = doc.file().open_from(&bad).unwrap_err();
  assert!(matches!(
    e,
    dovetail_documents::DocumentError::Format { .. }
  ));
  assert_eq!(e.path(), Some(bad.as_path()));
  assert!(
    e.to_string()
      .contains("could not be read: not a list"),
    "{e}"
  );
  assert_eq!(doc.get(), ["kept"]);
  assert!(doc.file().is_dirty());
  assert!(
    doc
      .file()
      .open_from(&dir.join("gone.list"))
      .is_err()
  );
  let _ = std::fs::remove_dir_all(&dir);
}

/// File dialogs that answer with the paths given, in turn.
struct Answers(RefCell<Vec<Option<PathBuf>>>, RefCell<Vec<FileDialog>>);

impl FileDialogs for Answers {
  fn show(
    &self,
    dialog: FileDialog,
    done: Callback<Option<PathBuf>>,
  ) -> Result<(), NoDialog> {
    self.1.borrow_mut().push(dialog);
    let answer = self.0.borrow_mut().remove(0);
    done.call(answer);
    Ok(())
  }
}

#[test]
fn file_commands_ask_about_unsaved_changes() {
  let dir = folder("commands");
  let (_tree, (doc, commands)) = owned(|| {
    let doc = Document::new(kind());
    let commands = doc.file().add_commands(Commands::new());
    (doc, commands)
  });
  let file = doc.file();
  let saved = dir.join("saved.list");
  let answers = Rc::new(Answers(
    RefCell::new(vec![
      None,
      Some(saved.clone()),
      Some(saved.clone()),
    ]),
    RefCell::new(Vec::new()),
  ));
  set_file_dialogs(Some(answers.clone()));

  add(doc, "a");
  assert!(commands.run("edit.undo"));
  assert!(doc.get().is_empty());
  assert!(commands.run("edit.redo"));

  // Save with no file asks for one; cancelled, nothing happens.
  assert!(commands.run("file.save"));
  assert!(file.is_dirty());
  assert!(!saved.exists());
  // Asked again, it saves.
  assert!(commands.run("file.save"));
  assert!(!file.is_dirty());
  assert!(saved.exists());
  {
    let shown = answers.1.borrow();
    assert_eq!(shown[1].name.as_deref(), Some("Untitled.list"));
    assert_eq!(shown[1].default_extension(), Some("list"));
  }

  // New with unsaved changes asks first; Don't save starts afresh.
  add(doc, "b");
  assert!(commands.run("file.new"));
  assert_eq!(file.question(), Some(Question::Unsaved(After::New)));
  assert_eq!(doc.get(), ["a", "b"], "nothing changes before the answer");
  file.carry_out(After::New);
  assert!(doc.get().is_empty());
  assert_eq!(file.path(), None);
  assert_eq!(file.question(), None);

  // Open without unsaved changes opens at once.
  assert!(commands.run("file.open"));
  assert_eq!(doc.get(), ["a"]);
  assert_eq!(file.path().as_deref(), Some(saved.as_path()));
  {
    let shown = answers.1.borrow();
    // After New there is no file, so no folder to start in.
    assert_eq!(shown[2].kind, dovetail_core::FileDialogKind::Open);
    assert_eq!(shown[2].folder, None);
    assert_eq!(shown[2].filters[0].extensions, ["list"]);
  }
  set_file_dialogs(None);
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn without_system_dialogs_the_frame_shows_its_own() {
  let dir = folder("own-dialog");
  set_file_dialogs(None);
  let (_tree, doc) = owned(|| Document::new(kind()));
  let file = doc.file();
  add(doc, "x");
  file.save(None);
  let Some(Question::ChooseFile(dialog, done)) = file.question() else {
    panic!("the frame's own dialog: {:?}", file.question());
  };
  assert_eq!(dialog.kind, dovetail_core::FileDialogKind::Save);
  let path = dir.join("own.list");
  done.call(Some(path.clone()));
  assert!(path.exists());
  assert!(!file.is_dirty());
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closing_asks_only_with_unsaved_changes() {
  let (_tree, doc) = owned(|| Document::new(kind()));
  let file = doc.file();
  take_close_requests();
  file.ask(After::Close);
  assert_eq!(take_close_requests(), [file.close_guard()]);
  add(doc, "x");
  file.ask(After::Close);
  assert!(take_close_requests().is_empty());
  assert_eq!(file.question(), Some(Question::Unsaved(After::Close)));
  file.carry_out(After::Close);
  assert_eq!(take_close_requests(), [file.close_guard()]);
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
    std::thread::sleep(Duration::from_millis(5));
  }
}

#[test]
fn unsaved_work_is_recovered_after_the_program_stops() {
  let dir = folder("recovery");
  let recovery = Recovery::new(dir.join("recovery"))
    .with_delays(Duration::from_millis(30), Duration::from_secs(5));
  let original = dir.join("work.list");
  let (tree, doc) = {
    let recovery = recovery.clone();
    owned(move || {
      let doc = Document::new(kind());
      doc.file().keep_recovery(recovery);
      doc
    })
  };
  add(doc, "saved line");
  doc.file().save_to(&original).unwrap();
  assert_eq!(doc.file().snapshot_file(), None, "nothing unsaved yet");
  add(doc, "unsaved line");
  wait_until("a snapshot", || doc.file().snapshot_file().is_some());
  assert!(recovery.found().is_empty(), "held while the program runs");

  // Undo back to what was saved: the snapshot goes.
  doc.file().history().undo();
  assert_eq!(doc.file().snapshot_file(), None);
  doc.file().history().redo();
  wait_until("a snapshot again", || doc.file().snapshot_file().is_some());

  // The program stops: its state goes without saving.
  drop(tree);
  let found = recovery.found();
  assert_eq!(found.len(), 1);
  assert_eq!(found[0].original.as_deref(), Some(original.as_path()));

  let (_tree, again) = {
    let recovery = recovery.clone();
    owned(move || {
      let doc = Document::new(kind());
      doc.file().keep_recovery(recovery);
      doc
    })
  };
  let Some(Question::Recover(offered)) = again.file().question() else {
    panic!("recovery offered: {:?}", again.file().question());
  };
  again.file().recover(&offered).unwrap();
  assert_eq!(again.get(), ["saved line", "unsaved line"]);
  assert!(again.file().is_dirty(), "recovered work is not saved yet");
  assert_eq!(again.file().path().as_deref(), Some(original.as_path()));
  assert_eq!(again.file().question(), None);
  assert!(
    again.file().snapshot_file().is_some(),
    "the recovered work is kept again at once"
  );
  assert!(!offered[0].file.exists(), "the old snapshot is gone");

  // Saving removes the snapshot; nothing is offered after that.
  again.file().save_to(&original).unwrap();
  assert_eq!(again.file().snapshot_file(), None);
  assert!(recovery.found().is_empty());
  assert_eq!(
    std::fs::read_to_string(&original).unwrap(),
    "saved line\nunsaved line"
  );
  let _ = Path::new(&dir);
  let _ = std::fs::remove_dir_all(&dir);
}

/// A panic writes a recovery copy at once, without waiting for the
/// edits to stop (M29), and the next start offers it.
#[test]
fn a_panic_writes_a_recovery_copy_of_unsaved_work() {
  let dir = folder("rescue");
  // Snapshots wait long, so only the rescue writes one.
  let recovery = Recovery::new(dir.join("recovery"))
    .with_delays(Duration::from_secs(600), Duration::from_secs(600));
  let (tree, doc) = {
    let recovery = recovery.clone();
    owned(move || {
      let doc = Document::new(kind());
      doc.file().keep_recovery(recovery);
      doc
    })
  };
  assert!(run_rescues().is_empty(), "nothing unsaved, nothing to say");
  add(doc, "unsaved line");
  assert_eq!(doc.file().snapshot_file(), None);
  assert_eq!(run_rescues(), ["a recovery copy of a List was written"]);
  // The program ends without dropping anything; here its state goes.
  drop(tree);
  assert!(
    run_rescues().is_empty(),
    "the rescue went with the document"
  );
  let found = recovery.found();
  assert_eq!(found.len(), 1);
  assert_eq!(found[0].bytes, b"unsaved line");
  let _ = std::fs::remove_dir_all(&dir);
}

/// Recent files are written safely (M34): a write that fails leaves the
/// old list whole, and the next change writes it.
#[test]
fn a_recent_list_that_cannot_be_written_is_left_whole() {
  use dovetail_documents::RecentFiles;

  let dir = folder("recent-whole");
  let list = dir.join("recent.txt");
  let (_tree, recent) = owned({
    let list = list.clone();
    move || RecentFiles::kept_in(Some(list), 3)
  });
  let (a, b) = (dir.join("a.list"), dir.join("b.list"));
  recent.add(&a);
  let old = std::fs::read_to_string(&list).expect("the list");

  // A folder where the fresh file would go stops the write part way.
  std::fs::create_dir_all(dir.join("recent.txt.saving")).unwrap();
  recent.add(&b);
  assert_eq!(
    recent.files(),
    [b.clone(), a.clone()],
    "right while it runs"
  );
  assert_eq!(std::fs::read_to_string(&list).unwrap(), old, "left whole");

  std::fs::remove_dir(dir.join("recent.txt.saving")).unwrap();
  recent.remove(&a);
  let (_tree, again) = owned(move || RecentFiles::kept_in(Some(list), 3));
  assert_eq!(again.files(), [b], "written when it next changes");
  let _ = std::fs::remove_dir_all(&dir);
}

/// Recent files (M21): newest first, with no copies, kept to the limit,
/// read back from their file in a later run, and fed by the document's
/// opening and saving. Opening a recent file asks first about unsaved
/// changes.
#[test]
fn recent_files_are_kept_in_order_and_between_runs() {
  use dovetail_documents::RecentFiles;

  let dir = folder("recent");
  let list = dir.join("settings").join("recent.txt");
  let (tree, (doc, recent)) = owned({
    let list = list.clone();
    move || {
      let recent = RecentFiles::kept_in(Some(list), 3);
      let doc = Document::new(kind());
      doc.file().use_recent(recent);
      (doc, recent)
    }
  });
  let file = doc.file();
  let (a, b, c, d) = (
    dir.join("a.list"),
    dir.join("b.list"),
    dir.join("c.list"),
    dir.join("d.list"),
  );
  for p in [&a, &b] {
    add(doc, "x");
    file.save_to(p).expect("saved");
  }
  assert_eq!(recent.files(), [b.clone(), a.clone()]);
  // Opening one moves it first; nothing is copied.
  file.open_from(&a).expect("opened");
  assert_eq!(recent.files(), [a.clone(), b.clone()]);
  // The limit holds.
  for p in [&c, &d] {
    std::fs::write(p, "y").expect("written");
    recent.add(p);
  }
  assert_eq!(recent.files(), [d.clone(), c.clone(), a.clone()]);
  // A file that went is kept until missing ones are taken out.
  std::fs::remove_file(&c).expect("removed");
  recent.remove_missing();
  assert_eq!(recent.files(), [d.clone(), a.clone()]);
  drop(tree);

  // A later run reads the list back.
  let (_tree, again) = owned({
    let list = list.clone();
    move || RecentFiles::kept_in(Some(list), 3)
  });
  assert_eq!(again.files(), [d.clone(), a.clone()]);
  again.clear();
  let (_tree, cleared) = owned(move || RecentFiles::kept_in(Some(list), 3));
  assert!(cleared.is_empty());

  // Opening a recent file over unsaved changes asks first.
  let (_tree, doc) = owned(|| Document::new(kind()));
  let file = doc.file();
  add(doc, "unsaved");
  file.open_file(a.clone());
  assert_eq!(
    file.question(),
    Some(Question::Unsaved(After::OpenFile(a.clone())))
  );
  file.carry_out(After::OpenFile(a.clone()));
  assert_eq!(file.path(), Some(a));
  assert!(!file.is_dirty());
  let _ = std::fs::remove_dir_all(dir);
}

thread_local! {
  static SHOWN: std::cell::Cell<Option<Document<List>>> =
    const { std::cell::Cell::new(None) };
}

/// A document in its frame, kept where the test can reach it.
#[dovetail_macros::component]
fn Shown() -> dovetail_core::View {
  let doc = dovetail_core::use_state(|| Document::new(kind())).get();
  SHOWN.set(Some(doc));
  dovetail_macros::ui! {
    dovetail_documents::DocumentFrame { file: doc.file(), app: "Lists" }
  }
}

/// The dialog the tree shows now, if there is one.
fn dialog_in(
  tree: &dovetail_core::Tree
) -> Option<<dovetail_controls::Dialog as dovetail_core::Component>::Props> {
  let mut ids: Vec<_> = tree.root().into_iter().collect();
  while let Some(id) = ids.pop() {
    if let Some(props) = tree.props::<dovetail_controls::Dialog>(id) {
      return Some(props.clone());
    }
    ids.extend_from_slice(tree.children(id));
  }
  None
}

/// Cancel in the question tells an application that is quitting to stay.
#[test]
fn cancelling_the_question_keeps_the_window_open() {
  let mut tree = dovetail_core::Tree::new();
  tree.mount(dovetail_macros::ui! { Shown {} });
  let doc = SHOWN.get().expect("shown");
  let file = doc.file();
  add(doc, "x");
  file.ask(After::Close);
  tree.update();
  take_kept_open();
  let asked = dialog_in(&tree).expect("asked");
  asked.on_cancel.call(());
  assert_eq!(file.question(), None);
  assert_eq!(take_kept_open(), [file.close_guard()]);
  assert!(take_close_requests().is_empty());
}

/// The frame's questions in German and Arabic (M22): whole sentences,
/// plurals in Arabic's forms, and a failure's kind in the user's
/// language above the error's own English text.
#[test]
fn questions_are_asked_in_the_users_language() {
  use dovetail_core::Locale;
  use dovetail_locale::Localised;

  let in_locale = |tag: &str| {
    let mut tree = dovetail_core::Tree::new();
    let locale = Some(Locale::parse(tag).unwrap());
    tree.mount(dovetail_macros::ui! { Localised { locale: locale, Shown {} } });
    let doc = SHOWN.get().expect("shown");
    (tree, doc)
  };

  let (mut tree, doc) = in_locale("de");
  let file = doc.file();
  add(doc, "x");
  file.ask(After::Close);
  tree.update();
  let asked = dialog_in(&tree).expect("asked");
  assert_eq!(asked.title, "Nicht gespeicherte Änderungen");
  assert_eq!(
    asked.message,
    "Möchten Sie die Änderungen an Unbenannt vor dem Schließen speichern?"
  );
  let buttons: Vec<&str> = asked
    .buttons
    .iter()
    .map(|b| b.text.as_str())
    .collect();
  assert_eq!(
    buttons,
    [
      "Speichern",
      "Nicht speichern",
      "Abbrechen"
    ]
  );

  let missing = folder("in-german").join("gone.list");
  let error = file
    .open_from(&missing)
    .expect_err("no such file");
  file.set_question(Some(Question::Failed(error.clone())));
  tree.update();
  let failed = dialog_in(&tree).expect("failed");
  assert_eq!(failed.title, "Ein Fehler ist aufgetreten");
  assert_eq!(failed.message, "Die Datei konnte nicht geöffnet werden.");
  assert!(failed.content.is_some(), "the error's own text below");
  assert!(error.to_string().contains("could not be opened"), "{error}");
  drop(tree);

  let (mut tree, doc) = in_locale("ar");
  let file = doc.file();
  let written = std::time::SystemTime::now() - Duration::from_secs(150);
  file.set_question(Some(Question::Recover(vec![
    dovetail_documents::Recovered {
      file: PathBuf::from("lost.recover"),
      kind: "List".into(),
      original: Some(PathBuf::from("work.list")),
      written,
      bytes: Vec::new(),
    },
  ])));
  tree.update();
  let offered = dialog_in(&tree).expect("offered");
  assert_eq!(offered.title, "استرداد العمل غير المحفوظ");
  assert!(
    offered.message.contains("منذ دقيقتين"),
    "two minutes, in Arabic's dual: {}",
    offered.message
  );
}

/// M36: an edit made from a panel that then goes still gets its recovery
/// copy. The timer belongs to the component that made the document.
#[test]
fn a_recovery_copy_is_written_when_the_editing_panel_goes() {
  let dir = folder("panel-goes");
  let recovery = Recovery::new(dir.join("recovery"))
    .with_delays(Duration::from_millis(30), Duration::from_secs(5));
  let (_tree, doc) = {
    let recovery = recovery.clone();
    owned(move || {
      let doc = Document::new(kind());
      doc.file().keep_recovery(recovery);
      doc
    })
  };
  let (panel, panel_id) = owned(dovetail_core::owner);
  assert!(panel_id.is_some());
  // As the panel's click handler would, running as the panel.
  dovetail_core::with_owner(panel_id, || add(doc, "unsaved line"));
  // A docked panel that moves is removed and made again.
  drop(panel);
  wait_until("a snapshot", || doc.file().snapshot_file().is_some());
  let _ = std::fs::remove_dir_all(&dir);
}

/// A file dialog that answers through a task, as the Linux one does.
struct AnswerLater(PathBuf);

impl FileDialogs for AnswerLater {
  fn show(
    &self,
    _: FileDialog,
    done: Callback<Option<PathBuf>>,
  ) -> Result<(), NoDialog> {
    let path = self.0.clone();
    dovetail_core::spawn_task(
      move |_| Ok::<_, dovetail_core::Cancelled>(path),
      None,
      Callback::new(move |end| {
        if let dovetail_core::TaskEnd::Done(path) = end {
          done.call(Some(path));
        }
      }),
    );
    Ok(())
  }
}

/// M36: Save As from a question's button, which closes at once, still
/// saves. The file dialog belongs to the component that made the document.
#[test]
fn save_as_from_a_question_that_closes_still_saves() {
  let dir = folder("question-closes");
  let path = dir.join("saved.list");
  let (_tree, doc) = owned(|| Document::new(kind()));
  add(doc, "line");
  set_file_dialogs(Some(Rc::new(AnswerLater(path.clone()))));
  let (question, question_id) = owned(dovetail_core::owner);
  // As the question's Save button would, running as the question.
  dovetail_core::with_owner(question_id, || doc.file().save_as(None));
  drop(question);
  wait_until("the save", || path.exists());
  assert_eq!(std::fs::read_to_string(&path).unwrap(), "line");
  assert!(!doc.file().is_dirty());
  set_file_dialogs(None);
  let _ = std::fs::remove_dir_all(&dir);
}

/// A list that refuses to be saved while it holds an item starting with
/// `?`, though it can read one.
fn refusing_kind() -> DocumentKind<List> {
  DocumentKind::new(
    "List",
    &["list"],
    Vec::new,
    |l: &List| -> Result<Vec<u8>, String> {
      match l.iter().find(|i| i.starts_with('?')) {
        Some(item) => Err(format!("{item} is not decided")),
        None => Ok(l.join("\n").into_bytes()),
      }
    },
    |bytes| -> Result<List, String> {
      let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
      Ok(text.lines().map(str::to_owned).collect())
    },
  )
}

/// A refusing list that keeps its unsaved work in `recovery`.
fn refusing_with(recovery: &Recovery) -> (dovetail_core::Tree, Document<List>) {
  let recovery = recovery.clone();
  owned(move || {
    let doc = Document::new(refusing_kind());
    doc.file().keep_recovery(recovery);
    doc
  })
}

#[test]
fn a_refused_save_changes_nothing_and_says_why() {
  let dir = folder("refused");
  let path = dir.join("a.list");
  let (_tree, doc) = owned(|| Document::new(refusing_kind()));
  let file = doc.file();
  add(doc, "milk");
  file.save_to(&path).unwrap();
  add(doc, "?eggs");

  let e = file.save_to(&path).unwrap_err();
  assert!(matches!(
    e,
    dovetail_documents::DocumentError::Refused { .. }
  ));
  assert_eq!(e.path(), Some(path.as_path()));
  assert!(
    e.to_string()
      .ends_with("could not be saved: ?eggs is not decided"),
    "{e}"
  );
  assert_eq!(e, e.clone());
  assert_eq!(std::fs::read_to_string(&path).unwrap(), "milk");
  assert!(file.is_dirty());

  // Save As to a new file leaves no file, and keeps the old path.
  let other = dir.join("b.list");
  assert!(file.save_to(&other).is_err());
  assert!(!other.exists());
  assert_eq!(file.path().as_deref(), Some(path.as_path()));

  // Once the reason is gone, it saves.
  file.history().undo();
  add(doc, "eggs");
  file.save_to(&path).unwrap();
  assert_eq!(std::fs::read_to_string(&path).unwrap(), "milk\neggs");
  assert!(!file.is_dirty());
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_refused_save_does_not_close_the_window() {
  let dir = folder("refused-close");
  let (_tree, doc) = owned(|| Document::new(refusing_kind()));
  let file = doc.file();
  file.save_to(&dir.join("a.list")).unwrap();
  add(doc, "?eggs");
  take_close_requests();
  file.ask(After::Close);
  // As the question's Save button does.
  file.save(Some(After::Close));
  assert!(take_close_requests().is_empty(), "the window stays");
  assert!(
    matches!(
      file.question(),
      Some(Question::Failed(
        dovetail_documents::DocumentError::Refused { .. }
      ))
    ),
    "{:?}",
    file.question()
  );
  assert!(file.is_dirty());
  assert_eq!(doc.get(), ["?eggs"]);
  let _ = std::fs::remove_dir_all(&dir);
}

/// While the document refuses, its last good snapshot is kept, through a
/// refused save and a panic too.
#[test]
fn a_refusal_keeps_the_last_snapshot() {
  let dir = folder("refused-snapshot");
  let recovery = Recovery::new(dir.join("recovery"))
    .with_delays(Duration::from_secs(600), Duration::from_secs(600));
  let (tree, doc) = refusing_with(&recovery);
  let file = doc.file();
  add(doc, "milk");
  file.write_snapshot();
  assert!(file.snapshot_file().is_some());

  add(doc, "?eggs");
  file.write_snapshot();
  assert!(file.save_to(&dir.join("a.list")).is_err());
  assert_eq!(
    run_rescues(),
    ["a recovery copy of a List could not be written: ?eggs is not decided"]
  );
  drop(tree);
  let found = recovery.found();
  assert_eq!(found.len(), 1);
  assert_eq!(found[0].bytes, b"milk");
  let _ = std::fs::remove_dir_all(&dir);
}

/// Recovered work that cannot be kept again stays in the snapshot it came
/// from, so another crash does not lose it.
#[test]
fn recovered_work_that_is_refused_keeps_its_old_snapshot() {
  let dir = folder("refused-recover");
  let recovery = Recovery::new(dir.join("recovery"))
    .with_delays(Duration::from_secs(600), Duration::from_secs(600));
  // Written by a kind that allows it, such as an older version.
  let (tree, old) = {
    let recovery = recovery.clone();
    owned(move || {
      let doc = Document::new(kind());
      doc.file().keep_recovery(recovery);
      doc
    })
  };
  add(old, "?eggs");
  old.file().write_snapshot();
  drop(tree);

  let (_tree, doc) = refusing_with(&recovery);
  let Some(Question::Recover(offered)) = doc.file().question() else {
    panic!("recovery offered: {:?}", doc.file().question());
  };
  doc.file().recover(&offered).unwrap();
  assert_eq!(doc.get(), ["?eggs"]);
  assert_eq!(doc.file().question(), None);
  assert!(offered[0].file.exists(), "the only copy on disk is kept");
  let _ = std::fs::remove_dir_all(&dir);
}
