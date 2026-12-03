//! Installing for one user on Windows, with no administrator (M27 plan,
//! step 7): the files under `%LOCALAPPDATA%\Programs`, a Start menu
//! shortcut carrying the application id and the toast activator, the
//! activator's class, the file types, and an entry in Installed apps.
//!
//! What is installed is listed in `install.txt` beside the program, so
//! the uninstaller takes away exactly that.

use std::path::{Path, PathBuf};

use dovetail_desktop::prototype_package as win;

/// What an installer knows of the application, from `install.txt`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Installed {
  /// The name people see.
  pub name: String,
  /// The id.
  pub id: String,
  /// Who publishes it.
  pub publisher: String,
  /// The version.
  pub version: String,
  /// The program's file name.
  pub program: String,
  /// The toast activator's class.
  pub activator: String,
  /// Each file type: its name and extension.
  pub file_types: Vec<(String, String)>,
}

impl Installed {
  /// As lines of `key=value`.
  pub fn to_text(&self) -> String {
    let mut s = format!(
      "name={}\nid={}\npublisher={}\nversion={}\nprogram={}\nactivator={}\n",
      self.name,
      self.id,
      self.publisher,
      self.version,
      self.program,
      self.activator
    );
    for (name, ext) in &self.file_types {
      s += &format!("type={name}|{ext}\n");
    }
    s
  }

  /// Read from lines of `key=value`.
  pub fn from_text(text: &str) -> Installed {
    let mut i = Installed::default();
    for line in text.lines() {
      let Some((k, v)) = line.split_once('=') else {
        continue;
      };
      let v = v.to_owned();
      match k {
        "name" => i.name = v,
        "id" => i.id = v,
        "publisher" => i.publisher = v,
        "version" => i.version = v,
        "program" => i.program = v,
        "activator" => i.activator = v,
        "type" => {
          if let Some((n, e)) = v.split_once('|') {
            i.file_types.push((n.to_owned(), e.to_owned()));
          }
        },
        _ => {},
      }
    }
    i
  }

  /// The folder it installs to.
  pub fn folder(&self) -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
      .map(|d| PathBuf::from(d).join("Programs").join(&self.name))
  }

  /// Its Start menu shortcut.
  pub fn shortcut(&self) -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| {
      PathBuf::from(d)
        .join(r"Microsoft\Windows\Start Menu\Programs")
        .join(format!("{}.lnk", self.name))
    })
  }

  /// The registry keys it makes under `HKEY_CURRENT_USER`, each taken
  /// away whole on uninstalling.
  pub fn keys(&self) -> Vec<String> {
    let mut keys = vec![
      format!(r"Software\Classes\AppUserModelId\{}", self.id),
      format!(r"Software\Classes\CLSID\{}", self.activator),
      format!(
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}",
        self.id
      ),
    ];
    for (_, ext) in &self.file_types {
      keys.push(format!(r"Software\Classes\{}.{ext}", self.id));
      // The extension is the application's own, so its key goes too.
      keys.push(format!(r"Software\Classes\.{ext}"));
    }
    keys
  }
}

/// Installs `files` for `app`, and gives what was done, step by step.
///
/// # Errors
///
/// The step that failed.
pub fn install(
  app: &Installed,
  files: &[(String, Vec<u8>)],
  uninstaller: &[u8],
) -> Result<Vec<String>, String> {
  let mut done = Vec::new();
  let folder = app.folder().ok_or("no LOCALAPPDATA")?;
  std::fs::create_dir_all(&folder)
    .map_err(|e| format!("{}: {e}", folder.display()))?;
  let mut size = 0;
  for (path, data) in files {
    let to = folder.join(path);
    if let Some(dir) = to.parent() {
      std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&to, data).map_err(|e| format!("{}: {e}", to.display()))?;
    size += data.len();
  }
  std::fs::write(folder.join("uninstall.exe"), uninstaller)
    .map_err(|e| e.to_string())?;
  std::fs::write(folder.join("install.txt"), app.to_text())
    .map_err(|e| e.to_string())?;
  done.push(format!("{} files in {}", files.len() + 2, folder.display()));

  let exe = folder.join(&app.program);
  let exe_text = exe.display().to_string();
  let set =
    |path: &str, name: Option<&str>, value: &str| -> Result<(), String> {
      if win::set_user_string(path, name, value).is_ok() {
        Ok(())
      } else {
        Err(format!(r"HKCU\{path} could not be set"))
      }
    };
  set(
    &format!(r"Software\Classes\AppUserModelId\{}", app.id),
    Some("DisplayName"),
    &app.name,
  )?;
  set(
    &format!(r"Software\Classes\CLSID\{}\LocalServer32", app.activator),
    None,
    &format!("\"{exe_text}\""),
  )?;
  win::make_shortcut(
    &app.shortcut().ok_or("no APPDATA")?,
    &exe,
    &app.id,
    &app.activator,
  )
  .map_err(|e| e.to_string())?;
  done
    .push("a Start menu shortcut with the application id and activator".into());
  for (name, ext) in &app.file_types {
    let prog = format!("{}.{ext}", app.id);
    set(&format!(r"Software\Classes\{prog}"), None, name)?;
    set(
      &format!(r"Software\Classes\{prog}\DefaultIcon"),
      None,
      &format!("{}", folder.join(format!("{ext}.ico")).display()),
    )?;
    set(
      &format!(r"Software\Classes\{prog}\shell\open\command"),
      None,
      &format!("\"{exe_text}\" \"%1\""),
    )?;
    set(&format!(r"Software\Classes\.{ext}"), None, &prog)?;
    set(
      &format!(r"Software\Classes\.{ext}\OpenWithProgids"),
      Some(&prog),
      "",
    )?;
    done.push(format!(".{ext} files open with {}", app.name));
  }
  win::file_types_changed();
  let uninstall = format!(
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}",
    app.id
  );
  let un = folder.join("uninstall.exe").display().to_string();
  set(&uninstall, Some("DisplayName"), &app.name)?;
  set(&uninstall, Some("DisplayVersion"), &app.version)?;
  set(&uninstall, Some("Publisher"), &app.publisher)?;
  set(&uninstall, Some("DisplayIcon"), &exe_text)?;
  set(
    &uninstall,
    Some("InstallLocation"),
    &folder.display().to_string(),
  )?;
  set(
    &uninstall,
    Some("UninstallString"),
    &format!("\"{un}\" --uninstall"),
  )?;
  set(
    &uninstall,
    Some("QuietUninstallString"),
    &format!("\"{un}\" --uninstall --quiet"),
  )?;
  let _ = win::set_user_number(&uninstall, "NoModify", 1);
  let _ = win::set_user_number(&uninstall, "NoRepair", 1);
  let _ =
    win::set_user_number(&uninstall, "EstimatedSize", (size / 1024) as u32);
  done.push("an entry in Installed apps".into());
  Ok(done)
}

/// Takes away what `install` did for the application installed in
/// `folder`. Files that cannot go yet, such as a running uninstaller, are
/// listed.
pub fn uninstall(folder: &Path) -> Result<Vec<String>, String> {
  let text = std::fs::read_to_string(folder.join("install.txt"))
    .map_err(|e| format!("nothing installed in {}: {e}", folder.display()))?;
  let app = Installed::from_text(&text);
  let mut left = Vec::new();
  for key in app.keys() {
    if win::delete_user_key(&key).is_err() {
      left.push(format!(r"HKCU\{key}"));
    }
  }
  if let Some(link) = app.shortcut()
    && link.exists()
    && std::fs::remove_file(&link).is_err()
  {
    left.push(link.display().to_string());
  }
  win::file_types_changed();
  // The folder may hold the uninstaller that is running: try for a while.
  for _ in 0..50 {
    if std::fs::remove_dir_all(folder).is_ok() || !folder.exists() {
      return Ok(left);
    }
    std::thread::sleep(std::time::Duration::from_millis(100));
  }
  left.push(folder.display().to_string());
  Ok(left)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn what_is_installed_reads_back() {
    let i = Installed {
      name: "Board Editor".into(),
      id: "a.b".into(),
      publisher: "P".into(),
      version: "1.0".into(),
      program: "documents.exe".into(),
      activator: "{X}".into(),
      file_types: vec![("Board".into(), "board".into())],
    };
    assert_eq!(Installed::from_text(&i.to_text()), i);
    assert!(
      i.keys()
        .contains(&r"Software\Classes\.board".to_owned())
    );
  }
}
