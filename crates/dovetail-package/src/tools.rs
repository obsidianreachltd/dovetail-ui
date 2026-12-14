//! The system tools packaging runs (M27, D0035): `codesign`, `hdiutil`
//! and `notarytool` on macOS, `appimagetool` on Linux, and the archive's
//! scripts, checked in a temporary home.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs `c`, giving its output, or what went wrong.
///
/// This asks Cargo for its version:
///
/// ```
/// use std::process::Command;
/// use dovetail_package::run_tool;
///
/// let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
/// let version = run_tool(Command::new(cargo).arg("--version"))?;
/// assert!(version.starts_with("cargo"));
/// # Ok::<(), dovetail_package::PackageError>(())
/// ```
///
/// # Errors
///
/// [`PackageErrorKind::Tool`](crate::PackageErrorKind::Tool), with the
/// command and its output, when it cannot start or does not succeed.
pub fn run(c: &mut Command) -> Result<String, crate::PackageError> {
  run_text(c).map_err(crate::PackageError::tool)
}

/// Runs `hdiutil` with `args`, trying again a few times when it answers
/// that it is busy, as it sometimes does just after a disk image is made
/// or closed, notably on CI's Macs.
///
/// # Errors
///
/// As [`run`], when it fails for a reason other than being busy, or is
/// still busy after six tries.
pub fn hdiutil(
  args: &[&std::ffi::OsStr]
) -> Result<String, crate::PackageError> {
  hdiutil_text(args).map_err(crate::PackageError::tool)
}

/// [`run`], with the message as text.
pub(crate) fn run_text(c: &mut Command) -> Result<String, String> {
  let out = c.output().map_err(|e| format!("{c:?}: {e}"))?;
  if out.status.success() {
    Ok(
      String::from_utf8_lossy(&out.stdout).into_owned()
        + &String::from_utf8_lossy(&out.stderr),
    )
  } else {
    Err(format!(
      "{c:?} failed:\n{}{}",
      String::from_utf8_lossy(&out.stdout),
      String::from_utf8_lossy(&out.stderr)
    ))
  }
}

/// [`hdiutil`], with the message as text.
pub(crate) fn hdiutil_text(
  args: &[&std::ffi::OsStr]
) -> Result<String, String> {
  const BUSY: [&str; 2] = [
    "Resource temporarily unavailable",
    "Resource busy",
  ];
  let mut wait = std::time::Duration::from_millis(500);
  let mut tries = 1;
  loop {
    let result = run_text(Command::new("hdiutil").args(args));
    match result {
      Err(e) if tries < 6 && BUSY.iter().any(|b| e.contains(b)) => {
        // real time: the system frees the image in its own time.
        std::thread::sleep(wait);
        wait *= 2;
        tries += 1;
      },
      other => return other,
    }
  }
}

/// Whether a command is on the path.
///
/// Packaging skips a step whose tool is missing:
///
/// ```
/// use dovetail_package::has_tool;
///
/// assert!(!has_tool("no-such-tool-for-dovetail"));
/// ```
pub fn has(tool: &str) -> bool {
  Command::new(if cfg!(windows) { "where" } else { "which" })
    .arg(tool)
    .output()
    .is_ok_and(|o| o.status.success())
}

/// Makes `path` a program others can run, on Unix.
///
/// # Errors
///
/// A message naming the file when its permissions cannot be changed.
pub(crate) fn executable(path: &Path) -> Result<(), String> {
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
      .map_err(|e| format!("{}: {e}", path.display()))?;
  }
  let _ = path;
  Ok(())
}

/// Signs the bundle, ad hoc or with the identity in
/// `DOVETAIL_SIGN_IDENTITY`, checks the signature, makes a disk image
/// holding it and a link to `/Applications`, and notarises the image when
/// `DOVETAIL_NOTARY_PROFILE` names a keychain profile of `notarytool`.
/// With `sign` false it is neither signed nor notarised.
/// Gives what was done, step by step.
///
/// # Errors
///
/// A message saying which step failed: signing, checking the signature, making
/// the disk image or notarising it.
pub(crate) fn finish_mac(
  staging: &Path,
  app: &Path,
  dmg: &Path,
  volume: &str,
  sign: bool,
) -> Result<Vec<String>, String> {
  let mut done = Vec::new();
  let identity = std::env::var("DOVETAIL_SIGN_IDENTITY")
    .ok()
    .filter(|_| sign);
  if sign {
    let mut sign = Command::new("codesign");
    sign.args(["--force", "--options", "runtime"]);
    match &identity {
      Some(who) => {
        sign.args(["--timestamp", "--sign", who]);
      },
      None => {
        sign.args(["--sign", "-"]);
      },
    }
    run_text(sign.arg(app))?;
    done.push(match &identity {
      Some(_) => "signed with the developer's identity".to_owned(),
      None => "signed ad hoc (DOVETAIL_SIGN_IDENTITY is not set)".to_owned(),
    });
    run_text(
      Command::new("codesign")
        .args(["--verify", "--strict", "--verbose=2"])
        .arg(app),
    )?;
    done.push("codesign --verify --strict passed".into());
  } else {
    done.push(
      "not signed (--no-sign): it runs only on the Mac that built it, and macOS refuses its notifications"
        .into(),
    );
  }
  let link = staging.join("Applications");
  if !link.exists() {
    #[cfg(unix)]
    std::os::unix::fs::symlink("/Applications", &link)
      .map_err(|e| e.to_string())?;
  }
  let _ = std::fs::remove_file(dmg);
  hdiutil_text(&[
    "create".as_ref(),
    "-volname".as_ref(),
    volume.as_ref(),
    "-srcfolder".as_ref(),
    staging.as_os_str(),
    "-ov".as_ref(),
    "-format".as_ref(),
    "UDZO".as_ref(),
    dmg.as_os_str(),
  ])?;
  let size = std::fs::metadata(dmg)
    .map(|m| m.len())
    .unwrap_or(0);
  done.push(format!("{}: {} KB", dmg.display(), size / 1024));
  match (std::env::var("DOVETAIL_NOTARY_PROFILE"), &identity) {
    (Ok(profile), Some(_)) => {
      run_text(Command::new("xcrun")
        .args(["notarytool", "submit"])
        .arg(dmg)
        .args(["--keychain-profile", &profile, "--wait"]))?;
      run_text(Command::new("xcrun").args(["stapler", "staple"]).arg(dmg))?;
      done.push("notarised and stapled".into());
    },
    _ => done.push(
      "not notarised (it needs DOVETAIL_SIGN_IDENTITY and DOVETAIL_NOTARY_PROFILE)".into(),
    ),
  }
  Ok(done)
}

/// An AppDir for `appimagetool`, from the archive's files: the program,
/// the `.desktop` file, the icon, the MIME types and `AppRun`.
///
/// # Errors
///
/// A message naming the file when one cannot be written.
pub(crate) fn app_dir(
  dir: &Path,
  id: &str,
  program: &str,
  files: &[(String, Vec<u8>)],
  icon_256: &[u8],
) -> Result<(), String> {
  let _ = std::fs::remove_dir_all(dir);
  let write = |path: PathBuf, data: &[u8]| -> Result<(), String> {
    std::fs::create_dir_all(path.parent().unwrap_or(dir))
      .map_err(|e| e.to_string())?;
    std::fs::write(&path, data).map_err(|e| format!("{}: {e}", path.display()))
  };
  for (path, data) in files {
    write(dir.join(path), data)?;
  }
  write(dir.join(format!("{id}.png")), icon_256)?;
  write(
    dir.join("AppRun"),
    format!(
      "#!/bin/sh\nhere=$(dirname \"$(readlink -f \"$0\")\")\nexec \"$here/usr/bin/{program}\" \"$@\"\n"
    )
    .as_bytes(),
  )?;
  executable(&dir.join("AppRun"))?;
  executable(&dir.join("usr/bin").join(program))
}
