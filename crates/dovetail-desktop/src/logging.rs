//! Where the log goes while an application runs (M29, D0045).
//!
//! - The filter comes from `DOVETAIL_LOG` and `DOVETAIL_LOG_INPUT`.
//! - With an identity, each run writes `logs/<time>.log` in the settings
//!   folder named by the identity's id, or its name when it has no id.
//! - Messages go to `stderr` too under `dovetail dev`, or when
//!   `DOVETAIL_LOG` or `DOVETAIL_LOG_INPUT` is set. With no file, they go
//!   to `stderr` alone.
//! - A panic's report is written in the same folder (`crash`).

use dovetail_core::log::{self, Filter, LogFile};
use dovetail_core::{Identity, identity, warning};

/// The log's first line: who is running, on what.
pub(crate) fn first_line(identity: &Identity) -> String {
  let id = if identity.id.is_empty() {
    String::new()
  } else {
    format!(" ({})", identity.id)
  };
  format!(
    "{} {}{id}, Dovetail {}, {} {}, process {}",
    identity.name,
    identity.version,
    env!("CARGO_PKG_VERSION"),
    std::env::consts::OS,
    std::env::consts::ARCH,
    std::process::id()
  )
}

/// Writes a problem with fonts to the log, under the `fonts` part.
fn tell_text_problem(problem: &dovetail_text::TextProblem) {
  match problem {
    dovetail_text::TextProblem::FontUnreadable { path, index, why } => {
      warning!(
        "fonts",
        "font {index} in {} could not be read: {why}",
        path.display()
      );
    },
    dovetail_text::TextProblem::NoFont { character } => {
      warning!(
        "fonts",
        "no font has {character:?} (U+{:04X}), or others near it",
        *character as u32
      );
    },
  }
}

/// Sets the filter, and the file and `stderr` as the log's sink.
pub(crate) fn start() {
  dovetail_text::set_problem_reporter(Some(std::sync::Arc::new(
    tell_text_problem,
  )));
  let (filter, wrong) = Filter::from_env();
  log::set_filter(filter);
  let also_stderr = std::env::var_os("DOVETAIL_DEV_STATE").is_some()
    || std::env::var_os("DOVETAIL_LOG").is_some()
    || std::env::var_os("DOVETAIL_LOG_INPUT").is_some();
  let file = identity()
    .zip(log::folder())
    .map(|(identity, dir)| {
      LogFile::start(&dir, &first_line(&identity)).map_err(|e| (dir, e))
    });
  match file {
    Some(Ok(file)) => {
      let path = file.path().to_owned();
      log::set_sink(Some(file.into_sink(also_stderr)));
      dovetail_core::info!("log", "written to {}", path.display());
    },
    Some(Err((dir, e))) => {
      warning!("log", "no file could be made in {}: {e}", dir.display());
    },
    // No identity: `stderr` only, as before a host sets a sink.
    None => {},
  }
  if !wrong.is_empty() {
    warning!("log", "DOVETAIL_LOG: these could not be read: {wrong:?}");
  }
}

/// Messages go to `stderr` again, as before the application ran.
pub(crate) fn finish() {
  dovetail_text::set_problem_reporter(None);
  log::set_sink(None);
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_first_line_names_the_program() {
    let mut identity = Identity {
      name: "Board Editor".into(),
      id: "com.example.board".into(),
      publisher: "Example".into(),
      version: "1.2.0".into(),
    };
    assert!(
      first_line(&identity)
        .starts_with("Board Editor 1.2.0 (com.example.board), Dovetail ")
    );
    identity.id.clear();
    assert!(first_line(&identity).starts_with("Board Editor 1.2.0, Dovetail "));
  }
}
