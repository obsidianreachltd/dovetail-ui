//! The system tools packaging runs (M27, D0035): `codesign`, `hdiutil`
//! and `notarytool` on macOS, `appimagetool` on Linux, and the archive's
//! scripts, checked in a temporary home.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs `c`, giving its output, or what went wrong.
pub fn run(c: &mut Command) -> Result<String, String> {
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

/// Runs `hdiutil` with `args`, trying again a few times when it answers
/// that it is busy, as it sometimes does just after a disk image is made
/// or closed, notably on CI's Macs.
pub fn hdiutil(args: &[&std::ffi::OsStr]) -> Result<String, String> {
  const BUSY: [&str; 2] = [
    "Resource temporarily unavailable",
    "Resource busy",
  ];
  let mut wait = std::time::Duration::from_millis(500);
  let mut tries = 1;
  loop {
    let result = run(Command::new("hdiutil").args(args));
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
pub fn has(tool: &str) -> bool {
  Command::new(if cfg!(windows) { "where" } else { "which" })
    .arg(tool)
    .output()
    .is_ok_and(|o| o.status.success())
}

/// Makes `path` a program others can run, on Unix.
pub fn executable(path: &Path) -> Result<(), String> {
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
pub fn finish_mac(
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
    run(sign.arg(app))?;
    done.push(match &identity {
      Some(_) => "signed with the developer's identity".to_owned(),
      None => "signed ad hoc (DOVETAIL_SIGN_IDENTITY is not set)".to_owned(),
    });
    run(
      Command::new("codesign")
        .args(["--verify", "--strict", "--verbose=2"])
        .arg(app),
    )?;
    done.push("codesign --verify --strict passed".into());
  } else {
    done.push(
      "not signed (--no-sign): it runs only on the Mac that built it".into(),
    );
  }
  let link = staging.join("Applications");
  if !link.exists() {
    #[cfg(unix)]
    std::os::unix::fs::symlink("/Applications", &link)
      .map_err(|e| e.to_string())?;
  }
  let _ = std::fs::remove_file(dmg);
  hdiutil(&[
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
      run(Command::new("xcrun")
        .args(["notarytool", "submit"])
        .arg(dmg)
        .args(["--keychain-profile", &profile, "--wait"]))?;
      run(Command::new("xcrun").args(["stapler", "staple"]).arg(dmg))?;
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
pub fn app_dir(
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

/// Installs the unpacked archive in `unpacked` into a temporary home with
/// its script, checks what it put there, and takes it away again with the
/// other script. Gives what was found.
pub fn check_linux_install(
  unpacked: &Path,
  home: &Path,
  id: &str,
  program: &str,
) -> Result<Vec<String>, String> {
  let _ = std::fs::remove_dir_all(home);
  std::fs::create_dir_all(home).map_err(|e| e.to_string())?;
  let data = home.join(".local/share");
  let in_home = |c: &mut Command| {
    c.env("HOME", home).env_remove("XDG_DATA_HOME");
  };
  let mut install = Command::new("sh");
  install.arg(unpacked.join("install.sh"));
  in_home(&mut install);
  let said = run(&mut install)?;
  let mut found = vec![said.lines().last().unwrap_or("").to_owned()];
  for path in [
    data.join(id).join(program),
    data.join(format!("applications/{id}.desktop")),
    data.join(format!("mime/packages/{id}.xml")),
    data.join(format!("icons/hicolor/256x256/apps/{id}.png")),
    home.join(".local/bin").join(program),
  ] {
    found.push(format!(
      "{}: {}",
      path.strip_prefix(home).unwrap_or(&path).display(),
      if path.exists() { "there" } else { "MISSING" }
    ));
  }
  if has("desktop-file-validate") {
    let desktop = data.join(format!("applications/{id}.desktop"));
    found.push(
      match run(Command::new("desktop-file-validate").arg(&desktop)) {
        Ok(o) if o.trim().is_empty() => {
          "desktop-file-validate: no problems".into()
        },
        Ok(o) => format!("desktop-file-validate: {}", o.trim()),
        Err(e) => format!(
          "desktop-file-validate: {}",
          e.lines().skip(1).collect::<Vec<_>>().join(" ")
        ),
      },
    );
  } else {
    found.push("desktop-file-validate is not installed".into());
  }
  if has("xdg-mime") {
    let mut q = Command::new("xdg-mime");
    q.args([
      "query",
      "default",
      "application/x-dovetail-board",
    ]);
    in_home(&mut q);
    found.push(format!(
      "xdg-mime's default for boards: {}",
      run(&mut q)
        .map(|o| o.trim().to_owned())
        .unwrap_or_else(|_| "none".into())
    ));
  }
  let mut uninstall = Command::new("sh");
  uninstall.arg(unpacked.join("uninstall.sh"));
  in_home(&mut uninstall);
  run(&mut uninstall)?;
  let left: Vec<String> = [
    data.join(id),
    data.join(format!("applications/{id}.desktop")),
    data.join(format!("mime/packages/{id}.xml")),
    home.join(".local/bin").join(program),
  ]
  .iter()
  .filter(|p| p.exists() || p.is_symlink())
  .map(|p| p.display().to_string())
  .collect();
  found.push(if left.is_empty() {
    "uninstall.sh took everything away".into()
  } else {
    format!("uninstall.sh LEFT {left:?}")
  });
  Ok(found)
}
