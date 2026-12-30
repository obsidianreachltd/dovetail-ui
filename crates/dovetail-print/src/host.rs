//! The printer host (D0034): the system's print dialog and page setup,
//! installed for each thread by the desktop crate, as file dialogs are.

use std::cell::RefCell;
use std::rc::Rc;

use dovetail_core::Callback;

use crate::page::PrintDocument;
use crate::pages::{Pages, render};
use crate::setup::PageSetup;

/// Something to print: its title, the page setup chosen so far, and its
/// pages, which are drawn again for the paper the printer has.
#[derive(Clone)]
pub struct PrintJob {
  /// The title, which the printer's queue lists.
  pub title: String,
  /// Who made it, if anyone is named. A PDF made by the system's print
  /// dialog may keep it.
  pub author: Option<String>,
  /// The page setup chosen so far. The print dialog may change it.
  pub setup: PageSetup,
  /// The pages.
  pub pages: Rc<dyn Pages>,
}

impl std::fmt::Debug for PrintJob {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("PrintJob")
      .field("title", &self.title)
      .field("author", &self.author)
      .field("setup", &self.setup)
      .finish_non_exhaustive()
  }
}

impl PrintJob {
  /// Every page drawn for `setup`.
  pub fn document(
    &self,
    setup: &PageSetup,
  ) -> PrintDocument {
    PrintDocument {
      author: self.author.clone(),
      ..render(&*self.pages, setup, &self.title)
    }
  }
}

/// How printing ended.
#[derive(Clone, Debug, PartialEq)]
pub enum PrintOutcome {
  /// The pages went to the printer: how many.
  Printed(usize),
  /// The pages went to the printer, but some were larger than the paper it
  /// had, so they were made smaller to fit. Only pages with sizes of their
  /// own ([`Pages::page_size`]) end like this.
  Reduced {
    /// How many pages were printed.
    pages: usize,
    /// The pages made smaller, from 0, in order.
    reduced: Vec<usize>,
  },
  /// The user cancelled.
  Cancelled,
  /// Printing failed. The error's text is for the user.
  Failed(crate::PrintError),
}

impl PrintOutcome {
  /// `pages` printed, of which `reduced` were made smaller, if any.
  pub fn printed(
    pages: usize,
    reduced: Vec<usize>,
  ) -> PrintOutcome {
    if reduced.is_empty() {
      PrintOutcome::Printed(pages)
    } else {
      PrintOutcome::Reduced { pages, reduced }
    }
  }
}

/// Prints and shows page setup with the system's dialogs.
pub trait Printer {
  /// Shows page setup starting from `setup`, and gives `done` the setup
  /// chosen, or `None` when the user cancelled. Returns false, without
  /// calling `done`, when there is no such dialog here.
  fn page_setup(
    &self,
    setup: PageSetup,
    done: Callback<Option<PageSetup>>,
  ) -> bool;

  /// Shows the print dialog for `job` and prints it, and tells `done` how
  /// it ended. Returns false, without calling `done`, when it cannot print
  /// here, so the caller can fall back.
  fn print(
    &self,
    job: PrintJob,
    done: Callback<PrintOutcome>,
  ) -> bool;
}

thread_local! {
  static PRINTER: RefCell<Option<Rc<dyn Printer>>> = const { RefCell::new(None) };
}

/// Installs the printer for this thread, or removes it with `None`. The
/// desktop crate installs the system's; tests install a
/// [`TestPrinter`](crate::testing::TestPrinter).
pub fn set_printer(printer: Option<Rc<dyn Printer>>) {
  PRINTER.with_borrow_mut(|p| *p = printer);
}

/// The printer installed now.
pub fn printer() -> Option<Rc<dyn Printer>> {
  PRINTER.with_borrow(Clone::clone)
}
