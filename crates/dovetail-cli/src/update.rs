//! `dovetail update`: installs the latest release, or a given one, over
//! this command (M31, D0039).
//!
//! It runs the release's install script, so updating and installing again
//! are the same. It reaches the network through the system's `curl` (and
//! PowerShell on Windows), so the command needs no HTTP library.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::release;

/// What `dovetail update` was asked to do.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
  /// Only say whether there is a newer release.
  pub check: bool,
  /// The version to install, such as `0.2.0`, instead of the latest.
  pub version: Option<String>,
}

/// The address of the release `tag`'s file `name`, or the latest's.
fn download(
  tag: Option<&str>,
  name: &str,
) -> String {
  match tag {
    Some(tag) => {
      format!("{}/releases/download/{tag}/{name}", release::REPOSITORY)
    },
    None => format!("{}/releases/latest/download/{name}", release::REPOSITORY),
  }
}

/// The tag in the address that `releases/latest` sends to, such as
/// `.../releases/tag/v0.2.0`.
fn tag_from_address(address: &str) -> Option<String> {
  let tag = address
    .trim()
    .trim_end_matches('/')
    .rsplit('/')
    .next()?;
  release::parse_version(tag).map(|_| tag.to_owned())
}

/// The latest release's tag, from where GitHub sends `releases/latest`.
fn latest_tag() -> Result<String, String> {
  let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
  let out = Command::new("curl")
    .args(["-fsSIL", "-o", null, "-w", "%{url_effective}"])
    .arg(format!("{}/releases/latest", release::REPOSITORY))
    .output()
    .map_err(|e| {
      format!("cannot run `curl` ({e}); install it, or run the install line from the README again")
    })?;
  if !out.status.success() {
    return Err(format!(
      "cannot reach {}: {}",
      release::REPOSITORY,
      String::from_utf8_lossy(&out.stderr).trim()
    ));
  }
  let address = String::from_utf8_lossy(&out.stdout);
  tag_from_address(&address)
    .ok_or_else(|| format!("there is no release yet (GitHub sent {address})"))
}

/// Where this command is installed: the folder above its `bin` folder,
/// which the install scripts call `DOVETAIL_HOME`.
fn install_home() -> Option<PathBuf> {
  let exe = std::env::current_exe().ok()?;
  let bin = exe.parent()?;
  (bin.file_name()? == "bin").then(|| bin.parent().map(Path::to_owned))?
}

/// What `--check` says about `other`, the release asked for when `asked`,
/// or else the latest, beside `current`, this command's release.
fn check_message(
  current: &str,
  other: &str,
  asked: bool,
) -> String {
  use std::cmp::Ordering;

  let order =
    release::parse_version(other).cmp(&release::parse_version(current));
  let install = if asked {
    format!("dovetail update {}", other.trim_start_matches('v'))
  } else {
    "dovetail update".to_owned()
  };
  match (order, asked) {
    (Ordering::Greater, _) => format!(
      "{other} is available; this is {current}. Run `{install}` to install it."
    ),
    (Ordering::Equal, true) => format!("This is {current} already."),
    (Ordering::Less, true) => format!(
      "{other} is older than this, {current}. Run `{install}` to go back to it."
    ),
    (_, false) => format!("This is the latest release, {current}."),
  }
}

pub fn run(options: &Options) -> Result<(), String> {
  let Some(current) = release::tag() else {
    return Err(
      "this `dovetail` was built from source, so it does not update itself. Pull the latest changes and run `cargo install --path crates/dovetail-cli` again"
        .into(),
    );
  };
  let wanted = match &options.version {
    Some(version) => {
      if release::parse_version(version).is_none() {
        return Err(format!(
          "`{version}` is not a version; give one such as 0.2.0"
        ));
      }
      Some(format!("v{}", version.trim_start_matches('v')))
    },
    None => None,
  };
  let latest = match &wanted {
    Some(_) => None,
    None => Some(latest_tag()?),
  };
  if options.check {
    // The release asked for, or else the latest (B0019).
    let other = wanted
      .as_deref()
      .or(latest.as_deref())
      .unwrap_or_default();
    println!("{}", check_message(current, other, wanted.is_some()));
    return Ok(());
  }
  if let Some(latest) = &latest
    && release::parse_version(latest) <= release::parse_version(current)
  {
    println!("This is the latest release, {current}.");
    return Ok(());
  }
  let tag = wanted.as_deref().or(latest.as_deref());
  println!(
    "Installing dovetail {} over {current}...",
    tag.unwrap_or("latest")
  );
  let mut script = if cfg!(windows) {
    let mut c = Command::new("powershell");
    c.args([
      "-NoProfile",
      "-ExecutionPolicy",
      "Bypass",
      "-Command",
      &format!("irm {} | iex", download(tag, "install.ps1")),
    ]);
    c
  } else {
    let mut c = Command::new("sh");
    c.args([
      "-c",
      &format!("curl -fsSL {} | sh", download(tag, "install.sh")),
    ]);
    c
  };
  if let Some(tag) = tag {
    script.env("DOVETAIL_VERSION", tag);
  }
  if let Some(home) = install_home() {
    script.env("DOVETAIL_HOME", home);
  }
  // The folder is on the PATH already.
  script.env("DOVETAIL_NO_MODIFY_PATH", "1");
  let status = script
    .status()
    .map_err(|e| format!("cannot run the install script: {e}"))?;
  if !status.success() {
    return Err("the install script failed; see its message above".into());
  }
  println!(
    "Projects keep the Dovetail version they name in their Cargo.toml. Change it there to use the new one."
  );
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_latest_tag_comes_from_the_address() {
    assert_eq!(
      tag_from_address(
        "https://github.com/obsidianreachltd/dovetail-ui/releases/tag/v0.2.0\n"
      ),
      Some("v0.2.0".into())
    );
    // With no release, GitHub sends the releases page itself.
    assert_eq!(
      tag_from_address(
        "https://github.com/obsidianreachltd/dovetail-ui/releases"
      ),
      None
    );
  }

  #[test]
  fn scripts_come_from_the_release() {
    assert_eq!(
      download(Some("v0.2.0"), "install.sh"),
      format!(
        "{}/releases/download/v0.2.0/install.sh",
        release::REPOSITORY
      )
    );
    assert_eq!(
      download(None, "install.ps1"),
      format!(
        "{}/releases/latest/download/install.ps1",
        release::REPOSITORY
      )
    );
  }

  #[test]
  fn a_check_compares_the_release_asked_for_with_this_one() {
    // B0019: a version given with `--check` was never compared.
    assert_eq!(
      check_message("v0.1.0", "v0.2.0", true),
      "v0.2.0 is available; this is v0.1.0. Run `dovetail update 0.2.0` to install it."
    );
    assert_eq!(
      check_message("v0.2.0", "v0.1.0", true),
      "v0.1.0 is older than this, v0.2.0. Run `dovetail update 0.1.0` to go back to it."
    );
    assert_eq!(
      check_message("v0.2.0", "v0.2.0", true),
      "This is v0.2.0 already."
    );
  }

  #[test]
  fn a_check_without_a_version_compares_the_latest() {
    assert_eq!(
      check_message("v0.1.0", "v0.2.0", false),
      "v0.2.0 is available; this is v0.1.0. Run `dovetail update` to install it."
    );
    assert_eq!(
      check_message("v0.2.0", "v0.2.0", false),
      "This is the latest release, v0.2.0."
    );
  }

  #[test]
  fn a_build_from_source_does_not_update_itself() {
    if release::tag().is_none() {
      let error = run(&Options::default()).unwrap_err();
      assert!(error.contains("built from source"), "{error}");
    }
  }
}
