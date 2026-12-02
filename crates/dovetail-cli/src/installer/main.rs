//! The installer `dovetail build --package` makes on Windows (M27, D0035):
//! this program with the application's files appended.
//!
//! - Run as it is, it shows a small window that asks to install the
//!   application for this user, and installs it.
//! - Copied beside the application as `uninstall.exe`, with
//!   `--uninstall`, it asks to remove it, and removes it.
//! - `--quiet` asks nothing and shows nothing, for scripts and tests; a
//!   failure is printed and the exit code is 1.
//!
//! On other systems it says it is for Windows.

use std::path::PathBuf;
use std::process::ExitCode;

use dovetail::controls::{Button, Column, Row, Text};
use dovetail::package::archive;
use dovetail::package::windows::{self, Installed};
use dovetail::prelude::*;
use dovetail::{TaskEnd, spawn_task};

/// What the installer was asked to do.
#[derive(Clone, Debug, PartialEq)]
enum Job {
  /// Install these files, with this program as the uninstaller.
  Install {
    files: Vec<(String, Vec<u8>)>,
    stub: Vec<u8>,
  },
  /// Remove the application in this folder.
  Uninstall(PathBuf),
}

/// What the window shows.
#[derive(Clone, Debug, PartialEq)]
enum Phase {
  Ask,
  Working,
  Done(Vec<String>),
  Failed(String),
}

fn run(job: Job) -> Result<Vec<String>, String> {
  match job {
    Job::Install { files, stub } => windows::install(files, &stub),
    Job::Uninstall(folder) => {
      let me = std::env::current_exe().map_err(|e| e.to_string())?;
      let left = windows::uninstall(&folder, Some(&me))?;
      Ok(if left.is_empty() {
        vec!["Everything was removed.".to_owned()]
      } else {
        left
          .into_iter()
          .map(|l| format!("Left behind: {l}"))
          .collect()
      })
    },
  }
}

#[component]
fn Setup(
  app: Installed,
  job: Job,
) -> View {
  let phase = use_state(|| Phase::Ask);
  let removing = matches!(job, Job::Uninstall(_));
  let folder = app
    .folder()
    .map(|f| f.display().to_string())
    .unwrap_or_default();
  let name = app.name.clone();
  let start = {
    let job = job.clone();
    move |_| {
      phase.set(Phase::Working);
      let job = job.clone();
      spawn_task(
        move |_| Some(run(job)),
        None,
        Callback::new(move |end: TaskEnd<Result<Vec<String>, String>>| {
          phase.set(match end {
            TaskEnd::Done(Ok(done)) => Phase::Done(done),
            TaskEnd::Done(Err(e)) | TaskEnd::Failed(e) => Phase::Failed(e),
            TaskEnd::Cancelled => Phase::Failed("Cancelled.".into()),
          });
        }),
      );
    }
  };
  let close = |_| std::process::exit(0);
  let heading = if removing {
    format!("Remove {name}")
  } else {
    format!("Install {name}")
  };
  let body: View = match phase.get() {
    Phase::Ask if removing => ui! {
      Column {
        Text { value: format!("{name} will be removed from {folder}. Your documents and settings are kept.") }
        Row {
          Button { text: "Remove", on_click: start }
          Button { text: "Cancel", on_click: close }
        }
      }
    },
    Phase::Ask => ui! {
      Column {
        Text { value: format!("{name} {}, from {}, will be installed for you in {folder}. No administrator is needed.", app.version, app.publisher) }
        Row {
          Button { text: "Install", on_click: start }
          Button { text: "Cancel", on_click: close }
        }
      }
    },
    Phase::Working => ui! {
      Text { value: if removing { "Removing..." } else { "Installing..." } }
    },
    Phase::Done(done) => {
      let exe = app.folder().map(|f| f.join(&app.program));
      let message = if removing {
        format!("{name} was removed.")
      } else {
        format!("{name} is installed, and is in the Start menu.")
      };
      let mut rows = vec![ui! { Text { value: message } }];
      rows.extend(
        done
          .into_iter()
          .map(|d| ui! { Text { value: d, size: Some(12.0) } }),
      );
      let open: View = match (removing, exe) {
        (false, Some(exe)) => ui! {
          Button {
            text: format!("Open {name}"),
            on_click: move |_| {
              let _ = std::process::Command::new(&exe).spawn();
              std::process::exit(0);
            },
          }
        },
        _ => View::Empty,
      };
      rows.push(
        ui! { Row { { open } Button { text: "Close", on_click: close } } },
      );
      ui! { Column { { View::fragment(rows) } } }
    },
    Phase::Failed(message) => ui! {
      Column {
        Text { value: message }
        Row { Button { text: "Close", on_click: move |_| std::process::exit(1) } }
      }
    },
  };
  ui! {
    Column {
      Text { value: heading, size: Some(20.0) }
      { body }
    }
  }
}

/// The job, and the application it is for.
fn job(uninstall: bool) -> Result<(Installed, Job), String> {
  let me = std::env::current_exe().map_err(|e| e.to_string())?;
  if uninstall {
    let folder = me
      .parent()
      .ok_or("the uninstaller has no folder")?
      .to_owned();
    let text =
      std::fs::read_to_string(folder.join("install.txt")).map_err(|e| {
        format!("nothing is installed beside the uninstaller: {e}")
      })?;
    return Ok((Installed::from_text(&text), Job::Uninstall(folder)));
  }
  let bytes = std::fs::read(&me).map_err(|e| e.to_string())?;
  let (stub, payload) = archive::split(&bytes)
    .ok_or("this installer holds no application: make one with `dovetail build --package`")?;
  let files = archive::unpack(payload)?;
  let text = files
    .iter()
    .find(|(p, _)| p == "install.txt")
    .map(|(_, t)| String::from_utf8_lossy(t).into_owned())
    .ok_or("the installer holds no install.txt")?;
  Ok((
    Installed::from_text(&text),
    Job::Install { files, stub: stub.to_vec() },
  ))
}

fn main() -> ExitCode {
  let args: Vec<String> = std::env::args().collect();
  let quiet = args.iter().any(|a| a == "--quiet");
  let uninstall = args.iter().any(|a| a == "--uninstall");
  if !cfg!(windows) {
    eprintln!("dovetail-installer: installers are for Windows");
    return ExitCode::FAILURE;
  }
  let (app, job) = match job(uninstall) {
    Ok(j) => j,
    Err(e) => {
      eprintln!("dovetail-installer: {e}");
      return ExitCode::FAILURE;
    },
  };
  if quiet {
    return match run(job) {
      Ok(done) => {
        for d in done {
          println!("{d}");
        }
        ExitCode::SUCCESS
      },
      Err(e) => {
        eprintln!("dovetail-installer: {e}");
        ExitCode::FAILURE
      },
    };
  }
  let title = if uninstall {
    format!("Remove {}", app.name)
  } else {
    format!("Install {}", app.name)
  };
  match dovetail::run(title, ui! { Setup { app: app, job: job } }) {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("dovetail-installer: {e}");
      ExitCode::FAILURE
    },
  }
}
