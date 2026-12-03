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
//!
//! The window speaks the language of the system it runs on (M22): it has
//! no `Localised`, so its messages follow the system's language. What
//! `--quiet` prints stays English, for scripts.

use std::path::PathBuf;
use std::process::ExitCode;

use dovetail::controls::{Button, Column, Row, Text};
use dovetail::locale::tr;
use dovetail::package::installer::{self, Installed, Step};
use dovetail::prelude::*;
use dovetail::{Element, ElementKind, TaskEnd, spawn_task};

dovetail::locale::messages!(complete);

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

/// What was done.
#[derive(Clone, Debug, PartialEq)]
enum Done {
  /// Installed, with these steps.
  Installed(Vec<Step>),
  /// Removed, with these keys and files left behind.
  Removed(Vec<String>),
}

impl Done {
  /// What was done, in English, as `--quiet` prints it.
  fn english(&self) -> Vec<String> {
    match self {
      Done::Installed(steps) => steps.iter().map(Step::to_string).collect(),
      Done::Removed(left) if left.is_empty() => {
        vec!["Everything was removed.".to_owned()]
      },
      Done::Removed(left) => left
        .iter()
        .map(|l| format!("Left behind: {l}"))
        .collect(),
    }
  }

  /// What was done, in the locale of the component that is building.
  fn summary(&self) -> Vec<String> {
    match self {
      Done::Installed(steps) => steps.iter().map(step_text).collect(),
      Done::Removed(left) if left.is_empty() => {
        vec![tr!("everything-removed")]
      },
      Done::Removed(left) => left
        .iter()
        .map(|l| tr!("left-behind", item = l))
        .collect(),
    }
  }
}

/// One step of installing, in the locale of the component that is
/// building.
fn step_text(step: &Step) -> String {
  match step {
    Step::Replaced { version } => tr!("step-replaced", version = version),
    Step::Files { count, folder } => tr!(
      "step-files",
      count = *count,
      folder = folder.display().to_string()
    ),
    Step::Shortcut => tr!("step-shortcut"),
    Step::OpenWith { extension, other } => {
      tr!("step-open-with", extension = extension, other = other)
    },
    Step::FileType { extension, name } => {
      tr!("step-file-type", extension = extension, name = name)
    },
    Step::Listed => tr!("step-listed"),
    // Steps added later show as the package words them.
    other => other.to_string(),
  }
}

/// What the window shows.
#[derive(Clone, Debug, PartialEq)]
enum Phase {
  Ask,
  Working,
  Done(Done),
  /// Failed for this reason, in English, or `None` when cancelled.
  Failed(Option<String>),
}

fn run(job: Job) -> Result<Done, String> {
  match job {
    Job::Install { files, stub } => installer::install(files, &stub)
      .map(Done::Installed)
      .map_err(|e| e.to_string()),
    Job::Uninstall(folder) => {
      let me = std::env::current_exe().map_err(|e| e.to_string())?;
      installer::uninstall(&folder, Some(&me))
        .map(Done::Removed)
        .map_err(|e| e.to_string())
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
        move |_| run(job),
        None,
        Callback::new(move |end: TaskEnd<Done, String>| {
          phase.set(match end {
            TaskEnd::Done(done) => Phase::Done(done),
            TaskEnd::Failed(e) | TaskEnd::Panicked(e) => Phase::Failed(Some(e)),
            TaskEnd::Cancelled => Phase::Failed(None),
          });
        }),
      );
    }
  };
  let close = |_| std::process::exit(0);
  let heading = if removing {
    tr!("remove-title", name = &name)
  } else {
    tr!("install-title", name = &name)
  };
  let body: View = match phase.get() {
    Phase::Ask if removing => ui! {
      Column {
        Text { value: tr!("remove-question", name = &name, folder = &folder) }
        Row {
          Button { text: tr!("remove"), on_click: start }
          Button { text: tr!("cancel"), on_click: close }
        }
      }
    },
    Phase::Ask => ui! {
      Column {
        Text {
          value: tr!(
            "install-question",
            name = &name,
            version = &app.version,
            publisher = &app.publisher,
            folder = &folder,
          ),
        }
        Row {
          Button { text: tr!("install"), on_click: start }
          Button { text: tr!("cancel"), on_click: close }
        }
      }
    },
    Phase::Working => ui! {
      Text { value: if removing { tr!("removing") } else { tr!("installing") } }
    },
    Phase::Done(done) => {
      let exe = app.folder().map(|f| f.join(&app.program));
      let message = if removing {
        tr!("removed", name = &name)
      } else {
        tr!("installed", name = &name)
      };
      let mut rows = vec![ui! { Text { value: message } }];
      rows.extend(
        done
          .summary()
          .into_iter()
          .map(|d| ui! { Text { value: d, size: Some(12.0) } }),
      );
      let open: View = match (removing, exe) {
        (false, Some(exe)) => ui! {
          Button {
            text: tr!("open", name = &name),
            on_click: move |_| {
              let _ = std::process::Command::new(&exe).spawn();
              std::process::exit(0);
            },
          }
        },
        _ => View::Empty,
      };
      rows.push(
        ui! { Row { { open } Button { text: tr!("close"), on_click: close } } },
      );
      ui! { Column { { View::fragment(rows) } } }
    },
    Phase::Failed(reason) => {
      let failed = if removing {
        tr!("remove-failed", name = &name)
      } else {
        tr!("install-failed", name = &name)
      };
      // The reason is the package's error, in English.
      let reason = reason.unwrap_or_else(|| tr!("cancelled"));
      ui! {
        Column {
          Text { value: failed }
          Text { value: reason, size: Some(12.0) }
          Row { Button { text: tr!("close"), on_click: move |_| std::process::exit(1) } }
        }
      }
    },
  };
  let content = ui! {
    Column {
      Text { value: heading.clone(), size: Some(20.0) }
      { body }
    }
  };
  // The window's title is the heading, in the system's language, which
  // is known only once the window is built.
  Element::new(ElementKind::Column)
    .window_title(heading)
    .children(vec![content])
    .into()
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
  let (stub, files) =
    installer::read_installer(&bytes).map_err(|e| e.to_string())?;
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
        for d in done.english() {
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
  // The window's title is set in the system's language once it is built.
  let title = app.name.clone();
  match dovetail::run(title, ui! { Setup { app: app, job: job } }) {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("dovetail-installer: {e}");
      ExitCode::FAILURE
    },
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use dovetail::Locale;
  use dovetail_testing::{Options, TestUi, role, text};

  fn german() -> Options {
    Options::default().in_locale(Locale::parse("de-DE").unwrap())
  }

  fn app() -> Installed {
    Installed {
      name: "Board Editor".into(),
      publisher: "Dovetail".into(),
      version: "1.2".into(),
      program: "board.exe".into(),
      ..Installed::default()
    }
  }

  #[test]
  fn the_window_speaks_the_system_language() {
    let job = Job::Install { files: Vec::new(), stub: Vec::new() };
    let ui =
      TestUi::with_options(ui! { Setup { app: app(), job: job } }, german());
    assert!(
      ui.has(text("Board Editor installieren")),
      "{}",
      ui.describe()
    );
    ui.find(role(dovetail::Role::Button).label("Installieren"));
    ui.find(role(dovetail::Role::Button).label("Abbrechen"));
  }

  /// Shows a summary, as the finished window does.
  #[component]
  fn Summary(done: Done) -> View {
    let rows: Vec<View> = done
      .summary()
      .into_iter()
      .map(|line| ui! { Text { value: line } })
      .collect();
    ui! { Column { { View::fragment(rows) } } }
  }

  #[test]
  fn the_summary_is_translated() {
    let done = Done::Installed(vec![
      Step::Files {
        count: 4,
        folder: PathBuf::from("Programme"),
      },
      Step::Shortcut,
      Step::FileType {
        extension: "board".into(),
        name: "Board".into(),
      },
    ]);
    let ui =
      TestUi::with_options(ui! { Summary { done: done.clone() } }, german());
    assert!(ui.has(text("4 Dateien in Programme")), "{}", ui.describe());
    assert!(ui.has(text("Eine Verknüpfung im Startmenü")));
    assert!(ui.has(text(".board-Dateien: Board")));
    // What --quiet prints stays English.
    assert_eq!(done.english()[1], "a Start menu shortcut");
  }
}
