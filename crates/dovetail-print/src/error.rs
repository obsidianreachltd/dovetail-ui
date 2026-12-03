//! Why printing, or writing a PDF, failed.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

/// Why printing or saving as PDF failed. Its text is for the user.
///
/// Cloning shares the error. Two errors are equal when they are the same
/// kind with the same text, or clones of one system error.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum PrintError {
  /// There is no printer to print with here.
  NoPrinter,
  /// There is no file dialog here to choose where to save.
  NoFileDialog,
  /// The PDF could not be saved to this file.
  Save {
    /// The file.
    path: PathBuf,
    /// What the system said.
    source: Arc<std::io::Error>,
  },
  /// The pages could not be written for the printer.
  Io(Arc<std::io::Error>),
  /// The system's printing failed, and said this.
  System(String),
  /// The work stopped with a panic, with this message.
  Panicked(String),
}

impl fmt::Display for PrintError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    match self {
      PrintError::NoPrinter => f.write_str(
        "There is no printer to print with here. Save as PDF instead.",
      ),
      PrintError::NoFileDialog => {
        f.write_str("There is no file dialog here to choose where to save.")
      },
      PrintError::Save { path, source } => write!(
        f,
        "The PDF could not be saved to {}: {source}",
        path.display()
      ),
      PrintError::Io(e) => {
        write!(f, "The pages could not be written for the printer: {e}")
      },
      PrintError::System(message) => f.write_str(message),
      PrintError::Panicked(message) => {
        write!(f, "Printing stopped: {message}")
      },
    }
  }
}

impl std::error::Error for PrintError {
  fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
    match self {
      PrintError::Save { source, .. } | PrintError::Io(source) => {
        Some(source.as_ref())
      },
      _ => None,
    }
  }
}

impl PartialEq for PrintError {
  fn eq(
    &self,
    other: &PrintError,
  ) -> bool {
    match (self, other) {
      (PrintError::NoPrinter, PrintError::NoPrinter)
      | (PrintError::NoFileDialog, PrintError::NoFileDialog) => true,
      (
        PrintError::Save { path: a, source: x },
        PrintError::Save { path: b, source: y },
      ) => a == b && Arc::ptr_eq(x, y),
      (PrintError::Io(x), PrintError::Io(y)) => Arc::ptr_eq(x, y),
      (PrintError::System(a), PrintError::System(b))
      | (PrintError::Panicked(a), PrintError::Panicked(b)) => a == b,
      _ => false,
    }
  }
}

/// Why a PDF was not written.
#[derive(Debug)]
#[non_exhaustive]
pub enum PdfError {
  /// The progress callback asked to stop.
  Cancelled,
  /// The PDF could not be written out.
  Io(std::io::Error),
}

impl fmt::Display for PdfError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    match self {
      PdfError::Cancelled => f.write_str("writing the PDF was cancelled"),
      PdfError::Io(e) => write!(f, "the PDF could not be written: {e}"),
    }
  }
}

impl std::error::Error for PdfError {
  fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
    match self {
      PdfError::Io(e) => Some(e),
      PdfError::Cancelled => None,
    }
  }
}

impl From<std::io::Error> for PdfError {
  fn from(e: std::io::Error) -> PdfError {
    PdfError::Io(e)
  }
}
