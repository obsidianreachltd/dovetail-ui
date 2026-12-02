//! What installing for one user needs from Windows (M27, D0035): string
//! and number values under `HKEY_CURRENT_USER`, deleting keys and values,
//! Start menu shortcuts carrying an application id, telling the shell that
//! file types changed, and writing resources into a finished program.
//! `dovetail-package` and its installer use it. The `unsafe` code lives in
//! `platform/` (D0013); this is its safe face.
//!
//! Every function works on Windows only, and does nothing or fails
//! elsewhere.

use std::path::Path;

/// Sets a string value under `HKEY_CURRENT_USER\path`, making the key if
/// needed; `None` sets the key's default value. Windows only: false
/// elsewhere.
pub fn set_user_string(
  path: &str,
  name: Option<&str>,
  value: &str,
) -> bool {
  #[cfg(windows)]
  {
    crate::platform::windows_shell::set_user_string(path, name, value)
  }
  #[cfg(not(windows))]
  {
    let _ = (path, name, value);
    false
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
/// default value with `None`. True when it is gone, or was never there.
/// Windows only.
pub fn delete_user_value(
  path: &str,
  name: Option<&str>,
) -> bool {
  #[cfg(windows)]
  {
    crate::platform::windows_install::delete_user_value(path, name)
  }
  #[cfg(not(windows))]
  {
    let _ = (path, name);
    false
  }
}

/// Sets a number value under `HKEY_CURRENT_USER\path`. Windows only.
pub fn set_user_number(
  path: &str,
  name: &str,
  value: u32,
) -> bool {
  #[cfg(windows)]
  {
    crate::platform::windows_install::set_user_number(path, name, value)
  }
  #[cfg(not(windows))]
  {
    let _ = (path, name, value);
    false
  }
}

/// Deletes `HKEY_CURRENT_USER\path` and all below it. Windows only.
pub fn delete_user_key(path: &str) -> bool {
  #[cfg(windows)]
  {
    crate::platform::windows_install::delete_user_key(path)
  }
  #[cfg(not(windows))]
  {
    let _ = path;
    false
  }
}

/// Makes a shortcut at `link` to `target`, carrying the application id
/// and the toast activator's class, given as `{...}` text. Windows only.
///
/// # Errors
///
/// When the class is not a GUID, the shortcut cannot be made, or not on
/// Windows.
pub fn make_shortcut(
  link: &Path,
  target: &Path,
  app_id: &str,
  activator: &str,
) -> Result<(), String> {
  #[cfg(windows)]
  {
    let class = crate::platform::windows_shell::parse_guid(activator)
      .ok_or("the activator is not a GUID")?;
    crate::platform::windows_shell::shortcut_to(link, target, app_id, class)
  }
  #[cfg(not(windows))]
  {
    let _ = (link, target, app_id, activator);
    Err("shortcuts are Windows'".into())
  }
}

/// Tells the shell that file types changed. Windows only.
pub fn file_types_changed() {
  #[cfg(windows)]
  crate::platform::windows_install::file_types_changed();
}

/// Writes resources into a finished Windows program: each its type, its
/// name as numbers, its language and its data. Windows only.
///
/// # Errors
///
/// When the program cannot be opened or written, or not on Windows.
pub fn update_resources(
  exe: &Path,
  resources: &[(u16, u16, u16, Vec<u8>)],
) -> Result<(), String> {
  #[cfg(windows)]
  {
    crate::platform::windows_install::update_resources(exe, resources)
  }
  #[cfg(not(windows))]
  {
    let _ = (exe, resources);
    Err("resources are Windows'".into())
  }
}
