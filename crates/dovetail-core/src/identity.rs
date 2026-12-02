//! The application's identity (M27, D0035): its name, id, publisher and
//! version, declared once in `[package.metadata.dovetail]` in its
//! `Cargo.toml`. Packaging reads the same section.
//!
//! [`identity!`](crate::identity!) reads it from the program's own
//! manifest, compiled in, so it is the same under `cargo run`,
//! `dovetail dev` and once installed. The desktop crate uses the id as the
//! application id on Windows and the window class on Linux, so the
//! system matches the program's windows with its shortcut or `.desktop`
//! file.

use std::sync::RwLock;

/// An application's identity.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identity {
  /// The name people see, such as "Board Editor".
  pub name: String,
  /// A reverse-domain id, such as `com.example.board-editor`. Empty when
  /// none is declared.
  pub id: String,
  /// Who publishes it.
  pub publisher: String,
  /// Its version.
  pub version: String,
}

impl Identity {
  /// The identity in a `Cargo.toml`'s text: `[package.metadata.dovetail]`'s
  /// `name`, `id`, `publisher` and `version`, each a plain quoted string.
  /// `package` and `version` stand in for those not given: the package's
  /// name and version, as Cargo gives them.
  pub fn from_manifest(
    manifest: &str,
    package: &str,
    version: &str,
  ) -> Identity {
    let mut identity = Identity {
      name: package.to_owned(),
      version: version.to_owned(),
      ..Identity::default()
    };
    let mut inside = false;
    for line in manifest.lines() {
      let line = line.trim();
      if line.starts_with('[') {
        inside = line == "[package.metadata.dovetail]";
        continue;
      }
      if !inside {
        continue;
      }
      let Some((key, value)) = line.split_once('=') else {
        continue;
      };
      let value = value.trim();
      // Only a quoted string, with nothing after it but a comment.
      let Some(rest) = value.strip_prefix('"') else {
        continue;
      };
      let Some(end) = rest.find('"') else {
        continue;
      };
      let value = rest[..end].replace("\\\\", "\\");
      match key.trim() {
        "name" => identity.name = value,
        "id" => identity.id = value,
        "publisher" => identity.publisher = value,
        "version" => identity.version = value,
        _ => {},
      }
    }
    identity
  }
}

static IDENTITY: RwLock<Option<Identity>> = RwLock::new(None);

/// Sets the application's identity, for the whole program. Call it at the
/// start of `main`, before opening windows:
/// `dovetail::set_identity(dovetail::identity!())`.
pub fn set_identity(identity: Identity) {
  if let Ok(mut i) = IDENTITY.write() {
    *i = Some(identity);
  }
}

/// The application's identity, once set.
pub fn identity() -> Option<Identity> {
  IDENTITY.read().ok().and_then(|i| i.clone())
}

/// The identity declared in the calling package's `Cargo.toml`, read from
/// its text compiled into the program.
#[macro_export]
macro_rules! identity {
  () => {
    $crate::Identity::from_manifest(
      include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")),
      env!("CARGO_PKG_NAME"),
      env!("CARGO_PKG_VERSION"),
    )
  };
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_section_is_read_and_the_package_fills_in() {
    let toml = "[package]\nname = \"board\"\n\n[package.metadata.dovetail]\nname = \"Board Editor\" # shown\nid = \"com.example.board\"\nicon = \"icon.svg\"\n\n[[package.metadata.dovetail.file-types]]\nname = \"Board\"\n";
    let i = Identity::from_manifest(toml, "board", "1.2.0");
    assert_eq!(i.name, "Board Editor");
    assert_eq!(i.id, "com.example.board");
    assert_eq!(i.version, "1.2.0");
    assert_eq!(i.publisher, "");
    let none =
      Identity::from_manifest("[package]\nname = \"x\"\n", "x", "0.1.0");
    assert_eq!((none.name.as_str(), none.id.as_str()), ("x", ""));
  }

  #[test]
  fn the_macro_reads_this_package() {
    let i = crate::identity!();
    assert_eq!(i.name, "dovetail-core");
    assert_eq!(i.version, env!("CARGO_PKG_VERSION"));
  }
}
