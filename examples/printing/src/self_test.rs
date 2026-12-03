//! The self-test, in a real window (M20, `TestWindows`). Input goes
//! through the window's own test functions, so nothing reaches the system.
//! A test printer stands in for the system's print dialog, and test file
//! dialogs answer Save as PDF. It checks:
//!
//! - the preview shows the pages, labelled for assistive tools, and moves
//!   between them and zooms;
//! - Page Setup changes the pages, and Print (Mod+P) sends them all, drawn
//!   for the paper chosen;
//! - Save as PDF writes a PDF whose pages, text, fonts, image and link
//!   read back.

use std::cell::RefCell;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use dovetail::host::{FileDialogs, set_file_dialogs};
use dovetail::print::testing::{PdfReader, TestPrinter};
use dovetail::print::{Orientation, PageSetup, Paper, PrintOutcome};
use dovetail::{Callback, FileDialog, NoDialog, Role};
use dovetail_testing::role;
use dovetail_testing::windows::TestWindows;

use crate::{STATE, State};

fn state() -> State {
  STATE.get().expect("the app is built")
}

/// Waits until `check` is true, then says it passed.
fn expect(
  t: &mut TestWindows,
  says: &str,
  mut check: impl FnMut(&mut TestWindows) -> bool,
) {
  t.wait_until(says, |t| check(t));
  println!("PASS  {says}");
}

/// File dialogs that save where the test says.
struct SaveTo(PathBuf, RefCell<Vec<FileDialog>>);

impl FileDialogs for SaveTo {
  fn show(
    &self,
    dialog: FileDialog,
    done: Callback<Option<PathBuf>>,
  ) -> Result<(), NoDialog> {
    self.1.borrow_mut().push(dialog);
    done.call(Some(self.0.clone()));
    Ok(())
  }
}

fn count() -> usize {
  let printing = state().printing;
  printing.pages().count(&printing.setup())
}

fn steps(t: &mut TestWindows) {
  let w = t.open("Printing self-test", (1000.0, 760.0), ui_root());
  let pages = count();
  expect(t, "the preview shows the first page, labelled", |t| {
    t.has(w, role(Role::Image).label(format!("Page 1 of {pages}")))
  });
  assert!(pages >= 2, "the report has its chart on a page of its own");
  t.click(w, role(Role::Button).label("Next"));
  expect(t, "Next shows the second page", |t| {
    t.has(w, role(Role::Image).label(format!("Page 2 of {pages}")))
  });
  t.click(w, role(Role::Button).label("Zoom in"));
  expect(t, "Zoom in makes the page larger", |t| {
    t.has(w, dovetail_testing::text("125%"))
  });

  // A test printer instead of the system's dialogs.
  let printer = t.with(|_| TestPrinter::install());
  let letter =
    PageSetup::new(Paper::Letter).orientation(Orientation::Landscape);
  printer.answer_page_setup(Some(letter));
  t.with(|_| state().commands.run("file.page_setup"));
  expect(
    t,
    "Page Setup changes the paper, and the pages follow",
    |t| {
      let landscape = count();
      state().printing.setup() == letter
        && t.has(w, role(Role::Image).label(format!("Page 2 of {landscape}")))
    },
  );

  t.click(w, role(Role::Image).label(format!("Page 2 of {}", count())));
  t.shortcut(w, 'p');
  let landscape = count();
  expect(
    t,
    "Mod+P prints every page, drawn for the paper chosen",
    |_| {
      let printed = printer.printed();
      printed.len() == 1
        && printed[0].pages.len() == landscape
        && printed[0].pages[0].size == letter.size()
        && state().printing.outcome() == Some(PrintOutcome::Printed(landscape))
    },
  );

  // Save as PDF, through test file dialogs.
  let path = std::env::temp_dir().join(format!(
    "dovetail-printing-self-test-{}.pdf",
    std::process::id()
  ));
  let dialogs = Rc::new(SaveTo(path.clone(), RefCell::new(Vec::new())));
  let given = Rc::clone(&dialogs);
  t.with(move |_| set_file_dialogs(Some(given)));
  t.with(|_| state().commands.run("file.save_pdf"));
  expect(t, "Save as PDF asks where, named after the report", |_| {
    dialogs.1.borrow().first().is_some_and(|d| {
      d.name.as_deref() == Some("Quarterly report.pdf")
        && d.default_extension() == Some("pdf")
    })
  });
  expect(t, "the PDF is saved by a task", |_| {
    state().printing.busy().is_none() && path.exists()
  });
  let pdf = std::fs::read(&path).expect("the PDF");
  let reader = PdfReader::new(&pdf).expect("the PDF reads back");
  assert_eq!(reader.page_count(), landscape);
  assert_eq!(reader.title().as_deref(), Some("Quarterly report"));
  let (w_pt, h_pt) = reader.page_size(0).expect("a page size");
  assert!((w_pt - 792.0).abs() < 0.01 && (h_pt - 612.0).abs() < 0.01);
  println!("PASS  the PDF has every page, on landscape Letter");
  let first = reader
    .page_text(0)
    .expect("the first page's text");
  let last = reader
    .page_text(landscape - 1)
    .expect("the last page's text");
  assert!(first.starts_with("Quarterly report"), "{first}");
  assert!(first.contains("each month"), "{first}");
  assert!(first.contains("Page 1 of"), "{first}");
  assert!(last.contains("Parts made each month"), "{last}");
  assert!(first.contains('ن') && first.contains('ج'), "{first}");
  println!("PASS  its text reads back, Arabic included");
  let fonts = reader.page_fonts(0);
  assert!(
    !fonts.is_empty() && fonts.iter().all(|f| f.embedded && f.to_unicode),
    "{fonts:?}"
  );
  println!("PASS  its fonts are embedded, with maps back to the text");
  assert_eq!(reader.page_images(0), [(96, 64)]);
  assert_eq!(reader.page_links(0), ["https://example.com/method"]);
  println!("PASS  its image and its link are there");
  let _ = std::fs::remove_file(&path);
  t.with(|_| {
    set_file_dialogs(None);
    TestPrinter::uninstall();
  });
  t.close_all();
}

fn ui_root() -> dovetail::View {
  use dovetail::prelude::*;
  ui! { crate::App {} }
}

pub fn run() -> ExitCode {
  let mut t = TestWindows::new();
  // A failed check panics with what it waited for, and the program fails.
  steps(&mut t);
  println!("PASS  printing works with the pointer and the keyboard");
  ExitCode::SUCCESS
}
