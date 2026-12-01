//! The installer (M27 prototype): this program with the application's
//! files appended. Run as it is, it installs them for this user. Copied
//! beside the application as `uninstall.exe`, with `--uninstall`, it takes
//! them away again.
//!
//! - `--quiet` prints only failures.
//! - `--uninstall` copies itself out of the application's folder, so the
//!   folder can go, and runs that copy with `--uninstall-from <folder>`.

use std::process::ExitCode;

use package::{archive, install};

fn main() -> ExitCode {
  let args: Vec<String> = std::env::args().collect();
  let quiet = args.iter().any(|a| a == "--quiet");
  let say = |s: &str| {
    if !quiet {
      println!("{s}");
    }
  };
  let result =
    if let Some(i) = args.iter().position(|a| a == "--uninstall-from") {
      let folder = std::path::PathBuf::from(&args[i + 1]);
      install::uninstall(&folder).map(|left| {
        if left.is_empty() {
          say("Uninstalled.");
        } else {
          for l in left {
            eprintln!("left behind: {l}");
          }
        }
      })
    } else if args.iter().any(|a| a == "--uninstall") {
      uninstall_from_copy(quiet)
    } else {
      install_payload().map(|done| {
        for d in done {
          say(&format!("installed: {d}"));
        }
      })
    };
  match result {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("installer: {e}");
      ExitCode::FAILURE
    },
  }
}

fn install_payload() -> Result<Vec<String>, String> {
  let exe = std::env::current_exe().map_err(|e| e.to_string())?;
  let me = std::fs::read(&exe).map_err(|e| e.to_string())?;
  let (stub, payload) =
    archive::split(&me).ok_or("this installer holds no application")?;
  let mut files = archive::unpack(payload)?;
  let at = files
    .iter()
    .position(|(p, _)| p == "install.txt")
    .ok_or("the payload has no install.txt")?;
  let (_, text) = files.remove(at);
  let app = install::Installed::from_text(&String::from_utf8_lossy(&text));
  install::install(&app, &files, stub)
}

/// Runs a copy of this uninstaller from the temporary folder, so the
/// application's folder, which holds this one, can be deleted.
fn uninstall_from_copy(quiet: bool) -> Result<(), String> {
  let exe = std::env::current_exe().map_err(|e| e.to_string())?;
  let folder = exe.parent().ok_or("no folder")?.to_owned();
  let copy =
    std::env::temp_dir().join(format!("uninstall-{}.exe", std::process::id()));
  std::fs::copy(&exe, &copy).map_err(|e| e.to_string())?;
  let mut c = std::process::Command::new(&copy);
  c.arg("--uninstall-from").arg(&folder);
  if quiet {
    c.arg("--quiet");
  }
  // This one ends now; the copy keeps trying to delete the folder until
  // it has.
  c.spawn().map(|_| ()).map_err(|e| e.to_string())
}
