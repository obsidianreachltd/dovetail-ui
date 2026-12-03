//! What installing for one user needs from Windows (M27, D0035): string
//! and number values under `HKEY_CURRENT_USER`, deleting keys and values,
//! Start menu shortcuts carrying an application id, telling the shell that
//! file types changed, and writing resources into a finished program.
//! `dovetail-package` and its installer use it. The `unsafe` code lives in
//! `platform/` (D0013); this is its safe face.
//!
//! Every function works on Windows only. Elsewhere it does nothing, or
//! fails with [`InstallError::Unsupported`].

use std::fmt;
use std::path::Path;

/// Why a step of installing failed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum InstallError {
  /// This works on Windows only.
  Unsupported,
  /// The toast activator's class is not a GUID in `{...}`.
  BadActivator,
  /// Windows refused, and this says what.
  System(String),
}

impl fmt::Display for InstallError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    match self {
      InstallError::Unsupported => f.write_str("this works on Windows only"),
      InstallError::BadActivator => f.write_str("the activator is not a GUID"),
      InstallError::System(message) => f.write_str(message),
    }
  }
}

impl std::error::Error for InstallError {}

/// A resource to write into a program, with [`update_resources`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
  /// Its type, such as 3 for an icon or 24 for a manifest.
  pub kind: u16,
  /// Its name, as a number.
  pub name: u16,
  /// Its language, such as `0x0409` for US English.
  pub language: u16,
  /// What it holds.
  pub data: Vec<u8>,
}

/// Turns a platform function's answer into a result.
#[cfg(windows)]
fn done(
  worked: bool,
  what: impl FnOnce() -> String,
) -> Result<(), InstallError> {
  if worked {
    Ok(())
  } else {
    Err(InstallError::System(what()))
  }
}

/// Sets a string value under `HKEY_CURRENT_USER\path`, making the key if
/// needed; `None` sets the key's default value.
///
/// # Errors
///
/// [`InstallError::System`] when Windows refuses, and
/// [`InstallError::Unsupported`] elsewhere.
pub fn set_user_string(
  path: &str,
  name: Option<&str>,
  value: &str,
) -> Result<(), InstallError> {
  #[cfg(windows)]
  {
    done(
      crate::platform::windows_shell::set_user_string(path, name, value),
      || format!(r"HKCU\{path} could not be set"),
    )
  }
  #[cfg(not(windows))]
  {
    let _ = (path, name, value);
    Err(InstallError::Unsupported)
  }
}

/// The string value `name` under `HKEY_CURRENT_USER\path`, or its
/// default value with `None`. Windows only: `None` elsewhere.
pub fn user_string(
  path: &str,
  name: Option<&str>,
) -> Option<String> {
  #[cfg(windows)]
  {
    crate::platform::windows_install::user_string(path, name)
  }
  #[cfg(not(windows))]
  {
    let _ = (path, name);
    None
  }
}

/// Deletes the value `name` under `HKEY_CURRENT_USER\path`, or the key's
/// default value with `None`. It is done when the value is gone, or was
/// never there.
///
/// # Errors
///
/// [`InstallError::System`] when Windows refuses, and
/// [`InstallError::Unsupported`] elsewhere.
pub fn delete_user_value(
  path: &str,
  name: Option<&str>,
) -> Result<(), InstallError> {
  #[cfg(windows)]
  {
    done(
      crate::platform::windows_install::delete_user_value(path, name),
      || format!(r"a value of HKCU\{path} could not be deleted"),
    )
  }
  #[cfg(not(windows))]
  {
    let _ = (path, name);
    Err(InstallError::Unsupported)
  }
}

/// Sets a number value under `HKEY_CURRENT_USER\path`.
///
/// # Errors
///
/// [`InstallError::System`] when Windows refuses, and
/// [`InstallError::Unsupported`] elsewhere.
pub fn set_user_number(
  path: &str,
  name: &str,
  value: u32,
) -> Result<(), InstallError> {
  #[cfg(windows)]
  {
    done(
      crate::platform::windows_install::set_user_number(path, name, value),
      || format!(r"HKCU\{path} could not be set"),
    )
  }
  #[cfg(not(windows))]
  {
    let _ = (path, name, value);
    Err(InstallError::Unsupported)
  }
}

/// Deletes `HKEY_CURRENT_USER\path` and all below it.
///
/// # Errors
///
/// [`InstallError::System`] when Windows refuses, and
/// [`InstallError::Unsupported`] elsewhere.
pub fn delete_user_key(path: &str) -> Result<(), InstallError> {
  #[cfg(windows)]
  {
    done(
      crate::platform::windows_install::delete_user_key(path),
      || format!(r"HKCU\{path} could not be deleted"),
    )
  }
  #[cfg(not(windows))]
  {
    let _ = path;
    Err(InstallError::Unsupported)
  }
}

/// Makes a shortcut at `link` to `target`, carrying the application id
/// and the toast activator's class, given as `{...}` text.
///
/// # Errors
///
/// [`InstallError::BadActivator`] when the class is not a GUID,
/// [`InstallError::System`] when the shortcut cannot be made, and
/// [`InstallError::Unsupported`] elsewhere than Windows.
pub fn make_shortcut(
  link: &Path,
  target: &Path,
  app_id: &str,
  activator: &str,
) -> Result<(), InstallError> {
  #[cfg(windows)]
  {
    let class = crate::platform::windows_shell::parse_guid(activator)
      .ok_or(InstallError::BadActivator)?;
    crate::platform::windows_shell::shortcut_to(link, target, app_id, class)
      .map_err(InstallError::System)
  }
  #[cfg(not(windows))]
  {
    let _ = (link, target, app_id, activator);
    Err(InstallError::Unsupported)
  }
}

/// Tells the shell that file types changed. Windows only: nothing happens
/// elsewhere.
pub fn file_types_changed() {
  #[cfg(windows)]
  crate::platform::windows_install::file_types_changed();
}

/// Writes resources into a finished Windows program.
///
/// # Errors
///
/// [`InstallError::System`] when the program cannot be opened or written,
/// and [`InstallError::Unsupported`] elsewhere than Windows.
pub fn update_resources(
  exe: &Path,
  resources: &[Resource],
) -> Result<(), InstallError> {
  #[cfg(windows)]
  {
    let list: Vec<(u16, u16, u16, Vec<u8>)> = resources
      .iter()
      .map(|r| (r.kind, r.name, r.language, r.data.clone()))
      .collect();
    crate::platform::windows_install::update_resources(exe, &list)
      .map_err(InstallError::System)
  }
  #[cfg(not(windows))]
  {
    let _ = (exe, resources);
    Err(InstallError::Unsupported)
  }
}
