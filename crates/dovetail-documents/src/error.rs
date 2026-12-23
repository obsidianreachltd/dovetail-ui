//! Why a document could not be saved, opened or recovered.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use dovetail_locale::tr;

/// What a document's kind says is wrong with bytes it cannot read, or with
/// a document it cannot save.
pub type FormatError = Box<dyn std::error::Error + Send + Sync>;

/// Why saving, opening or recovering a document failed. Nothing about the
/// document changes when it does.
///
/// Its text names the file, and [`source`](std::error::Error::source)
/// gives the system's error or the kind's. Cloning shares the error.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum DocumentError {
  /// The file could not be written.
  Save {
    /// The file.
    path: PathBuf,
    /// What the system said.
    source: Arc<std::io::Error>,
  },
  /// The document cannot be saved as it is, as its kind's `to_bytes` said.
  /// The file was not touched.
  Refused {
    /// The file it was to be saved to.
    path: PathBuf,
    /// Why the kind refused.
    source: Arc<dyn std::error::Error + Send + Sync>,
  },
  /// The file could not be read.
  Open {
    /// The file.
    path: PathBuf,
    /// What the system said.
    source: Arc<std::io::Error>,
  },
  /// The bytes are not a document of this kind, as its `from_bytes` said.
  Format {
    /// The file they came from; none for recovered work.
    path: Option<PathBuf>,
    /// What the kind said is wrong.
    source: Arc<dyn std::error::Error + Send + Sync>,
  },
}

impl DocumentError {
  /// The file the error is about, if there is one.
  pub fn path(&self) -> Option<&Path> {
    match self {
      DocumentError::Save { path, .. }
      | DocumentError::Refused { path, .. }
      | DocumentError::Open { path, .. } => Some(path),
      DocumentError::Format { path, .. } => path.as_deref(),
    }
  }

  /// What went wrong, in the user's language, for a dialog: one sentence
  /// for each kind of error. The error's own text, which is English for
  /// developers, goes below it.
  pub(crate) fn summary(&self) -> String {
    match self {
      DocumentError::Save { .. } | DocumentError::Refused { .. } => {
        tr!("error-save")
      },
      DocumentError::Open { .. } => tr!("error-open"),
      DocumentError::Format { path: Some(_), .. } => tr!("error-read"),
      DocumentError::Format { path: None, .. } => tr!("error-recover"),
    }
  }

  pub(crate) fn format(
    path: Option<&Path>,
    source: FormatError,
  ) -> DocumentError {
    DocumentError::Format {
      path: path.map(Path::to_owned),
      source: Arc::from(source),
    }
  }
}

impl fmt::Display for DocumentError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    match self {
      DocumentError::Save { path, source } => {
        write!(f, "{} could not be saved: {source}", path.display())
      },
      DocumentError::Refused { path, source } => {
        write!(f, "{} could not be saved: {source}", path.display())
      },
      DocumentError::Open { path, source } => {
        write!(f, "{} could not be opened: {source}", path.display())
      },
      DocumentError::Format { path: Some(path), source } => {
        write!(f, "{} could not be read: {source}", path.display())
      },
      DocumentError::Format { path: None, source } => {
        write!(f, "The work could not be recovered: {source}")
      },
    }
  }
}

impl std::error::Error for DocumentError {
  fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
    match self {
      DocumentError::Save { source, .. }
      | DocumentError::Open { source, .. } => Some(source.as_ref()),
      DocumentError::Refused { source, .. }
      | DocumentError::Format { source, .. } => Some(source.as_ref()),
    }
  }
}

/// Two errors are equal when they are clones of one error.
impl PartialEq for DocumentError {
  fn eq(
    &self,
    other: &DocumentError,
  ) -> bool {
    match (self, other) {
      (
        DocumentError::Save { path: a, source: x },
        DocumentError::Save { path: b, source: y },
      )
      | (
        DocumentError::Open { path: a, source: x },
        DocumentError::Open { path: b, source: y },
      ) => a == b && Arc::ptr_eq(x, y),
      (
        DocumentError::Refused { path: a, source: x },
        DocumentError::Refused { path: b, source: y },
      ) => a == b && Arc::ptr_eq(x, y),
      (
        DocumentError::Format { path: a, source: x },
        DocumentError::Format { path: b, source: y },
      ) => a == b && Arc::ptr_eq(x, y),
      _ => false,
    }
  }
}
