//! What this `dovetail` was built as: a release made by the release
//! workflow, or a build from a copy of the repository (M31, D0039).
//!
//! The release workflow sets two values while it builds the command:
//!
//! - `DOVETAIL_RELEASE`: the tag, such as `v0.1.0`;
//! - `DOVETAIL_RELEASE_SOURCE`: where new projects get the framework from,
//!   `git` (the repository at that tag) until the crates are published, and
//!   `crates-io` after.
//!
//! A build without them, such as `cargo install --path crates/dovetail-cli`,
//! is a build from a copy of the repository.

/// The repository, from the workspace's `repository`.
pub(crate) const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// This command's version, which is the framework's too.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where a released command's new projects get the framework from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Published {
  /// The repository at the release's tag, until the crates are published.
  Git,
  /// crates.io, from the first release (R01).
  CratesIo,
}

/// The tag this command was released as, or `None` for a build from a
/// copy of the repository.
pub(crate) fn tag() -> Option<&'static str> {
  option_env!("DOVETAIL_RELEASE").filter(|t| !t.is_empty())
}

/// Where new projects get the framework from, for a released command.
pub(crate) fn published() -> Option<Published> {
  tag()?;
  Some(
    match option_env!("DOVETAIL_RELEASE_SOURCE").unwrap_or("git") {
      "crates-io" => Published::CratesIo,
      _ => Published::Git,
    },
  )
}

/// What `dovetail --version` prints, such as
/// `dovetail 0.1.0 (v0.1.0, windows x86_64)`.
pub(crate) fn version_text() -> String {
  version_line(tag())
}

fn version_line(tag: Option<&str>) -> String {
  format!(
    "dovetail {VERSION} ({}, {} {})",
    tag.unwrap_or("built from source"),
    std::env::consts::OS,
    std::env::consts::ARCH,
  )
}

/// `v1.2.3` or `1.2.3` as numbers, or `None` if it is not three numbers.
pub(crate) fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
  let text = text.trim();
  let text = text.strip_prefix('v').unwrap_or(text);
  let mut parts = text.split('.').map(|p| p.parse::<u64>().ok());
  let version = (parts.next()??, parts.next()??, parts.next()??);
  parts.next().is_none().then_some(version)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_version_says_where_the_command_came_from() {
    let built = version_line(None);
    assert!(
      built.starts_with(&format!("dovetail {VERSION} (built from source, ")),
      "{built}"
    );
    let released = version_line(Some("v0.1.0"));
    assert!(
      released.starts_with(&format!("dovetail {VERSION} (v0.1.0, ")),
      "{released}"
    );
    assert!(released.contains(std::env::consts::ARCH));
  }

  #[test]
  fn versions_are_read_and_compared() {
    assert_eq!(parse_version("v0.1.0"), Some((0, 1, 0)));
    assert_eq!(parse_version("12.3.45\n"), Some((12, 3, 45)));
    assert!(parse_version("v0.10.0") > parse_version("v0.9.9"));
    assert_eq!(parse_version("v0.1"), None);
    assert_eq!(parse_version("v0.1.0.1"), None);
    assert_eq!(parse_version("v0.1.0-beta.1"), None);
    assert_eq!(parse_version("latest"), None);
  }
}
