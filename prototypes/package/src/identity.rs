//! An application's identity, from `[package.metadata.dovetail]` in its
//! `Cargo.toml` (M27 plan, step 3): read through `cargo metadata` for
//! packaging, and from the manifest's text at run time.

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

/// An application's identity.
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
  /// The icon's file.
  pub icon: PathBuf,
  /// The kinds of file it opens.
  pub file_types: Vec<FileType>,
}

impl Identity {
  /// The toast activator's COM class: a GUID made from the id, so each
  /// version of the application keeps it.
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

fn text(
  meta: &Json,
  key: &str,
) -> Result<String, String> {
  meta
    .get(key)
    .and_then(Json::text)
    .map(str::to_owned)
    .ok_or_else(|| {
      format!("[package.metadata.dovetail] has no `{key}`: give it as text")
    })
}

/// Reads the identity of `package` through `cargo metadata`, in the
/// workspace at `root`.
///
/// # Errors
///
/// When Cargo fails, there is no such package, or its identity is missing
/// or wrong. The message names the key.
pub fn read(
  root: &Path,
  package: &str,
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
  .current_dir(root)
  .output()
  .map_err(|e| format!("cannot run cargo metadata: {e}"))?;
  if !out.status.success() {
    return Err(String::from_utf8_lossy(&out.stderr).into_owned());
  }
  let meta = json::parse(&String::from_utf8_lossy(&out.stdout))?;
  let p = meta
    .get("packages")
    .map(Json::items)
    .unwrap_or_default()
    .iter()
    .find(|p| p.get("name").and_then(Json::text) == Some(package))
    .ok_or_else(|| format!("no package `{package}`"))?;
  let manifest = PathBuf::from(
    p.get("manifest_path")
      .and_then(Json::text)
      .unwrap_or_default(),
  );
  let dir = manifest
    .parent()
    .unwrap_or(Path::new("."))
    .to_owned();
  let program = p
    .get("targets")
    .map(Json::items)
    .unwrap_or_default()
    .iter()
    .find(|t| {
      t.get("kind")
        .map(Json::items)
        .unwrap_or_default()
        .iter()
        .any(|k| k.text() == Some("bin"))
    })
    .and_then(|t| t.get("name").and_then(Json::text))
    .ok_or("the package has no program")?
    .to_owned();
  let d = p
    .get("metadata")
    .and_then(|m| m.get("dovetail"))
    .ok_or("the package has no [package.metadata.dovetail]")?;
  let mut file_types = Vec::new();
  for t in d
    .get("file-types")
    .map(Json::items)
    .unwrap_or_default()
  {
    file_types.push(FileType {
      name: text(t, "name")?,
      extensions: t
        .get("extensions")
        .map(Json::items)
        .unwrap_or_default()
        .iter()
        .filter_map(Json::text)
        .map(|e| e.trim_start_matches('.').to_owned())
        .collect(),
      mime: text(t, "mime")?,
      role: t
        .get("role")
        .and_then(Json::text)
        .unwrap_or("editor")
        .to_owned(),
    });
  }
  let id = text(d, "id")?;
  if !id.contains('.') || id.contains(char::is_whitespace) {
    return Err(format!("`id` should be like com.example.app, not {id:?}"));
  }
  Ok(Identity {
    package: package.to_owned(),
    program,
    name: text(d, "name")?,
    id,
    publisher: text(d, "publisher")?,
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
    icon: dir.join(text(d, "icon")?),
    file_types,
  })
}

/// Reads the name and id from a manifest's text, as a program would at
/// run time from `include_str!` of its own `Cargo.toml`: only plain
/// `key = "text"` lines in `[package.metadata.dovetail]`.
pub fn name_and_id(manifest: &str) -> Option<(String, String)> {
  let mut inside = false;
  let (mut name, mut id) = (None, None);
  for line in manifest.lines() {
    let line = line.trim();
    if line.starts_with('[') {
      inside = line == "[package.metadata.dovetail]";
      continue;
    }
    if !inside {
      continue;
    }
    if let Some((k, v)) = line.split_once('=') {
      let v = v.trim().trim_matches('"').to_owned();
      match k.trim() {
        "name" => name = Some(v),
        "id" => id = Some(v),
        _ => {},
      }
    }
  }
  Some((name?, id?))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_activator_is_a_fixed_guid() {
    let i = Identity {
      package: "p".into(),
      program: "p".into(),
      name: "P".into(),
      id: "com.example.p".into(),
      publisher: "E".into(),
      version: "1.2.3".into(),
      description: String::new(),
      icon: PathBuf::new(),
      file_types: Vec::new(),
    };
    let a = i.activator();
    assert_eq!(a, i.activator());
    assert_eq!(a.len(), 38);
    assert_eq!(&a[15..16], "5");
    assert_eq!(i.version_numbers(), [1, 2, 3, 0]);
  }

  #[test]
  fn the_name_and_id_are_read_from_the_manifest() {
    let toml = "[package]\nname = \"x\"\n\n[package.metadata.dovetail]\nname = \"Board Editor\"\nid = \"a.b\"\n";
    assert_eq!(
      name_and_id(toml),
      Some(("Board Editor".into(), "a.b".into()))
    );
  }
}
