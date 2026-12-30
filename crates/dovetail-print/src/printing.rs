//! [`Printing`]: an application's pages, its page setup, and the commands
//! Print, Page Setup and Save as PDF.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use dovetail_commands::Commands;
use dovetail_core::{
  Callback, FileDialog, FileFilter, Progress, Signal, Size, Task, TaskContext,
  TaskEnd, create_signal, show_file_dialog, spawn_task, write_whole,
};

use dovetail_locale::tr;
use dovetail_text::{Fonts, Language};

use crate::error::{PdfError, PrintError};
use crate::host::{PrintJob, PrintOutcome, printer};
use crate::page::PrintDocument;
use crate::pages::{Pages, draw_pages};
use crate::pdf::{PdfOptions, write_pdf_with};
use crate::setup::PageSetup;

/// A question or dialog that printing shows in the window, through
/// [`PrintDialogs`](crate::PrintDialogs).
#[derive(Clone, Debug, PartialEq)]
pub enum PrintQuestion {
  /// Something failed. The error's text is for the user.
  Failed(PrintError),
  /// Dovetail's own print dialog, where the system has none: the printers
  /// `lpstat` lists, the one chosen, how many copies, and the setup.
  Print {
    /// The printers.
    printers: Vec<String>,
    /// The one chosen.
    chosen: usize,
    /// How many copies.
    copies: u32,
    /// The paper and its orientation.
    setup: PageSetup,
  },
  /// Dovetail's own page setup, where the system has none.
  PageSetup(PageSetup),
}

/// What a task of printing's does.
#[derive(Clone, Copy, Debug)]
enum Busy {
  Saving,
  Printing,
}

/// A document for a task to write: its pages drawn already, or to be drawn
/// on the task's thread.
enum Source {
  Drawn(PrintDocument),
  ToDraw {
    pages: Box<dyn Pages + Send>,
    setup: PageSetup,
    title: String,
    author: Option<String>,
    /// The language the UI thread's fonts are chosen for. Each thread has
    /// fonts of its own.
    language: Language,
  },
}

impl Source {
  /// The document, drawn now if it is not yet. `progress` is told as
  /// [`draw_pages`] tells it, and gives `None` when it stops the drawing.
  fn document(
    self,
    progress: &mut dyn FnMut(usize, usize) -> bool,
  ) -> Option<PrintDocument> {
    match self {
      Source::Drawn(doc) => Some(doc),
      Source::ToDraw { pages, setup, title, author, language } => {
        Fonts::system().set_language(language);
        let pages = draw_pages(&*pages, &setup, progress)?;
        Some(PrintDocument { title, author, pages })
      },
    }
  }
}

/// How much of a task's progress is drawing and writing the pages. The rest
/// is saving the file, or giving it to the printer.
const PAGES_SHARE: f32 = 0.9;

/// Reports that `share` of the work on the pages is done, and gives whether
/// to go on. [`Printing::busy`] writes the message, in the locale.
fn report(
  cx: &TaskContext,
  share: f32,
) -> bool {
  cx.progress(share * PAGES_SHARE, String::new());
  !cx.is_cancelled()
}

/// What printing keeps.
struct PrintState {
  title: String,
  author: Option<String>,
  setup: PageSetup,
  pages: Rc<dyn Pages>,
  question: Option<PrintQuestion>,
  /// A task saving or printing, with what it does and how many pages it
  /// writes: 0 until they are counted, on its thread.
  task: Option<(Task, Busy, Arc<AtomicUsize>)>,
  progress: Option<Progress>,
  outcome: Option<PrintOutcome>,
  /// Counts changes to the pages, so the preview draws them again.
  version: u64,
  /// The component that made the printing. Its tasks belong to it, not to
  /// the dialog whose button started them, which closes at once (M36,
  /// D0046).
  owner: Option<dovetail::ComponentId>,
}

/// An application's pages and how they are printed: a small handle that
/// can be copied into closures.
///
/// Make it while a component builds:
/// `use_state(|| Printing::new("Report", pages)).get()`. Add its commands
/// with [`Printing::add_commands`], show [`PrintDialogs`](crate::PrintDialogs)
/// in the window for its questions, and [`PrintPreview`](crate::PrintPreview)
/// to show the pages.
///
/// A window with a preview of two pages, printed with the Print command.
/// The test printer stands in for the system's print dialog:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Element, ElementKind, View, use_state};
/// use dovetail_commands::Commands;
/// use dovetail_macros::{component, ui};
/// use dovetail_print::testing::TestPrinter;
/// use dovetail_print::{
///   DrawnPages, PageCanvas, PageSetup, PrintDialogs, PrintPreview, Printing,
/// };
/// use dovetail_testing::TestUi;
///
/// # thread_local! {
/// #   static MADE: std::cell::Cell<Option<Commands>> = const { std::cell::Cell::new(None) };
/// # }
/// #[component]
/// fn App() -> View {
///   let pages = DrawnPages::new(
///     |_: &PageSetup| 2,
///     |_: usize, _: &PageSetup, _: &mut PageCanvas| {},
///   );
///   let printing = use_state(|| Printing::new("Report", pages)).get();
///   let commands = use_state(|| printing.add_commands(Commands::new())).get();
/// #   MADE.set(Some(commands));
///   Element::new(ElementKind::Column)
///     .children([
///       ui! { PrintPreview { printing: printing } },
///       ui! { PrintDialogs { printing: printing } },
///     ])
///     .into()
/// }
///
/// let printer = TestPrinter::install();
/// let _ui = TestUi::new(ui! { App {} });
/// let commands = MADE.get().unwrap();
/// assert!(commands.run("file.print"));
/// assert_eq!(printer.printed()[0].pages.len(), 2);
/// ```
#[derive(Clone, Copy, PartialEq)]
pub struct Printing(Signal<PrintState>);

impl std::fmt::Debug for Printing {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.write_str("Printing")
  }
}

impl Printing {
  /// Printing for `pages`, titled `title`, on A4 with the default margins.
  ///
  /// # Panics
  ///
  /// If no component is building, as for all state.
  pub fn new(
    title: impl Into<String>,
    pages: impl Pages + 'static,
  ) -> Printing {
    Printing::from_rc(title, Rc::new(pages))
  }

  /// Printing for pages already shared.
  ///
  /// # Panics
  ///
  /// As [`Printing::new`].
  pub fn from_rc(
    title: impl Into<String>,
    pages: Rc<dyn Pages>,
  ) -> Printing {
    Printing(create_signal(PrintState {
      title: title.into(),
      author: None,
      setup: PageSetup::default(),
      pages,
      question: None,
      task: None,
      progress: None,
      outcome: None,
      version: 0,
      owner: dovetail::owner(),
    }))
  }

  /// The title, which a PDF and the printer's queue show.
  pub fn title(self) -> String {
    self.0.map(|s| s.title.clone())
  }

  /// Changes the title.
  pub fn set_title(
    self,
    title: impl Into<String>,
  ) {
    let title = title.into();
    self.0.update(|s| s.title = title);
  }

  /// Who made the document, if anyone is named.
  pub fn author(self) -> Option<String> {
    self.0.map(|s| s.author.clone())
  }

  /// Names who made the document, which a PDF's properties show, or no one
  /// with `None`, as at first.
  pub fn set_author(
    self,
    author: Option<String>,
  ) {
    self.0.update(|s| s.author = author);
  }

  /// The page setup.
  pub fn setup(self) -> PageSetup {
    self.0.map(|s| s.setup)
  }

  /// Changes the page setup.
  pub fn set_setup(
    self,
    setup: PageSetup,
  ) {
    self.0.update(|s| {
      if s.setup != setup {
        s.setup = setup;
        s.version += 1;
      }
    });
  }

  /// The pages.
  pub fn pages(self) -> Rc<dyn Pages> {
    self.0.map(|s| Rc::clone(&s.pages))
  }

  /// Prints other pages from now on.
  pub fn set_pages(
    self,
    pages: impl Pages + 'static,
  ) {
    let pages: Rc<dyn Pages> = Rc::new(pages);
    self.0.update(|s| {
      s.pages = pages;
      s.version += 1;
    });
  }

  /// Tells printing that what the pages show has changed, so the preview
  /// draws them again.
  pub fn changed(self) {
    self.pages().changed();
    self.0.update(|s| s.version += 1);
  }

  /// A number that changes whenever the pages or the setup change.
  pub fn version(self) -> u64 {
    self.0.map(|s| s.version)
  }

  /// Every page drawn for the page setup.
  pub fn document(self) -> PrintDocument {
    let job = self.job();
    job.document(&job.setup)
  }

  /// The document for `setup` as it is now, for a task to write: its pages
  /// are drawn here only if they cannot be drawn on another thread.
  fn source(
    self,
    setup: PageSetup,
  ) -> Source {
    let job = self.job();
    match job.pages.for_task() {
      Some(pages) => Source::ToDraw {
        pages,
        setup,
        title: job.title,
        author: job.author,
        language: Fonts::system().language(),
      },
      None => Source::Drawn(job.document(&setup)),
    }
  }

  /// The question being asked, if any.
  pub fn question(self) -> Option<PrintQuestion> {
    self.0.map(|s| s.question.clone())
  }

  /// Asks `question`, or nothing with `None`.
  pub fn set_question(
    self,
    question: Option<PrintQuestion>,
  ) {
    self.0.update(|s| s.question = question);
  }

  /// How the last printing or saving ended.
  pub fn outcome(self) -> Option<PrintOutcome> {
    self.0.map(|s| s.outcome.clone())
  }

  /// What the task saving or printing is called, and how far it has got,
  /// while one runs, in the locale of the component that is building.
  pub fn busy(self) -> Option<(String, Option<Progress>)> {
    let (what, total, progress) = self.0.map(|s| {
      s.task.as_ref().map(|(_, what, total)| {
        (*what, total.load(Ordering::Relaxed), s.progress.clone())
      })
    })?;
    let what = match what {
      Busy::Saving => tr!("busy-saving"),
      Busy::Printing => tr!("busy-printing"),
    };
    // The task's thread cannot know the locale, so it gives only how far
    // it has got, and the page is written here, from the share done.
    let progress = progress.map(|mut p| {
      if let Some(fraction) = p.fraction {
        let total = total.max(1);
        let page =
          ((fraction / PAGES_SHARE * total as f32).round() as usize).min(total);
        p.message = tr!("busy-page", page = page, count = total);
      }
      p
    });
    Some((what, progress))
  }

  /// Stops the task saving or printing, if one runs.
  pub fn cancel(self) {
    if let Some(task) = self.0.map(|s| s.task.as_ref().map(|t| t.0)) {
      task.cancel();
    }
  }

  fn finish(
    self,
    outcome: PrintOutcome,
  ) {
    self.0.update(|s| {
      s.task = None;
      s.progress = None;
      if let PrintOutcome::Failed(error) = &outcome {
        s.question = Some(PrintQuestion::Failed(error.clone()));
      }
      s.outcome = Some(outcome);
    });
  }

  fn job(self) -> PrintJob {
    self.0.map(|s| PrintJob {
      title: s.title.clone(),
      author: s.author.clone(),
      setup: s.setup,
      pages: Rc::clone(&s.pages),
    })
  }

  /// Prints through the system's print dialog. Where the system has none,
  /// shows Dovetail's own, which prints with `lp`, or says printing is not
  /// possible here.
  pub fn print(self) {
    let done = Callback::new(move |outcome| self.finish(outcome));
    if let Some(p) = printer()
      && p.print(self.job(), done)
    {
      return;
    }
    match lp_printers() {
      Some((printers, chosen)) if !printers.is_empty() => {
        self.set_question(Some(PrintQuestion::Print {
          printers,
          chosen,
          copies: 1,
          setup: self.setup(),
        }));
      },
      _ => self.finish(PrintOutcome::Failed(PrintError::NoPrinter)),
    }
  }

  /// Shows the system's page setup, or Dovetail's own where it has none.
  pub fn page_setup(self) {
    let done = Callback::new(move |chosen: Option<PageSetup>| {
      if let Some(setup) = chosen {
        self.set_setup(setup);
      }
    });
    if let Some(p) = printer()
      && p.page_setup(self.setup(), done)
    {
      return;
    }
    self.set_question(Some(PrintQuestion::PageSetup(self.setup())));
  }

  /// Asks where to save a PDF, then saves it as a task.
  pub fn save_pdf(self) {
    let name = format!("{}.pdf", self.title());
    // Usually called from a command, outside a build: the messages are
    // in the system's language.
    let dialog = FileDialog::save(tr!("save-pdf-title"))
      .name(name)
      .filter(FileFilter::new(tr!("pdf-documents"), &["pdf"]));
    let shown = show_file_dialog(
      dialog,
      Callback::new(move |path: Option<PathBuf>| {
        if let Some(path) = path {
          self.save_pdf_to(&path);
        }
      }),
    );
    if shown.is_err() {
      self.finish(PrintOutcome::Failed(PrintError::NoFileDialog));
    }
  }

  /// Saves the pages as a PDF at `path`, as a task, with its progress. The
  /// PDF is written and saved on the task's thread. The pages are drawn
  /// there too when [`Pages::for_task`] gives a copy of them, and otherwise
  /// now. Either way, they are saved as they are now.
  ///
  /// A file already at `path` is replaced only once the new one is whole,
  /// as [`write_whole`] does: when saving fails or is cancelled, it is left
  /// as it was.
  pub fn save_pdf_to(
    self,
    path: &Path,
  ) -> Task {
    let source = self.source(self.setup());
    let path = path.to_owned();
    self.run(Busy::Saving, source, None, move |bytes, _| {
      write_whole(&path, bytes).map_err(|e| PrintError::Save {
        path: path.clone(),
        source: Arc::new(e),
      })
    })
  }

  /// Writes `source` as a PDF on a task's thread, then gives it to `then`
  /// there. With `paper`, every page is put on paper of that size, made
  /// smaller if it must be.
  fn run(
    self,
    what: Busy,
    source: Source,
    paper: Option<Size>,
    then: impl FnOnce(&[u8], &PrintDocument) -> Result<(), PrintError>
    + Send
    + 'static,
  ) -> Task {
    let counted = Arc::new(AtomicUsize::new(match &source {
      Source::Drawn(doc) => doc.pages.len(),
      Source::ToDraw { .. } => 0,
    }));
    let total = Arc::clone(&counted);
    let owner = self.0.map(|s| s.owner);
    let task = dovetail::with_owner(owner, || {
      spawn_task(
        move |cx| {
          // Drawing here is half the work on the pages.
          let drawing = match &source {
            Source::Drawn(_) => 0.0,
            Source::ToDraw { .. } => 0.5,
          };
          // A cancelled task ends as cancelled, whatever its error.
          let stopped = |e: PdfError| PrintError::System(e.to_string());
          let doc = source
            .document(&mut |done, count| {
              total.store(count, Ordering::Relaxed);
              report(cx, done as f32 / count.max(1) as f32 * drawing)
            })
            .ok_or_else(|| stopped(PdfError::Cancelled))?;
          let (doc, reduced) = match paper {
            Some(paper) => doc.fitted_to(paper),
            None => (doc, Vec::new()),
          };
          let pages = doc.pages.len();
          let bytes =
            write_pdf_with(&doc, PdfOptions::default(), &mut |done| {
              let written = done as f32 / pages.max(1) as f32;
              report(cx, drawing + written * (1.0 - drawing))
            })
            .map_err(stopped)?;
          then(&bytes, &doc)?;
          Ok((pages, reduced))
        },
        Some(Callback::new(move |p: Progress| {
          self.0.update(|s| s.progress = Some(p));
        })),
        Callback::new(move |end: TaskEnd<(usize, Vec<usize>), PrintError>| {
          self.finish(match end {
            TaskEnd::Done((pages, reduced)) => {
              PrintOutcome::printed(pages, reduced)
            },
            TaskEnd::Failed(error) => PrintOutcome::Failed(error),
            TaskEnd::Panicked(message) => {
              PrintOutcome::Failed(PrintError::Panicked(message))
            },
            TaskEnd::Cancelled => PrintOutcome::Cancelled,
          });
        }),
      )
    });
    self.0.update(|s| {
      s.task = Some((task, what, counted));
      s.progress = None;
    });
    task
  }

  /// Prints with `lp` on `printer`, `copies` times, for `setup`: the
  /// answer to Dovetail's own print dialog.
  pub fn print_with_lp(
    self,
    printer: String,
    copies: u32,
    setup: PageSetup,
  ) -> Task {
    self.set_question(None);
    let source = self.source(setup);
    // lp prints a job on one size of paper.
    let paper = Some(setup.size());
    self.run(Busy::Printing, source, paper, move |bytes, doc| {
      lp(bytes, &printer, copies, &doc.title)
    })
  }

  /// Adds Print (Mod+P), Page Setup and Save as PDF to `commands`, named
  /// in the locale of the component that is building.
  pub fn add_commands(
    self,
    commands: Commands,
  ) -> Commands {
    commands
      .define(
        "file.print",
        tr!("command-print"),
        Some("Mod+P"),
        move || self.print(),
      )
      .define(
        "file.page_setup",
        tr!("command-page-setup"),
        None,
        move || {
          self.page_setup();
        },
      )
      .define("file.save_pdf", tr!("command-save-pdf"), None, move || {
        self.save_pdf();
      })
  }
}

/// The printers `lpstat` lists, and which is the default. `None` where
/// there is no `lpstat`, as on Windows.
pub fn lp_printers() -> Option<(Vec<String>, usize)> {
  if !cfg!(unix) {
    return None;
  }
  let listed = std::process::Command::new("lpstat")
    .arg("-e")
    .output()
    .ok()?;
  if !listed.status.success() {
    return None;
  }
  let printers: Vec<String> = String::from_utf8_lossy(&listed.stdout)
    .lines()
    .map(str::trim)
    .filter(|l| !l.is_empty())
    .map(str::to_owned)
    .collect();
  // "system default destination: name"
  let default = std::process::Command::new("lpstat")
    .arg("-d")
    .output()
    .ok()
    .and_then(|o| {
      let text = String::from_utf8_lossy(&o.stdout).into_owned();
      text
        .rsplit(':')
        .next()
        .map(|n| n.trim().to_owned())
    });
  let chosen = default
    .and_then(|d| printers.iter().position(|p| *p == d))
    .unwrap_or(0);
  Some((printers, chosen))
}

/// Prints a PDF with `lp`.
fn lp(
  pdf: &[u8],
  printer: &str,
  copies: u32,
  title: &str,
) -> Result<(), PrintError> {
  use std::sync::atomic::AtomicU32;
  static NEXT: AtomicU32 = AtomicU32::new(0);
  let file = std::env::temp_dir().join(format!(
    "dovetail-print-{}-{}.pdf",
    std::process::id(),
    NEXT.fetch_add(1, Ordering::Relaxed)
  ));
  std::fs::write(&file, pdf)
    .map_err(|e| PrintError::Io(std::sync::Arc::new(e)))?;
  let result = std::process::Command::new("lp")
    .args([
      "-d",
      printer,
      "-n",
      &copies.max(1).to_string(),
      "-t",
      title,
    ])
    .arg(&file)
    .output();
  // lp copies the file to its queue.
  let _ = std::fs::remove_file(&file);
  match result {
    Ok(o) if o.status.success() => Ok(()),
    Ok(o) => Err(PrintError::System(format!(
      "lp could not print: {}",
      String::from_utf8_lossy(&o.stderr).trim()
    ))),
    Err(e) => Err(PrintError::System(format!("lp could not start: {e}"))),
  }
}
