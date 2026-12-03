//! Windows (M27, D0035): the program's resources, and installing for one
//! user with no administrator.
//!
//! - The files go in `%LOCALAPPDATA%\Programs\<name>`.
//! - A Start menu shortcut carries the application id and the toast
//!   activator (M23).
//! - The activator's class and each file type are registered under
//!   `HKCU\Software\Classes`, and the application is listed in Installed
//!   apps.
//!
//! What was done is listed in `install.txt` beside the program, so
//! uninstalling takes away exactly that.

use std::path::{Path, PathBuf};

use dovetail_desktop::install as win;

use crate::PackageError;

use crate::archive;
use crate::icons::{self, Picture};
use crate::identity::Identity;
use crate::resources;

/// What an installer knows of the application, kept as `install.txt`.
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
  /// The program's file name, with `.exe`.
  pub program: String,
  /// The toast activator's class.
  pub activator: String,
  /// Each file type: its name and one extension.
  pub file_types: Vec<(String, String)>,
  /// The extensions whose default this installer set, because none was
  /// set: uninstalling clears only these.
  pub owned: Vec<String>,
}

impl Installed {
  /// What to install for `identity`.
  pub fn of(identity: &Identity) -> Installed {
    Installed {
      name: identity.name.clone(),
      id: identity.id.clone(),
      publisher: identity.publisher.clone(),
      version: identity.version.clone(),
      program: format!("{}.exe", identity.program),
      activator: identity.activator(),
      file_types: identity
        .file_types
        .iter()
        .flat_map(|f| {
          f.extensions
            .iter()
            .map(|e| (f.name.clone(), e.clone()))
        })
        .collect(),
      owned: Vec::new(),
    }
  }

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
    for ext in &self.owned {
      s += &format!("owns={ext}\n");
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
        "owns" => i.owned.push(v),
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

  /// The ProgID of the file type with extension `ext`.
  pub fn prog_id(
    &self,
    ext: &str,
  ) -> String {
    format!("{}.{ext}", self.id)
  }

  /// The registry keys of its own under `HKEY_CURRENT_USER`, each taken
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
      keys.push(format!(r"Software\Classes\{}", self.prog_id(ext)));
    }
    keys
  }
}

/// Writes the program's resources into it: its icon, version details and
/// manifest.
///
/// # Errors
///
/// When the program cannot be written.
pub(crate) fn add_resources(
  program: &Path,
  identity: &Identity,
  picture: &Picture,
) -> Result<(), String> {
  win::update_resources(program, &resources::resources(identity, picture))
    .map_err(|e| e.to_string())
}

/// One thing installing did, which the installer's summary shows. The
/// installer words each in the language of the person installing; its
/// `Display` is English, for scripts and logs.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Step {
  /// An older version, this one, was replaced.
  Replaced {
    /// The older version.
    version: String,
  },
  /// `count` files were copied into `folder`.
  Files {
    /// How many files.
    count: usize,
    /// Where they went.
    folder: PathBuf,
  },
  /// A Start menu shortcut was made.
  Shortcut,
  /// Files with `extension` keep opening with `other`, which was their
  /// default already. The application is in their Open with list.
  OpenWith {
    /// The extension, without its dot.
    extension: String,
    /// The program they open with, as the registry names it.
    other: String,
  },
  /// Files with `extension` are known as `name`.
  FileType {
    /// The extension, without its dot.
    extension: String,
    /// The file type's name.
    name: String,
  },
  /// The application is listed in Installed apps.
  Listed,
}

impl std::fmt::Display for Step {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    match self {
      Step::Replaced { version } => write!(f, "version {version} replaced"),
      Step::Files { count, folder } => {
        write!(f, "{count} files in {}", folder.display())
      },
      Step::Shortcut => f.write_str("a Start menu shortcut"),
      Step::OpenWith { extension, other } => write!(
        f,
        ".{extension} keeps opening with {other}; this application is in its Open with list"
      ),
      Step::FileType { extension, name } => {
        write!(f, ".{extension} files: {name}")
      },
      Step::Listed => f.write_str("an entry in Installed apps"),
    }
  }
}

/// Files by their paths, as an installer holds them.
type Files = Vec<(String, Vec<u8>)>;

/// What an installer holds: the installer program on its own, and the
/// application's files, `install.txt` among them.
///
/// # Errors
///
/// [`PackageErrorKind::Install`](crate::PackageErrorKind::Install) when
/// `file` holds no application, or what it holds is broken.
pub fn read_installer(file: &[u8]) -> Result<(&[u8], Files), PackageError> {
  let (stub, payload) = crate::archive::split(file).ok_or_else(|| {
    PackageError::install(
      "this installer holds no application: make one with `dovetail build --package`",
    )
  })?;
  let files = crate::archive::unpack(payload).map_err(PackageError::install)?;
  Ok((stub, files))
}

/// Makes the installer: `stub`, the installer program, with the
/// application's files appended. `program` is the built program, already
/// given its resources.
pub(crate) fn installer(
  identity: &Identity,
  program: &[u8],
  picture: &Picture,
  stub: &[u8],
) -> Vec<u8> {
  let installed = Installed::of(identity);
  let ico = icons::ico(picture);
  let mut files = vec![
    ("install.txt".to_owned(), installed.to_text().into_bytes()),
    (installed.program.clone(), program.to_vec()),
    ("app.ico".to_owned(), ico.clone()),
  ];
  for (_, ext) in &installed.file_types {
    files.push((format!("{ext}.ico"), ico.clone()));
  }
  archive::installer(stub, &archive::payload(&files))
}

/// True when `path` is a program that is running, so it cannot be
/// replaced.
pub fn in_use(path: &Path) -> bool {
  path.exists()
    && std::fs::OpenOptions::new()
      .append(true)
      .open(path)
      .is_err()
}

/// Installs `files` (from an installer's payload, with `install.txt`
/// among them), with `uninstaller` as `uninstall.exe`, and gives what was
/// done, step by step.
///
/// # Errors
///
/// [`PackageErrorKind::Install`](crate::PackageErrorKind::Install) when
/// the application is running, or a step fails.
pub fn install(
  files: Vec<(String, Vec<u8>)>,
  uninstaller: &[u8],
) -> Result<Vec<Step>, PackageError> {
  install_steps(files, uninstaller).map_err(PackageError::install)
}

fn install_steps(
  files: Vec<(String, Vec<u8>)>,
  uninstaller: &[u8],
) -> Result<Vec<Step>, String> {
  let mut files = files;
  let at = files
    .iter()
    .position(|(p, _)| p == "install.txt")
    .ok_or("the installer holds no install.txt")?;
  let (_, text) = files.remove(at);
  let mut app = Installed::from_text(&String::from_utf8_lossy(&text));
  let folder = app
    .folder()
    .ok_or("there is no LOCALAPPDATA folder")?;
  let exe = folder.join(&app.program);
  if in_use(&exe) {
    return Err(format!(
      "{} is running. Close it, then install again.",
      app.name
    ));
  }
  let mut done = Vec::new();
  // An older version's own keys go first, so nothing of it is left.
  if let Ok(old) = std::fs::read_to_string(folder.join("install.txt")) {
    let old = Installed::from_text(&old);
    for key in old.keys() {
      let _ = win::delete_user_key(&key);
    }
    app.owned = old.owned;
    done.push(Step::Replaced { version: old.version });
  }
  std::fs::create_dir_all(&folder)
    .map_err(|e| format!("{}: {e}", folder.display()))?;
  let mut size = 0;
  for (path, data) in &files {
    let to = folder.join(path);
    if let Some(dir) = to.parent() {
      std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&to, data).map_err(|e| format!("{}: {e}", to.display()))?;
    size += data.len();
  }
  std::fs::write(folder.join("uninstall.exe"), uninstaller)
    .map_err(|e| e.to_string())?;
  done.push(Step::Files {
    count: files.len() + 2,
    folder: folder.clone(),
  });

  let exe_text = exe.display().to_string();
  let set =
    |path: &str, name: Option<&str>, value: &str| -> Result<(), String> {
      win::set_user_string(path, name, value).map_err(|e| e.to_string())
    };
  set(
    &format!(r"Software\Classes\AppUserModelId\{}", app.id),
    Some("DisplayName"),
    &app.name,
  )?;
  set(
    &format!(r"Software\Classes\AppUserModelId\{}", app.id),
    Some("IconUri"),
    &folder.join("app.ico").display().to_string(),
  )?;
  set(
    &format!(r"Software\Classes\CLSID\{}\LocalServer32", app.activator),
    None,
    &format!("\"{exe_text}\""),
  )?;
  win::make_shortcut(
    &app
      .shortcut()
      .ok_or("there is no APPDATA folder")?,
    &exe,
    &app.id,
    &app.activator,
  )
  .map_err(|e| e.to_string())?;
  done.push(Step::Shortcut);
  for (name, ext) in app.file_types.clone() {
    let prog = app.prog_id(&ext);
    set(&format!(r"Software\Classes\{prog}"), None, &name)?;
    set(
      &format!(r"Software\Classes\{prog}\DefaultIcon"),
      None,
      &folder
        .join(format!("{ext}.ico"))
        .display()
        .to_string(),
    )?;
    set(
      &format!(r"Software\Classes\{prog}\shell\open\command"),
      None,
      &format!("\"{exe_text}\" \"%1\""),
    )?;
    set(
      &format!(r"Software\Classes\.{ext}\OpenWithProgids"),
      Some(&prog),
      "",
    )?;
    // The extension's default is set only where nothing else set it.
    let key = format!(r"Software\Classes\.{ext}");
    match win::user_string(&key, None).filter(|d| !d.is_empty()) {
      None => {
        set(&key, None, &prog)?;
        if !app.owned.contains(&ext) {
          app.owned.push(ext.clone());
        }
      },
      Some(d) if d == prog => {},
      Some(other) => {
        done.push(Step::OpenWith { extension: ext.clone(), other })
      },
    }
    done.push(Step::FileType { extension: ext, name });
  }
  std::fs::write(folder.join("install.txt"), app.to_text())
    .map_err(|e| e.to_string())?;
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
  // These only tidy the entry in Installed apps.
  let _ = win::set_user_number(&uninstall, "NoModify", 1);
  let _ = win::set_user_number(&uninstall, "NoRepair", 1);
  let _ =
    win::set_user_number(&uninstall, "EstimatedSize", (size / 1024) as u32);
  done.push(Step::Listed);
  Ok(done)
}

/// Takes away what `install` did for the application in `folder`: its
/// keys, its shortcut, the file types' defaults it set, and every file but
/// `keep`, the uninstaller that is running, which goes with the folder
/// once it has ended. Gives what could not be taken away.
///
/// # Errors
///
/// [`PackageErrorKind::Install`](crate::PackageErrorKind::Install) when
/// nothing is installed there, or the application is running.
pub fn uninstall(
  folder: &Path,
  keep: Option<&Path>,
) -> Result<Vec<String>, PackageError> {
  uninstall_steps(folder, keep).map_err(PackageError::install)
}

fn uninstall_steps(
  folder: &Path,
  keep: Option<&Path>,
) -> Result<Vec<String>, String> {
  let text =
    std::fs::read_to_string(folder.join("install.txt")).map_err(|e| {
      format!("nothing is installed in {}: {e}", folder.display())
    })?;
  let app = Installed::from_text(&text);
  if in_use(&folder.join(&app.program)) {
    return Err(format!(
      "{} is running. Close it, then uninstall again.",
      app.name
    ));
  }
  let mut left = Vec::new();
  for key in app.keys() {
    if win::delete_user_key(&key).is_err() {
      left.push(format!(r"HKCU\{key}"));
    }
  }
  for (_, ext) in &app.file_types {
    let key = format!(r"Software\Classes\.{ext}");
    let _ = win::delete_user_value(
      &format!(r"{key}\OpenWithProgids"),
      Some(&app.prog_id(ext)),
    );
    if app.owned.contains(ext)
      && win::user_string(&key, None).as_deref()
        == Some(app.prog_id(ext).as_str())
    {
      let _ = win::delete_user_value(&key, None);
    }
  }
  if let Some(link) = app.shortcut()
    && link.exists()
    && std::fs::remove_file(&link).is_err()
  {
    left.push(link.display().to_string());
  }
  win::file_types_changed();
  let keep = keep.and_then(|k| k.canonicalize().ok());
  for entry in std::fs::read_dir(folder)
    .map_err(|e| e.to_string())?
    .flatten()
  {
    let path = entry.path();
    if keep
      .as_ref()
      .is_some_and(|k| path.canonicalize().ok().as_ref() == Some(k))
    {
      continue;
    }
    let gone = if path.is_dir() {
      std::fs::remove_dir_all(&path)
    } else {
      std::fs::remove_file(&path)
    };
    if gone.is_err() {
      left.push(path.display().to_string());
    }
  }
  if keep.is_some() {
    remove_after_exit(folder);
  } else if std::fs::remove_dir(folder).is_err() {
    left.push(folder.display().to_string());
  }
  Ok(left)
}

/// Removes `folder` a moment after this program ends, through `cmd`, as a
/// running program cannot delete its own file.
fn remove_after_exit(folder: &Path) {
  #[cfg(windows)]
  {
    use std::os::windows::process::CommandExt;
    /// `CREATE_NO_WINDOW`: no console flashes up.
    const NO_WINDOW: u32 = 0x0800_0000;
    let quoted = format!("\"{}\"", folder.display());
    let _ = std::process::Command::new("cmd")
      .raw_arg(format!(
        "/C ping -n 3 127.0.0.1 >NUL & rmdir /S /Q {quoted}"
      ))
      .creation_flags(NO_WINDOW)
      .spawn();
  }
  #[cfg(not(windows))]
  let _ = folder;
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
      owned: vec!["board".into()],
    };
    assert_eq!(Installed::from_text(&i.to_text()), i);
    let keys = i.keys();
    assert!(keys.contains(&r"Software\Classes\a.b.board".to_owned()));
    assert!(
      keys
        .iter()
        .all(|k| !k.ends_with(".board") || k.contains("a.b")),
      "{keys:?}"
    );
  }
}
