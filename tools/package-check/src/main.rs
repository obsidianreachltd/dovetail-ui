//! Checks a package that `dovetail build --package` made (M27): installs it
//! as a user would, checks what was installed, runs the installed copy's
//! `--self-test`, uninstalls it, and checks that nothing is left.
//!
//! ```sh
//! cd examples/documents && cargo run -p dovetail-cli -- build --package
//! cargo run -p package-check -- --project examples/documents
//! ```
//!
//! - Windows: the installer with `--quiet`; the files, shortcut, registry,
//!   Start menu id and version details; then `uninstall.exe`.
//! - macOS: the disk image, mounted; the signature, `Info.plist` and the
//!   processors; the self-test from inside the bundle.
//! - Linux: the `.tar.gz` installed with its script into a temporary home;
//!   the files and `.desktop` file; then its uninstall script.
//!
//! `--no-self-test` leaves the self-test out, where there is no display.
//! Each check prints PASS or FAIL; any FAIL makes the exit code 1.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, Instant};

use dovetail_package::{Identity, identity, tools};

struct Checks {
  failed: usize,
}

impl Checks {
  fn check(
    &mut self,
    what: &str,
    ok: bool,
  ) {
    println!("{}  {what}", if ok { "PASS" } else { "FAIL" });
    if !ok {
      self.failed += 1;
    }
  }
}

fn arg(
  args: &[String],
  name: &str,
) -> Option<String> {
  args
    .iter()
    .position(|a| a == name)
    .and_then(|i| args.get(i + 1))
    .cloned()
}

/// The newest file in `dir` whose name ends with `ending`.
fn newest(
  dir: &Path,
  ending: &str,
) -> Option<PathBuf> {
  std::fs::read_dir(dir)
    .ok()?
    .flatten()
    .map(|e| e.path())
    .filter(|p| p.to_string_lossy().ends_with(ending))
    .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

fn self_test(
  checks: &mut Checks,
  program: &Path,
  home: Option<&Path>,
) {
  let mut c = Command::new(program);
  c.arg("--self-test");
  if let Some(h) = home {
    c.env("HOME", h);
  }
  let r = tools::run(&mut c);
  let passes = r
    .as_ref()
    .map_or(0, |o| o.matches("PASS").count());
  checks.check(
    &format!("the installed copy's self-test ({passes} checks)"),
    r.is_ok() && passes > 0,
  );
  if let Err(e) = r {
    println!(
      "{}",
      e.lines()
        .rev()
        .take(8)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n")
    );
  }
}

fn windows(
  checks: &mut Checks,
  id: &Identity,
  out: &Path,
  run_self_test: bool,
) -> Result<(), String> {
  use dovetail_desktop::install::user_string;
  use dovetail_package::windows::Installed;
  let setup =
    newest(out, " setup.exe").ok_or("no installer in the package folder")?;
  let app = Installed::of(id);
  let folder = app.folder().ok_or("no LOCALAPPDATA")?;
  let exe = folder.join(&app.program);
  let shortcut = app.shortcut().ok_or("no APPDATA")?;
  let t = Instant::now();
  let ran = tools::run(Command::new(&setup).arg("--quiet"));
  checks.check(
    &format!("the installer ran quietly ({:.1?})", t.elapsed()),
    ran.is_ok(),
  );
  ran?;
  checks.check(
    "the program and the uninstaller are installed",
    exe.is_file() && folder.join("uninstall.exe").is_file(),
  );
  checks.check("the Start menu shortcut is made", shortcut.is_file());
  let classes = r"Software\Classes";
  checks.check(
    "the application id's name is registered",
    user_string(
      &format!(r"{classes}\AppUserModelId\{}", app.id),
      Some("DisplayName"),
    )
    .as_deref()
      == Some(app.name.as_str()),
  );
  checks.check(
    "the toast activator's class runs the program",
    user_string(
      &format!(r"{classes}\CLSID\{}\LocalServer32", app.activator),
      None,
    )
    .is_some_and(|v| v.contains(&app.program)),
  );
  let uninstall = format!(
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}",
    app.id
  );
  checks.check(
    "Installed apps lists it, with its version",
    user_string(&uninstall, Some("DisplayVersion")).as_deref()
      == Some(app.version.as_str()),
  );
  for (_, ext) in &app.file_types {
    let prog = app.prog_id(ext);
    checks.check(
      &format!(".{ext} files open with it"),
      user_string(&format!(r"{classes}\{prog}\shell\open\command"), None)
        .is_some_and(|v| v.contains("%1"))
        && user_string(
          &format!(r"{classes}\.{ext}\OpenWithProgids"),
          Some(&prog),
        )
        .is_some(),
    );
  }
  let read = |script: &str| {
    tools::run(Command::new("powershell").args([
      "-NoProfile",
      "-Command",
      script,
    ]))
    .map(|s| s.trim().to_owned())
    .unwrap_or_default()
  };
  // The Start menu may take a moment to list a new shortcut.
  let mut start_id = String::new();
  let t = Instant::now();
  while t.elapsed() < Duration::from_secs(15) {
    start_id = read(&format!(
      "(Get-StartApps | Where-Object Name -eq '{}' | Select-Object -First 1).AppID",
      app.name
    ));
    if start_id == app.id {
      break;
    }
    std::thread::sleep(Duration::from_millis(500));
  }
  checks.check(
    &format!("the Start menu entry carries the application id ({start_id:?})"),
    start_id == app.id,
  );
  checks.check(
    "the program's details name it and its publisher",
    read(&format!(
      "$v=(Get-Item '{}').VersionInfo; \"$($v.ProductName)|$($v.CompanyName)\"",
      exe.display()
    )) == format!("{}|{}", app.name, app.publisher),
  );
  if run_self_test {
    self_test(checks, &exe, None);
  }
  let t = Instant::now();
  let ran = tools::run(
    Command::new(folder.join("uninstall.exe")).args(["--uninstall", "--quiet"]),
  );
  checks.check("the uninstaller ran quietly", ran.is_ok());
  let mut gone = false;
  while t.elapsed() < Duration::from_secs(20) {
    if !folder.exists() {
      gone = true;
      break;
    }
    std::thread::sleep(Duration::from_millis(200));
  }
  checks.check(&format!("the folder is gone ({:.1?})", t.elapsed()), gone);
  checks.check("the shortcut is gone", !shortcut.exists());
  let left: Vec<String> = app
    .keys()
    .into_iter()
    .filter(|k| {
      user_string(k, None).is_some()
        || user_string(k, Some("DisplayName")).is_some()
    })
    .collect();
  checks.check(
    &format!("its registry keys are gone {left:?}"),
    left.is_empty(),
  );
  for (_, ext) in &app.file_types {
    checks.check(
      &format!(".{ext} no longer opens with it"),
      user_string(
        &format!(r"{classes}\.{ext}\OpenWithProgids"),
        Some(&app.prog_id(ext)),
      )
      .is_none()
        && user_string(&format!(r"{classes}\.{ext}"), None).as_deref()
          != Some(app.prog_id(ext).as_str()),
    );
  }
  Ok(())
}

fn macos(
  checks: &mut Checks,
  id: &Identity,
  out: &Path,
  run_self_test: bool,
) -> Result<(), String> {
  let dmg = newest(out, ".dmg").ok_or("no disk image in the package folder")?;
  let mount =
    std::env::temp_dir().join(format!("package-check-{}", std::process::id()));
  std::fs::create_dir_all(&mount).map_err(|e| e.to_string())?;
  let attached = tools::run(
    Command::new("hdiutil")
      .args([
        "attach",
        "-nobrowse",
        "-readonly",
        "-mountpoint",
      ])
      .arg(&mount)
      .arg(&dmg),
  );
  checks.check("the disk image opens", attached.is_ok());
  attached?;
  let app = mount.join(format!("{}.app", id.name));
  checks.check(
    "it holds the bundle and a link to Applications",
    app.is_dir() && mount.join("Applications").exists(),
  );
  checks.check(
    "the signature is sound",
    tools::run(
      Command::new("codesign")
        .args(["--verify", "--strict"])
        .arg(&app),
    )
    .is_ok(),
  );
  let plist = app.join("Contents/Info.plist");
  checks.check(
    "Info.plist is well formed",
    tools::run(Command::new("plutil").arg("-lint").arg(&plist)).is_ok(),
  );
  checks.check(
    "Info.plist names the id and the file types",
    std::fs::read_to_string(&plist).is_ok_and(|p| {
      p.contains(&format!("<string>{}</string>", id.id))
        && id
          .file_types
          .iter()
          .all(|t| p.contains(&format!("<string>{}</string>", t.name)))
    }),
  );
  let program = app.join("Contents/MacOS").join(&id.program);
  let info = tools::run(Command::new("lipo").arg("-info").arg(&program))
    .unwrap_or_default();
  println!("      {}", info.trim());
  checks.check("the program is there", program.is_file());
  if run_self_test {
    self_test(checks, &program, None);
  }
  let detached = tools::run(Command::new("hdiutil").arg("detach").arg(&mount));
  checks.check("the disk image closes", detached.is_ok());
  Ok(())
}

fn linux(
  checks: &mut Checks,
  id: &Identity,
  out: &Path,
  run_self_test: bool,
) -> Result<(), String> {
  let tgz = newest(out, ".tar.gz").ok_or("no .tar.gz in the package folder")?;
  let work =
    std::env::temp_dir().join(format!("package-check-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&work);
  let (unpacked, home) = (work.join("unpacked"), work.join("home"));
  std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
  std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
  let ran = tools::run(
    Command::new("tar")
      .arg("xzf")
      .arg(&tgz)
      .arg("-C")
      .arg(&unpacked),
  );
  checks.check("the archive unpacks", ran.is_ok());
  ran?;
  let folder = std::fs::read_dir(&unpacked)
    .map_err(|e| e.to_string())?
    .flatten()
    .map(|e| e.path())
    .next()
    .ok_or("the archive is empty")?;
  let data = home.join(".local/share");
  let in_home = |script: &str| {
    let mut c = Command::new("sh");
    c.arg(folder.join(script))
      .env("HOME", &home)
      .env_remove("XDG_DATA_HOME");
    tools::run(&mut c)
  };
  checks.check("install.sh runs", in_home("install.sh").is_ok());
  let program = data.join(&id.id).join(&id.program);
  let desktop = data.join(format!("applications/{}.desktop", id.id));
  checks.check("the program is installed", program.is_file());
  checks.check(
    "the .desktop file is installed, with the window class and MIME types",
    std::fs::read_to_string(&desktop).is_ok_and(|d| {
      d.contains(&format!("StartupWMClass={}", id.id))
        && id.file_types.iter().all(|t| d.contains(&t.mime))
    }),
  );
  checks.check(
    "the MIME types are installed",
    data
      .join(format!("mime/packages/{}.xml", id.id))
      .is_file(),
  );
  checks.check(
    "the icon is installed",
    data
      .join(format!("icons/hicolor/256x256/apps/{}.png", id.id))
      .is_file(),
  );
  if tools::has("desktop-file-validate") {
    checks.check(
      "desktop-file-validate finds no problems",
      tools::run(Command::new("desktop-file-validate").arg(&desktop))
        .is_ok_and(|o| o.trim().is_empty()),
    );
  }
  if run_self_test {
    self_test(checks, &program, Some(&home));
  }
  checks.check("uninstall.sh runs", in_home("uninstall.sh").is_ok());
  checks.check(
    "nothing is left",
    !program.exists()
      && !desktop.exists()
      && !home.join(".local/bin").join(&id.program).exists(),
  );
  let _ = std::fs::remove_dir_all(&work);
  Ok(())
}

fn main() -> ExitCode {
  let args: Vec<String> = std::env::args().collect();
  let project =
    PathBuf::from(arg(&args, "--project").unwrap_or_else(|| ".".into()));
  let run_self_test = !args.iter().any(|a| a == "--no-self-test");
  let id = match identity::read(&project, None) {
    Ok(id) => id,
    Err(e) => {
      eprintln!("package-check: {e}");
      return ExitCode::FAILURE;
    },
  };
  // The package folder: `target/dovetail/package` of the workspace.
  let out = arg(&args, "--packages")
    .map(PathBuf::from)
    .unwrap_or_else(|| {
      id.folder
        .ancestors()
        .map(|a| a.join("target/dovetail/package"))
        .find(|p| p.is_dir())
        .unwrap_or_default()
    });
  println!("Checking {} {} in {}", id.name, id.version, out.display());
  let mut checks = Checks { failed: 0 };
  let result = if cfg!(windows) {
    windows(&mut checks, &id, &out, run_self_test)
  } else if cfg!(target_os = "macos") {
    macos(&mut checks, &id, &out, run_self_test)
  } else {
    linux(&mut checks, &id, &out, run_self_test)
  };
  if let Err(e) = result {
    println!("FAIL  {e}");
    checks.failed += 1;
  }
  if checks.failed == 0 {
    println!("PASS  the package installs, works and uninstalls");
    ExitCode::SUCCESS
  } else {
    println!("{} checks failed", checks.failed);
    ExitCode::FAILURE
  }
}
