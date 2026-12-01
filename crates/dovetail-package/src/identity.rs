//! An application's identity, from `[package.metadata.dovetail]` in its
//! `Cargo.toml` (M27, D0035), read through `cargo metadata` so workspaces
//! and inherited fields work.
//!
//! ```toml
//! [package.metadata.dovetail]
//! name = "Board Editor"              # shown to people
//! id = "com.example.board-editor"    # reverse-domain, never changed
//! publisher = "Example Ltd"
//! icon = "icon.svg"                  # an SVG, or a PNG of 512 × 512 or more
//! description = "Boards of parts"    # optional
//! version = "1.2.0"                  # optional: the package's otherwise
//!
//! [[package.metadata.dovetail.file-types]]
//! name = "Board"
//! extensions = ["board"]
//! mime = "application/x-board"
//! role = "editor"                    # or "viewer"
//! ```

use std::path::{Path, PathBuf};

use crate::json::{self, Json};

/// A kind of file the application opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileType {
  /// Its name, such as "Board".
  pub name: String,
  /// Its extensions, without the dot.
  pub extensions: Vec<String>,
  /// Its MIME type.
  pub mime: String,
  /// `editor` when the application is its main editor, or `viewer`.
  pub role: String,
}

/// An application's identity, as packaging needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
  /// The Cargo package.
  pub package: String,
  /// The program's file name, without `.exe`.
  pub program: String,
  /// The name people see.
  pub name: String,
  /// The reverse-domain id.
  pub id: String,
  /// Who publishes it.
  pub publisher: String,
  /// Its version.
  pub version: String,
  /// One line about it.
  pub description: String,
  /// The icon's file, or `None` for Dovetail's own.
  pub icon: Option<PathBuf>,
  /// The kinds of file it opens.
  pub file_types: Vec<FileType>,
  /// The package's folder.
  pub folder: PathBuf,
}

impl Identity {
  /// The toast activator's COM class on Windows: a GUID made from the id,
  /// so every version of the application keeps it.
  pub fn activator(&self) -> String {
    let hash = |seed: u64| {
      self.id.bytes().fold(seed, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3)
      })
    };
    let (a, b) = (hash(0xCBF2_9CE4_8422_2325), hash(0x6C62_272E_07BB_0142));
    // A version 5 (named) GUID's variant and version bits.
    let b = (b & !0xC000_0000_0000_0000) | 0x8000_0000_0000_0000;
    let a = (a & !0xF000) | 0x5000;
    format!(
      "{{{:08X}-{:04X}-{:04X}-{:04X}-{:012X}}}",
      a >> 32,
      (a >> 16) & 0xFFFF,
      a & 0xFFFF,
      b >> 48,
      b & 0xFFFF_FFFF_FFFF
    )
  }

  /// The version as four numbers, for Windows.
  pub fn version_numbers(&self) -> [u16; 4] {
    let mut n = [0u16; 4];
    for (i, part) in self
      .version
      .split(['.', '-', '+'])
      .take(4)
      .enumerate()
    {
      n[i] = part.parse().unwrap_or(0);
    }
    n
  }
}

const SECTION: &str = "[package.metadata.dovetail]";

fn text(
  meta: &Json,
  key: &str,
  what: &str,
) -> Result<String, String> {
  match meta.get(key) {
    Some(Json::Text(t)) if !t.trim().is_empty() => Ok(t.clone()),
    Some(Json::Text(_)) => {
      Err(format!("{SECTION}'s `{key}` is empty: give {what}"))
    },
    Some(_) => Err(format!("{SECTION}'s `{key}` must be text: give {what}")),
    None => Err(format!(
      "{SECTION} has no `{key}`: add {key} = \"...\", {what}"
    )),
  }
}

/// Checks an id: reverse-domain, of letters, digits, `-` and `.`.
pub fn check_id(id: &str) -> Result<(), String> {
  let parts: Vec<&str> = id.split('.').collect();
  if parts.len() < 2
    || parts.iter().any(|p| p.is_empty())
    || !id
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
  {
    return Err(format!(
      "{SECTION}'s `id` should be reverse-domain, of letters, digits, `-` and `.`, \
       such as \"com.example.board-editor\", not {id:?}"
    ));
  }
  Ok(())
}

/// Reads one package's identity from `cargo metadata`'s output.
///
/// # Errors
///
/// When the identity is missing or wrong: the message names the key.
pub fn from_metadata(p: &Json) -> Result<Identity, String> {
  let package = p
    .get("name")
    .and_then(Json::text)
    .unwrap_or_default()
    .to_owned();
  let manifest = PathBuf::from(
    p.get("manifest_path")
      .and_then(Json::text)
      .unwrap_or_default(),
  );
  let folder = manifest
    .parent()
    .unwrap_or(Path::new("."))
    .to_owned();
  let bins: Vec<&str> = p
    .get("targets")
    .map(Json::items)
    .unwrap_or_default()
    .iter()
    .filter(|t| {
      t.get("kind")
        .map(Json::items)
        .unwrap_or_default()
        .iter()
        .any(|k| k.text() == Some("bin"))
    })
    .filter_map(|t| t.get("name").and_then(Json::text))
    .collect();
  let program = bins
    .iter()
    .find(|b| **b == package)
    .or(bins.first())
    .ok_or_else(|| {
      format!("the package `{package}` has no program to package")
    })?
    .to_string();
  let d = p
    .get("metadata")
    .and_then(|m| m.get("dovetail"))
    .ok_or_else(|| {
      format!(
        "`{package}` has no {SECTION} in {}: add one with name, id, publisher and icon",
        manifest.display()
      )
    })?;
  let id = text(d, "id", "a reverse-domain id such as \"com.example.app\"")?;
  check_id(&id)?;
  let icon = match d.get("icon") {
    None => None,
    Some(_) => {
      let path = folder.join(text(d, "icon", "an SVG or PNG file")?);
      if !path.is_file() {
        return Err(format!(
          "{SECTION}'s `icon` is not a file: {}",
          path.display()
        ));
      }
      Some(path)
    },
  };
  let mut file_types = Vec::new();
  for (n, t) in d
    .get("file-types")
    .map(Json::items)
    .unwrap_or_default()
    .iter()
    .enumerate()
  {
    let what = |key: &str| format!("file type {}'s `{key}`", n + 1);
    let extensions: Vec<String> = t
      .get("extensions")
      .map(Json::items)
      .unwrap_or_default()
      .iter()
      .filter_map(Json::text)
      .map(|e| e.trim_start_matches('.').to_owned())
      .collect();
    if extensions.is_empty() {
      return Err(format!(
        "{SECTION}'s {} must list at least one extension",
        what("extensions")
      ));
    }
    let role = t
      .get("role")
      .and_then(Json::text)
      .unwrap_or("editor")
      .to_owned();
    if role != "editor" && role != "viewer" {
      return Err(format!(
        "{SECTION}'s {} must be \"editor\" or \"viewer\"",
        what("role")
      ));
    }
    let mime = text(t, "mime", "a MIME type such as \"application/x-board\"")?;
    if !mime.contains('/') {
      return Err(format!(
        "{SECTION}'s {} should be like \"application/x-board\"",
        what("mime")
      ));
    }
    file_types.push(FileType {
      name: text(t, "name", "the type's name")?,
      extensions,
      mime,
      role,
    });
  }
  Ok(Identity {
    package,
    program,
    name: text(d, "name", "the name people see")?,
    id,
    publisher: text(d, "publisher", "who publishes it")?,
    version: d
      .get("version")
      .and_then(Json::text)
      .or_else(|| p.get("version").and_then(Json::text))
      .unwrap_or("0.0.0")
      .to_owned(),
    description: d
      .get("description")
      .and_then(Json::text)
      .unwrap_or("")
      .to_owned(),
    icon,
    file_types,
    folder,
  })
}

/// Reads the identity of the package whose folder is `project`, or of
/// `package` when given, through `cargo metadata`.
///
/// # Errors
///
/// When Cargo fails, there is no such package, or its identity is missing
/// or wrong.
pub fn read(
  project: &Path,
  package: Option<&str>,
) -> Result<Identity, String> {
  let out = std::process::Command::new(
    std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()),
  )
  .args([
    "metadata",
    "--format-version",
    "1",
    "--no-deps",
  ])
  .current_dir(project)
  .output()
  .map_err(|e| format!("cannot run cargo metadata: {e}"))?;
  if !out.status.success() {
    return Err(String::from_utf8_lossy(&out.stderr).into_owned());
  }
  let meta = json::parse(&String::from_utf8_lossy(&out.stdout))?;
  let packages = meta
    .get("packages")
    .map(Json::items)
    .unwrap_or_default();
  let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
    (Ok(a), Ok(b)) => a == b,
    _ => a == b,
  };
  let p = packages
    .iter()
    .find(|p| match package {
      Some(name) => p.get("name").and_then(Json::text) == Some(name),
      None => p
        .get("manifest_path")
        .and_then(Json::text)
        .and_then(|m| Path::new(m).parent())
        .is_some_and(|dir| same(dir, project)),
    })
    .ok_or_else(|| match package {
      Some(name) => format!("there is no package `{name}`"),
      None => format!("no package has its Cargo.toml in {}", project.display()),
    })?;
  from_metadata(p)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn package(dovetail: &str) -> Json {
    json::parse(&format!(
      r#"{{"name": "board", "version": "1.2.0", "manifest_path": "/p/board/Cargo.toml",
          "targets": [{{"kind": ["bin"], "name": "board"}}],
          "metadata": {{"dovetail": {dovetail}}}}}"#
    ))
    .unwrap()
  }

  #[test]
  fn an_identity_is_read_with_the_package_filling_in() {
    let i = from_metadata(&package(
      r#"{"name": "Board Editor", "id": "com.example.board", "publisher": "Ex",
          "file-types": [{"name": "Board", "extensions": [".board"], "mime": "application/x-board"}]}"#,
    ))
    .unwrap();
    assert_eq!((i.program.as_str(), i.version.as_str()), ("board", "1.2.0"));
    assert_eq!(i.file_types[0].extensions, ["board"]);
    assert_eq!(i.file_types[0].role, "editor");
    assert_eq!(i.icon, None);
    let a = i.activator();
    assert_eq!((a.len(), &a[15..16]), (38, "5"));
    assert_eq!(a, i.activator());
    assert_eq!(i.version_numbers(), [1, 2, 0, 0]);
  }

  #[test]
  fn mistakes_are_named() {
    let err = |d: &str| from_metadata(&package(d)).unwrap_err();
    assert!(err(r#"{"id": "a.b", "publisher": "P"}"#).contains("no `name`"));
    assert!(
      err(r#"{"name": "N", "id": "board", "publisher": "P"}"#)
        .contains("reverse-domain")
    );
    assert!(
      err(r#"{"name": "N", "id": "a.b", "publisher": 3}"#)
        .contains("must be text")
    );
    assert!(
      err(
        r#"{"name": "N", "id": "a.b", "publisher": "P", "icon": "missing.svg"}"#
      )
      .contains("not a file")
    );
    assert!(
      err(r#"{"name": "N", "id": "a.b", "publisher": "P", "file-types": [{"name": "B", "extensions": [], "mime": "a/b"}]}"#)
        .contains("at least one extension")
    );
    assert!(
      err(r#"{"name": "N", "id": "a.b", "publisher": "P", "file-types": [{"name": "B", "extensions": ["b"], "mime": "a/b", "role": "owner"}]}"#)
        .contains("\"editor\" or \"viewer\"")
    );
    let none = json::parse(r#"{"name": "x", "manifest_path": "/x/Cargo.toml", "targets": [{"kind": ["bin"], "name": "x"}]}"#).unwrap();
    assert!(
      from_metadata(&none)
        .unwrap_err()
        .contains("has no [package.metadata.dovetail]")
    );
  }
}
