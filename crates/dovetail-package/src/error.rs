//! Why packaging, installing or reading an identity failed.

use std::fmt;

/// What kind of step failed, from [`PackageError::kind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PackageErrorKind {
  /// The application's identity is missing or wrong, or Cargo could not
  /// give it.
  Identity,
  /// The icon could not be read.
  Icon,
  /// A file could not be read or written.
  File,
  /// A system tool, such as `codesign` or `appimagetool`, failed.
  Tool,
  /// Installing or uninstalling failed.
  Install,
}

/// Why packaging, installing or reading an identity failed. Its text is
/// for the developer, or the person installing, and names the file or
/// tool.
///
/// A caller can tell the kinds apart:
///
/// ```
/// use dovetail_package::{PackageError, PackageErrorKind};
///
/// let error = PackageError::new(PackageErrorKind::Icon, "icon.svg: not found");
/// assert_eq!(error.kind(), PackageErrorKind::Icon);
/// assert!(error.to_string().contains("icon.svg"));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
  kind: PackageErrorKind,
  message: String,
}

impl PackageError {
  /// An error of `kind` that says `message`.
  pub fn new(
    kind: PackageErrorKind,
    message: impl Into<String>,
  ) -> PackageError {
    PackageError { kind, message: message.into() }
  }

  /// What kind of step failed.
  pub fn kind(&self) -> PackageErrorKind {
    self.kind
  }

  pub(crate) fn identity(message: impl Into<String>) -> PackageError {
    PackageError::new(PackageErrorKind::Identity, message)
  }

  pub(crate) fn icon(message: impl Into<String>) -> PackageError {
    PackageError::new(PackageErrorKind::Icon, message)
  }

  pub(crate) fn file(message: impl Into<String>) -> PackageError {
    PackageError::new(PackageErrorKind::File, message)
  }

  pub(crate) fn tool(message: impl Into<String>) -> PackageError {
    PackageError::new(PackageErrorKind::Tool, message)
  }

  pub(crate) fn install(message: impl Into<String>) -> PackageError {
    PackageError::new(PackageErrorKind::Install, message)
  }
}

impl fmt::Display for PackageError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str(&self.message)
  }
}

impl std::error::Error for PackageError {}
