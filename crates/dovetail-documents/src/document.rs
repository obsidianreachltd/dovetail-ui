//! The document model: the data, its file, its undo history, whether it
//! has unsaved changes, and its snapshots for recovery.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use dovetail::{
  Callback, CloseGuard, ComponentId, FileDialog, FileFilter, Signal, Task,
  create_signal, show_file_dialog,
};
use dovetail_commands::{Commands, History};
use dovetail_locale::tr;

use crate::error::{DocumentError, FormatError};
use crate::recent::RecentFiles;
use crate::recovery::{Recovered, Recovery, Snapshots};
use crate::saving::{Saves, Then};

/// Turns a document into bytes, or says why it cannot be saved.
type ToBytes<T> = Rc<dyn Fn(&T) -> Result<Vec<u8>, FormatError>>;
/// Reads a document from bytes, or says what is wrong with them.
type FromBytes<T> = Rc<dyn Fn(&[u8]) -> Result<T, FormatError>>;
/// Makes a document's bytes on a task's thread, from a copy it holds.
pub(crate) type TaskBytes =
  Box<dyn FnOnce() -> Result<Vec<u8>, FormatError> + Send>;
/// Copies a document for a task's thread.
type ForTask<T> = Rc<dyn Fn(&T) -> TaskBytes>;

/// What a kind's `to_bytes` gives: the bytes to save, or a `Result` when
/// the document may have to refuse. Its error can be any error type, or a
/// `String` or `&str`. See [`DocumentKind::new`].
pub trait IntoSaved {
  /// The bytes, or why there are none.
  ///
  /// # Errors
  ///
  /// When the document cannot be saved as it is.
  fn into_saved(self) -> Result<Vec<u8>, FormatError>;
}

impl IntoSaved for Vec<u8> {
  fn into_saved(self) -> Result<Vec<u8>, FormatError> {
    Ok(self)
  }
}

impl<E: Into<FormatError>> IntoSaved for Result<Vec<u8>, E> {
  fn into_saved(self) -> Result<Vec<u8>, FormatError> {
    self.map_err(Into::into)
  }
}

/// A kind of document: its name, its file extensions, how to make an empty
/// one, and how to turn it into bytes and back. The format is the
/// application's own.
///
/// A kind for lists of lines, saved one to a line, that refuses a file
/// that is not text:
///
/// ```
/// use dovetail_documents::DocumentKind;
///
/// fn notes() -> DocumentKind<Vec<String>> {
///   DocumentKind::new(
///     "Notes",
///     &["notes", "txt"],
///     Vec::new,
///     |notes: &Vec<String>| notes.join("\n").into_bytes(),
///     |bytes| -> Result<Vec<String>, String> {
///       let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
///       Ok(text.lines().map(str::to_owned).collect())
///     },
///   )
/// }
/// # use dovetail_documents::Document;
/// # let (_tree, doc) = dovetail_documents::owned(|| Document::new(notes()));
/// # assert_eq!(doc.file().kind(), "Notes");
/// ```
pub struct DocumentKind<T> {
  name: String,
  extensions: Vec<String>,
  new: Rc<dyn Fn() -> T>,
  to_bytes: ToBytes<T>,
  from_bytes: FromBytes<T>,
  for_task: Option<ForTask<T>>,
}

impl<T> std::fmt::Debug for DocumentKind<T> {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("DocumentKind")
      .field("name", &self.name)
      .field("extensions", &self.extensions)
      .finish_non_exhaustive()
  }
}

impl<T> DocumentKind<T> {
  /// A kind called `name`, such as "Board", saved in files with these
  /// extensions (the first is the one new files get). `new` makes an empty
  /// document; `to_bytes` and `from_bytes` write and read the format, and
  /// `from_bytes` says what is wrong with a file it cannot read. Its error
  /// can be any error type, or a `String` or `&str`.
  ///
  /// `to_bytes` gives the bytes, or a `Result` when the document may hold
  /// something the format cannot write. When it gives an error, nothing is
  /// saved: the file on disk stays as it was, the document keeps its
  /// unsaved changes, and the user is told why.
  ///
  /// Recovery snapshots are written with `to_bytes` too. While it refuses,
  /// the last snapshot is kept, but newer changes are not in it. So refuse
  /// only what cannot be written, not work that is merely unfinished.
  ///
  /// Notes are saved one to a line, so a note of two lines is refused:
  ///
  /// ```
  /// use dovetail_documents::{Document, DocumentError, DocumentKind};
  ///
  /// fn notes() -> DocumentKind<Vec<String>> {
  ///   DocumentKind::new(
  ///     "Notes",
  ///     &["notes"],
  ///     Vec::new,
  ///     |notes: &Vec<String>| -> Result<Vec<u8>, String> {
  ///       match notes.iter().find(|n| n.contains('\n')) {
  ///         Some(note) => Err(format!("{note:?} has more than one line")),
  ///         None => Ok(notes.join("\n").into_bytes()),
  ///       }
  ///     },
  ///     |bytes| -> Result<Vec<String>, String> {
  ///       let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
  ///       Ok(text.lines().map(str::to_owned).collect())
  ///     },
  ///   )
  /// }
  ///
  /// # let (_tree, doc) = dovetail_documents::owned(|| Document::new(notes()));
  /// doc.edit("Add note", |n| n.push("Buy milk\nand eggs".into()));
  /// let path = std::env::temp_dir().join("refused.notes");
  /// let error = doc.file().save_to(&path).unwrap_err();
  /// assert!(matches!(error, DocumentError::Refused { .. }));
  /// assert!(doc.file().is_dirty());
  /// ```
  pub fn new<B, E>(
    name: impl Into<String>,
    extensions: &[&str],
    new: impl Fn() -> T + 'static,
    to_bytes: impl Fn(&T) -> B + 'static,
    from_bytes: impl Fn(&[u8]) -> Result<T, E> + 'static,
  ) -> DocumentKind<T>
  where
    B: IntoSaved,
    E: Into<FormatError>,
  {
    DocumentKind {
      name: name.into(),
      extensions: extensions
        .iter()
        .map(|e| e.trim_start_matches('.').to_owned())
        .collect(),
      new: Rc::new(new),
      to_bytes: Rc::new(move |data| to_bytes(data).into_saved()),
      from_bytes: Rc::new(move |bytes| from_bytes(bytes).map_err(Into::into)),
      for_task: None,
    }
  }

  /// Saves on a task's thread, so that a large document does not stop the
  /// window (D0066). Without it, Save makes the bytes and writes the file
  /// on the UI thread.
  ///
  /// `copy` runs on the UI thread. It takes what is to be saved from the
  /// document, and gives a closure that makes the bytes on the task's
  /// thread. That closure must give what `to_bytes` gives, or refuse as it
  /// does. The copy should be cheap: keep large parts that seldom change in
  /// an [`Arc`], which every copy of the document then shares.
  ///
  /// [`DocumentFile::save`], [`DocumentFile::save_as`], the commands and the
  /// recovery copies written once edits stop then use a task. They return
  /// before the file is written:
  ///
  /// - the document has unsaved changes until the save ends, and
  ///   [`DocumentFile::is_saving`] says that one is running;
  /// - the user can go on editing, and edits made meanwhile stay unsaved;
  /// - closing, New and Open, when asked for through the document, wait for
  ///   the save, and do not happen if it fails.
  ///
  /// [`DocumentFile::save_to`], [`DocumentFile::write_snapshot`] and the
  /// copy written after a panic still use `to_bytes` where they are called.
  ///
  /// ```
  /// use std::sync::Arc;
  /// use dovetail_documents::DocumentKind;
  ///
  /// /// A picture. Copies share its pixels.
  /// #[derive(Clone, Default)]
  /// struct Picture {
  ///   pixels: Arc<Vec<u8>>,
  /// }
  ///
  /// fn pictures() -> DocumentKind<Picture> {
  ///   DocumentKind::new(
  ///     "Picture",
  ///     &["pixels"],
  ///     Picture::default,
  ///     |picture: &Picture| picture.pixels.to_vec(),
  ///     |bytes| -> Result<Picture, String> {
  ///       Ok(Picture { pixels: Arc::new(bytes.to_vec()) })
  ///     },
  ///   )
  ///   .for_task(|picture| {
  ///     let picture = picture.clone();
  ///     move || picture.pixels.to_vec()
  ///   })
  /// }
  /// # use dovetail_documents::Document;
  /// # let (_tree, doc) = dovetail_documents::owned(|| Document::new(pictures()));
  /// # assert!(!doc.file().is_saving());
  /// ```
  #[must_use]
  pub fn for_task<W, B>(
    mut self,
    copy: impl Fn(&T) -> W + 'static,
  ) -> DocumentKind<T>
  where
    W: FnOnce() -> B + Send + 'static,
    B: IntoSaved,
  {
    self.for_task = Some(Rc::new(move |data| {
      let to_bytes = copy(data);
      Box::new(move || to_bytes().into_saved())
    }));
    self
  }
}

/// What to do once a question about unsaved changes is answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum After {
  /// Start a new, empty document.
  New,
  /// Choose a file and open it.
  Open,
  /// Open this file, such as a recent one or one the system sent (M21).
  OpenFile(PathBuf),
  /// Close the window.
  Close,
}

/// A question the document's frame shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Question {
  /// There are unsaved changes: save them first, throw them away, or
  /// cancel what was asked.
  Unsaved(After),
  /// Saving, opening or recovering failed, for this reason.
  Failed(DocumentError),
  /// Work left by a program that stopped can be recovered.
  Recover(Vec<Recovered>),
  /// No system file dialog is available here, so the frame shows its own.
  ChooseFile(FileDialog, Callback<Option<PathBuf>>),
}

/// The type-free parts of a document, which views and commands work with.
pub(crate) struct Ops {
  bytes: Rc<dyn Fn() -> Result<Vec<u8>, FormatError>>,
  /// Copies the data for a task to save, when the kind can (D0066).
  pub(crate) for_task: Option<Rc<dyn Fn() -> TaskBytes>>,
  load: FromBytes<()>,
  reset: Rc<dyn Fn()>,
}

/// The file side of a document, without its data's type.
pub struct FileState {
  pub(crate) kind: String,
  extensions: Vec<String>,
  pub(crate) path: Option<PathBuf>,
  /// Names the document's state now: each edit gives a new one, and undo
  /// gives back the one before.
  pub(crate) version: u64,
  /// The version last saved or opened.
  pub(crate) saved: u64,
  next: u64,
  pub(crate) ops: Ops,
  /// The saves on tasks (D0066).
  pub(crate) saves: Saves,
  history: History,
  guard: CloseGuard,
  question: Option<Question>,
  recovery: Option<Recovery>,
  pub(crate) snapshots: Option<Snapshots>,
  /// Writes a snapshot if the program panics, while there is recovery
  /// (M29).
  rescue: Option<dovetail::Rescue>,
  /// Where files opened and saved are listed (M21).
  recent: Option<RecentFiles>,
  /// The component that made the document. Its timers belong to it, not
  /// to whichever component's handler edited it (M36, D0046).
  pub(crate) owner: Option<ComponentId>,
}

impl std::fmt::Debug for FileState {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    write!(
      f,
      "FileState({:?}, {} / {})",
      self.path, self.version, self.saved
    )
  }
}

/// The file side of a [`Document`]: where it is saved, whether it has
/// unsaved changes, its undo history, and the questions its
/// [`DocumentFrame`](crate::DocumentFrame) asks. It is a small handle
/// that can be copied into closures, and does not depend on the data's
/// type.
///
/// Saving gives the document its file and leaves nothing unsaved:
///
/// ```
/// use dovetail_documents::Document;
/// # use dovetail_documents::DocumentKind;
/// # fn notes() -> DocumentKind<Vec<String>> {
/// #   DocumentKind::new("Notes", &["notes"], Vec::new, |n: &Vec<String>| {
/// #     n.join("\n").into_bytes()
/// #   }, |bytes| -> Result<Vec<String>, String> {
/// #     let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
/// #     Ok(text.lines().map(str::to_owned).collect())
/// #   })
/// # }
/// # let (_tree, doc) = dovetail_documents::owned(|| Document::new(notes()));
/// let file = doc.file();
/// doc.edit("Add note", |n| n.push("Buy milk".into()));
/// assert_eq!(file.path(), None);
///
/// let name = format!("shop-{}.notes", std::process::id());
/// let path = std::env::temp_dir().join(name);
/// file.save_to(&path).unwrap();
/// assert_eq!(file.name(), path.file_name().unwrap().to_string_lossy());
/// assert!(!file.is_dirty());
/// # std::fs::remove_file(&path).unwrap();
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentFile(pub(crate) Signal<FileState>);

/// A document: data of type `T`, kept outside every widget, and changed
/// only with [`Document::edit`], which makes an undoable step. It is a
/// small handle that can be copied into closures.
///
/// Make it while a component builds: `use_state(|| Document::new(kind)).get()`.
///
/// Each edit is a step that Undo takes back, and undoing back to what was
/// saved leaves no unsaved changes:
///
/// ```
/// use dovetail_documents::Document;
/// # use dovetail_documents::DocumentKind;
/// # fn notes() -> DocumentKind<Vec<String>> {
/// #   DocumentKind::new("Notes", &["notes"], Vec::new, |n: &Vec<String>| {
/// #     n.join("\n").into_bytes()
/// #   }, |bytes| -> Result<Vec<String>, String> {
/// #     let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
/// #     Ok(text.lines().map(str::to_owned).collect())
/// #   })
/// # }
/// # let (_tree, doc) = dovetail_documents::owned(|| Document::new(notes()));
/// let file = doc.file();
/// doc.edit("Add note", |n| n.push("Buy milk".into()));
/// assert!(file.is_dirty());
/// assert_eq!(file.history().undo_name().as_deref(), Some("Add note"));
///
/// file.history().undo();
/// assert!(doc.read(Vec::is_empty));
/// assert!(!file.is_dirty(), "back to the start");
/// ```
pub struct Document<T: 'static> {
  data: Signal<T>,
  file: DocumentFile,
}

impl<T> Clone for Document<T> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<T> Copy for Document<T> {}

impl<T> PartialEq for Document<T> {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    self.data == other.data && self.file == other.file
  }
}

impl<T> std::fmt::Debug for Document<T> {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    write!(f, "Document({:?})", self.file)
  }
}

impl<T: Clone + 'static> Document<T> {
  /// A new, empty, unsaved document of this kind.
  ///
  /// # Panics
  ///
  /// If no component is building, as for all state.
  pub fn new(kind: DocumentKind<T>) -> Document<T> {
    let data = create_signal((kind.new)());
    let ops = {
      let (to_bytes, from_bytes, new) =
        (kind.to_bytes, kind.from_bytes, kind.new);
      let for_task = kind.for_task.map(|copy| {
        Rc::new(move || data.map(|d| copy(d))) as Rc<dyn Fn() -> TaskBytes>
      });
      Ops {
        bytes: Rc::new(move || data.map(|d| to_bytes(d))),
        for_task,
        load: Rc::new(move |bytes| {
          let value = from_bytes(bytes)?;
          data.set(value);
          Ok(())
        }),
        reset: Rc::new(move || data.set(new())),
      }
    };
    let file = DocumentFile(create_signal(FileState {
      kind: kind.name,
      extensions: kind.extensions,
      path: None,
      version: 0,
      saved: 0,
      next: 1,
      ops,
      saves: Saves::default(),
      history: History::new(),
      guard: CloseGuard::new(),
      question: None,
      recovery: None,
      snapshots: None,
      rescue: None,
      recent: None,
      owner: dovetail::owner(),
    }));
    Document { data, file }
  }

  /// A copy of the data. While a component builds, it is built again when
  /// the data changes.
  pub fn get(self) -> T {
    self.data.get()
  }

  /// Reads the data without copying it.
  pub fn read<R>(
    self,
    read: impl FnOnce(&T) -> R,
  ) -> R {
    self.data.map(read)
  }

  /// Changes the data with `change`, as one step that Undo takes back.
  /// `name` says what it was, as in "Undo Add part".
  pub fn edit(
    self,
    name: impl Into<String>,
    change: impl FnOnce(&mut T),
  ) {
    let before = self.data.get();
    let mut after = before.clone();
    change(&mut after);
    let file = self.file;
    let (was, now) = file.0.map(|s| (s.version, s.next));
    file.0.update(|s| s.next += 1);
    let data = self.data;
    let history = file.history();
    history.apply(
      name,
      move || {
        data.set(after.clone());
        file.set_version(now);
      },
      move || {
        data.set(before.clone());
        file.set_version(was);
      },
    );
  }

  /// Changes the data as [`Document::edit`] does, but joins the change to
  /// the last step when that was made with the same `key` and nothing was
  /// undone, redone or sealed since (M28), as
  /// [`History::apply_joined`] does. A run of typing in one field then
  /// undoes as one step. Use a key for each field, such as `name 7`.
  pub fn edit_joined(
    self,
    name: impl Into<String>,
    key: &str,
    change: impl FnOnce(&mut T),
  ) {
    let before = self.data.get();
    let mut after = before.clone();
    change(&mut after);
    let file = self.file;
    let (was, now) = file.0.map(|s| (s.version, s.next));
    file.0.update(|s| s.next += 1);
    let data = self.data;
    // A joined step keeps the first change's undo and this one's redo,
    // so each sets the whole data and its version.
    file.history().apply_joined(
      name,
      key,
      move || {
        data.set(after.clone());
        file.set_version(now);
      },
      move || {
        data.set(before.clone());
        file.set_version(was);
      },
    );
  }

  /// The file side: saving, opening, unsaved changes and recovery.
  pub fn file(self) -> DocumentFile {
    self.file
  }
}

impl DocumentFile {
  /// True when there are changes that are not saved. Undoing back to what
  /// was saved counts as saved.
  pub fn is_dirty(self) -> bool {
    self.0.map(|s| s.version != s.saved)
  }

  /// The file it was last saved as or opened from.
  pub fn path(self) -> Option<PathBuf> {
    self.0.map(|s| s.path.clone())
  }

  /// The file's name, or "Untitled" in the user's language.
  pub fn name(self) -> String {
    let path = self.path();
    path
      .as_ref()
      .and_then(|p| p.file_name())
      .map_or_else(|| tr!("untitled"), |n| n.to_string_lossy().into_owned())
  }

  /// The window title: the file's name, with `*` while there are unsaved
  /// changes, and the application's name.
  pub fn title(
    self,
    app: &str,
  ) -> String {
    let name = self.name();
    if self.is_dirty() {
      tr!("window-title-unsaved", name = name, app = app)
    } else {
      tr!("window-title", name = name, app = app)
    }
  }

  /// The undo history.
  pub fn history(self) -> History {
    self.0.map(|s| s.history)
  }

  /// The guard that asks before the document's window closes.
  pub fn close_guard(self) -> CloseGuard {
    self.0.map(|s| s.guard)
  }

  /// The question the frame shows now.
  pub fn question(self) -> Option<Question> {
    self.0.map(|s| s.question.clone())
  }

  /// Shows a question, or none.
  pub fn set_question(
    self,
    question: Option<Question>,
  ) {
    self.0.update(|s| s.question = question);
  }

  /// The kind of document, as in "Board".
  pub fn kind(self) -> String {
    self.0.map(|s| s.kind.clone())
  }

  /// The file filters for dialogs: this kind's files, then any file.
  pub fn filters(self) -> Vec<FileFilter> {
    self.0.map(|s| {
      let ext: Vec<&str> = s.extensions.iter().map(String::as_str).collect();
      vec![
        FileFilter::new(tr!("filter-kind", kind = &s.kind), &ext),
        FileFilter::new(tr!("filter-all"), &[]),
      ]
    })
  }

  fn new_version(self) -> u64 {
    let mut id = 0;
    self.0.update(|s| {
      id = s.next;
      s.next += 1;
    });
    id
  }

  fn set_version(
    self,
    version: u64,
  ) {
    self.0.update(|s| s.version = version);
    self.changed();
  }

  /// Saves to `path` before it returns, whatever the kind's
  /// [`for_task`](DocumentKind::for_task). The file then becomes the
  /// document's. Nothing changes when it fails.
  ///
  /// # Errors
  ///
  /// [`DocumentError::Refused`] when the document's kind says it cannot be
  /// saved, and [`DocumentError::Save`] when the file cannot be written.
  pub fn save_to(
    self,
    path: &Path,
  ) -> Result<(), DocumentError> {
    let bytes = self.0.map(|s| Rc::clone(&s.ops.bytes));
    let bytes = bytes().map_err(|e| DocumentError::Refused {
      path: path.to_owned(),
      source: Arc::from(e),
    })?;
    let (number, order) = self.new_save();
    order
      .write(path, number, &bytes)
      .map_err(|e| DocumentError::Save {
        path: path.to_owned(),
        source: Arc::new(e),
      })?;
    self.0.update(|s| {
      s.path = Some(path.to_owned());
      s.saved = s.version;
      s.saves.settle();
    });
    self.clear_snapshot();
    self.note_recent(path);
    Ok(())
  }

  /// Lists the files this document opens and saves in `recent` (M21).
  pub fn use_recent(
    self,
    recent: RecentFiles,
  ) {
    self.0.update(|s| s.recent = Some(recent));
  }

  pub(crate) fn note_recent(
    self,
    path: &Path,
  ) {
    if let Some(recent) = self.0.map(|s| s.recent) {
      recent.add(path);
    }
  }

  /// Opens `path` in place of the document, asking first when there are
  /// unsaved changes, as for a recent file or one the system sent (M21).
  /// A failure is shown as a question.
  pub fn open_file(
    self,
    path: PathBuf,
  ) {
    self.ask(After::OpenFile(path));
  }

  /// Opens `path` in place of the document, forgetting its undo history.
  /// Nothing changes when it fails.
  ///
  /// # Errors
  ///
  /// [`DocumentError::Open`] when the file cannot be read, and
  /// [`DocumentError::Format`] when the document's kind cannot make a
  /// document from its bytes.
  pub fn open_from(
    self,
    path: &Path,
  ) -> Result<(), DocumentError> {
    let bytes = std::fs::read(path).map_err(|e| DocumentError::Open {
      path: path.to_owned(),
      source: Arc::new(e),
    })?;
    let load = self.0.map(|s| Rc::clone(&s.ops.load));
    load(&bytes).map_err(|e| DocumentError::format(Some(path), e))?;
    self.became(Some(path.to_owned()));
    self.note_recent(path);
    Ok(())
  }

  /// Starts a new, empty document in place of this one, without asking.
  pub fn new_document(self) {
    let reset = self.0.map(|s| Rc::clone(&s.ops.reset));
    reset();
    self.became(None);
  }

  /// After the data was replaced: the new file, a clean state and no
  /// history.
  fn became(
    self,
    path: Option<PathBuf>,
  ) {
    let version = self.new_version();
    self.0.update(|s| {
      s.path = path;
      s.version = version;
      s.saved = version;
      // Saves still running are of the document that was here before.
      s.saves.settle();
    });
    self.history().clear();
    self.clear_snapshot();
  }

  /// Defines the file commands: New (`file.new`, Mod+N), Open
  /// (`file.open`, Mod+O), Save (`file.save`, Mod+S) and Save As
  /// (`file.save_as`, Mod+Shift+S), and Undo and Redo for the history.
  /// New and Open ask first when there are unsaved changes.
  pub fn add_commands(
    self,
    commands: Commands,
  ) -> Commands {
    let commands = commands
      .define("file.new", tr!("command-new"), Some("Mod+N"), move || {
        self.ask(After::New)
      })
      .define("file.open", tr!("command-open"), Some("Mod+O"), move || {
        self.ask(After::Open)
      })
      .define("file.save", tr!("command-save"), Some("Mod+S"), move || {
        self.save(None)
      })
      .define(
        "file.save_as",
        tr!("command-save-as"),
        Some("Mod+Shift+S"),
        move || self.save_as(None),
      );
    self.history().add_commands(commands)
  }

  /// Does `after` now, or asks first when there are unsaved changes. While
  /// those changes are being saved, it waits for the save instead.
  pub fn ask(
    self,
    after: After,
  ) {
    if self.is_saving() && (!self.is_dirty() || self.is_saving_this()) {
      self.after_saves(Then::Ask(after));
    } else if self.is_dirty() {
      self.set_question(Some(Question::Unsaved(after)));
    } else {
      self.carry_out(after);
    }
  }

  /// Takes the question away because the user chose to stay: the window
  /// does not close, and the application does not quit.
  pub(crate) fn keep_open(self) {
    self.0.update(|s| s.saves.then = None);
    self.set_question(None);
    self.close_guard().keep_open();
  }

  /// Does `after`, without asking, once any save that is running ends.
  pub fn carry_out(
    self,
    after: After,
  ) {
    self.set_question(None);
    if self.is_saving() {
      // The user asked for that save, so it must not be cut short by the
      // program ending, nor its failure go unseen.
      self.after_saves(Then::CarryOut(after));
      return;
    }
    match after {
      After::New => self.new_document(),
      After::Open => {
        let dialog = FileDialog::open(tr!("open-title", kind = self.kind()));
        let dialog = self.with_filters(self.near_file(dialog));
        self.choose(dialog, move |path| {
          if let Err(e) = self.open_from(&path) {
            self.set_question(Some(Question::Failed(e)));
          }
        });
      },
      After::OpenFile(path) => {
        if let Err(e) = self.open_from(&path) {
          self.set_question(Some(Question::Failed(e)));
        }
      },
      After::Close => {
        // Closed on purpose: the unsaved work is not kept for recovery.
        self.clear_snapshot();
        self.close_guard().close_now();
      },
    }
  }

  /// Saves to the document's file, or asks for one when it has none, and
  /// then does `after`. A failure is shown as a question. When the kind can
  /// save on a task ([`DocumentKind::for_task`]), this returns before the
  /// file is written.
  pub fn save(
    self,
    after: Option<After>,
  ) {
    match self.saving_path().or_else(|| self.path()) {
      Some(path) => self.save_and(&path, after),
      None => self.save_as(after),
    }
  }

  /// Asks for a file to save as, saves, and then does `after`.
  pub fn save_as(
    self,
    after: Option<After>,
  ) {
    let dialog = FileDialog::save(tr!("save-title", kind = self.kind()));
    let mut dialog = self.with_filters(self.near_file(dialog));
    if dialog.name.is_none() {
      let ext = self.0.map(|s| s.extensions.first().cloned());
      let untitled = tr!("untitled");
      dialog.name = Some(
        ext.map_or_else(|| untitled.clone(), |e| format!("{untitled}.{e}")),
      );
    }
    self.choose(dialog, move |path| self.save_and(&path, after.clone()));
  }

  fn save_and(
    self,
    path: &Path,
    after: Option<After>,
  ) {
    if let Some(copy) = self.0.map(|s| s.ops.for_task.clone()) {
      self.save_on_task(path, copy(), after);
      return;
    }
    match self.save_to(path) {
      Ok(()) => match after {
        Some(after) => self.carry_out(after),
        None => self.set_question(None),
      },
      Err(e) => self.set_question(Some(Question::Failed(e))),
    }
  }

  fn with_filters(
    self,
    mut dialog: FileDialog,
  ) -> FileDialog {
    dialog.filters = self.filters();
    dialog
  }

  /// Starts the dialog in the document's folder, with its name.
  fn near_file(
    self,
    mut dialog: FileDialog,
  ) -> FileDialog {
    if let Some(path) = self.path() {
      dialog.folder = path.parent().map(Path::to_owned);
      if dialog.kind == dovetail::FileDialogKind::Save {
        dialog.name = path
          .file_name()
          .map(|n| n.to_string_lossy().into_owned());
      }
    }
    dialog
  }

  /// Shows a file dialog, the system's or the frame's own, and gives
  /// `chosen` the path unless the user cancels.
  fn choose(
    self,
    dialog: FileDialog,
    chosen: impl Fn(PathBuf) + 'static,
  ) {
    // As the component that made the document (M36, D0046): the question
    // whose button got here closes now, and the dialog, which on Linux
    // answers through a task, must not end with it.
    let owner = self.0.map(|s| s.owner);
    dovetail::with_owner(owner, || {
      let done = Callback::new(move |path: Option<PathBuf>| match path {
        Some(path) => chosen(path),
        None => self.close_guard().keep_open(),
      });
      self.set_question(None);
      if show_file_dialog(dialog.clone(), done.clone()).is_err() {
        self.set_question(Some(Question::ChooseFile(dialog, done)));
      }
    });
  }

  /// Keeps unsaved work in `recovery` from now on, and offers back what a
  /// program that stopped left there for this kind of document.
  pub fn keep_recovery(
    self,
    recovery: Recovery,
  ) {
    let kind = self.kind();
    let found: Vec<Recovered> = recovery
      .found()
      .into_iter()
      .filter(|r| r.kind == kind)
      .collect();
    let rescue = dovetail::on_panic(move || self.rescue());
    self.0.update(|s| {
      s.recovery = Some(recovery);
      s.rescue = Some(rescue);
      if !found.is_empty() {
        s.question = Some(Question::Recover(found));
      }
    });
  }

  /// Takes back the newest recovered work: the document then holds it,
  /// with unsaved changes, and the snapshots it came from are removed.
  /// They are kept if a new snapshot of it could not be written.
  ///
  /// # Errors
  ///
  /// [`DocumentError::Format`] when the document's kind cannot make a
  /// document from the recovered bytes. Nothing changes then.
  pub fn recover(
    self,
    found: &[Recovered],
  ) -> Result<(), DocumentError> {
    let Some(newest) = found.first() else {
      return Ok(());
    };
    let load = self.0.map(|s| Rc::clone(&s.ops.load));
    load(&newest.bytes).map_err(|e| DocumentError::format(None, e))?;
    self.became(newest.original.clone());
    // Unsaved: the work is newer than the file, if there is one.
    let version = self.new_version();
    self.set_version(version);
    if self.try_snapshot() {
      for r in found {
        r.discard();
      }
    }
    self.set_question(None);
    Ok(())
  }

  /// Something changed: snapshots follow. A document without unsaved
  /// changes has none.
  pub(crate) fn changed(self) {
    if self.0.map(|s| s.recovery.is_none()) {
      return;
    }
    if !self.is_dirty() {
      self.clear_snapshot();
      return;
    }
    // The UI thread's clock, which tests can move (D0027).
    let now = dovetail_core::now();
    let mut write_now = false;
    let mut idle = None;
    let mut old_timer = None;
    self.0.update(|s| {
      let Some(recovery) = s.recovery.clone() else {
        return;
      };
      if s.snapshots.is_none() {
        match Snapshots::start(&recovery) {
          Ok(snapshots) => s.snapshots = Some(snapshots),
          Err(e) => {
            dovetail::warning!("documents", "unsaved work cannot be kept: {e}");
            return;
          },
        }
      }
      let snaps = s.snapshots.as_mut().expect("just made");
      let since = *snaps.pending_since.get_or_insert(now);
      old_timer = snaps.timer.take();
      if now.duration_since(since) >= recovery.longest() {
        write_now = true;
      } else {
        idle = Some(recovery.idle());
      }
    });
    if let Some(t) = old_timer {
      t.cancel();
    }
    if write_now {
      self.write_snapshot_soon();
    } else if let Some(idle) = idle {
      // Owned by the component that made the document, so the snapshot
      // is still written when the panel that edited it goes, as a docked
      // panel does when it moves.
      let owner = self.0.map(|s| s.owner);
      let timer = dovetail::with_owner(owner, || {
        Task::after(idle, Callback::new(move |()| self.write_snapshot_soon()))
      });
      self.0.update(|s| {
        if let Some(snaps) = s.snapshots.as_mut() {
          snaps.timer = Some(timer);
        }
      });
    }
  }

  /// Writes a snapshot now, if there are unsaved changes. When it cannot
  /// be written, or the document's kind refuses, the last one is kept and
  /// the reason is logged.
  pub fn write_snapshot(self) {
    self.try_snapshot();
  }

  /// Writes a snapshot as [`DocumentFile::write_snapshot`] does. False when
  /// one was needed and could not be written.
  fn try_snapshot(self) -> bool {
    if !self.is_dirty() {
      return true;
    }
    let (bytes, kind, path) = self
      .0
      .map(|s| (Rc::clone(&s.ops.bytes), s.kind.clone(), s.path.clone()));
    let bytes = bytes();
    let mut kept = true;
    self.0.update(|s| {
      let Some(snaps) = s.snapshots.as_mut() else {
        return;
      };
      let written = bytes
        .map_err(|e| e.to_string())
        .and_then(|bytes| {
          snaps
            .write(&kind, path.as_deref(), &bytes)
            .map_err(|e| e.to_string())
        });
      if let Err(why) = written {
        // Tried again once edits stop, not at every edit from now on.
        snaps.pending_since = None;
        kept = false;
        dovetail::warning!(
          "documents",
          "unsaved work could not be kept: {why}"
        );
      }
    });
    kept
  }

  /// Writes a snapshot after a panic, if there are unsaved changes, and
  /// says so for the panic's report (M29). The document's state may have
  /// been in the middle of a change, so it gives up if the state is in use
  /// or gone.
  fn rescue(self) -> Option<String> {
    let (dirty, bytes, kind, path) = self
      .0
      .try_map(|s| {
        (
          s.version != s.saved && s.recovery.is_some(),
          Rc::clone(&s.ops.bytes),
          s.kind.clone(),
          s.path.clone(),
        )
      })
      .ok()?;
    if !dirty {
      return None;
    }
    let bytes = match bytes() {
      Ok(bytes) => bytes,
      Err(why) => {
        return Some(format!(
          "a recovery copy of a {kind} could not be written: {why}"
        ));
      },
    };
    let mut written = Err("the document was in use".to_owned());
    let _ = self.0.try_update(|s| {
      let Some(recovery) = &s.recovery else {
        return;
      };
      if s.snapshots.is_none() {
        s.snapshots = Snapshots::start(recovery).ok();
      }
      written = match s.snapshots.as_mut() {
        Some(snaps) => snaps
          .write(&kind, path.as_deref(), &bytes)
          .map_err(|e| e.to_string()),
        None => Err("the recovery folder could not be made".to_owned()),
      };
    });
    Some(match written {
      Ok(()) => format!("a recovery copy of a {kind} was written"),
      Err(why) => {
        format!("a recovery copy of a {kind} could not be written: {why}")
      },
    })
  }

  /// The snapshot file, while there is one.
  pub fn snapshot_file(self) -> Option<PathBuf> {
    self.0.map(|s| {
      s.snapshots
        .as_ref()
        .map(Snapshots::file)
        .filter(|f| f.exists())
    })
  }

  fn clear_snapshot(self) {
    self.0.update(|s| {
      if let Some(snaps) = s.snapshots.as_mut() {
        snaps.clear();
      }
    });
  }
}
