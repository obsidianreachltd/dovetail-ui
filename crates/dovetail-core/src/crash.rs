//! Panic reports left by earlier runs, for the next start to show
//! (M29, D0045).
//!
//! When code on the UI thread panics, the desktop writes a report ending
//! `.crash.txt` beside the log and ends the program. On the next start,
//! [`crash_reports`] lists those the user has not seen, and
//! [`CrashReport::mark_seen`] stops one being shown again.

use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::log_file::{CRASH_ENDING, SEEN_ENDING};

/// A panic's report that an earlier run wrote beside its log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrashReport {
  path: PathBuf,
  text: String,
  time: Option<SystemTime>,
}

impl CrashReport {
  /// The report's text, as written: what happened, where, what was saved,
  /// and the program, the system and the GPU. It holds nothing of the
  /// user's work, but a panic's message may quote anything.
  pub fn text(&self) -> &str {
    &self.text
  }

  /// When the report was written, if the system says.
  pub fn time(&self) -> Option<SystemTime> {
    self.time
  }

  /// The report's file.
  pub fn path(&self) -> &Path {
    &self.path
  }

  /// The folder the report is in, with the log's files.
  pub fn folder(&self) -> Option<&Path> {
    self.path.parent()
  }

  /// Marks the report seen, so [`crash_reports`] no longer lists it. The
  /// file is kept, renamed to end with `.crash.seen.txt`, until newer
  /// reports take its place.
  ///
  /// # Errors
  ///
  /// When the file cannot be renamed.
  pub fn mark_seen(&self) -> io::Result<()> {
    let name = self
      .path
      .file_name()
      .and_then(|n| n.to_str())
      .and_then(|n| n.strip_suffix(CRASH_ENDING))
      .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    std::fs::rename(
      &self.path,
      self
        .path
        .with_file_name(format!("{name}{SEEN_ENDING}")),
    )
  }
}

/// The panic reports the user has not seen, newest first: those written
/// by earlier runs of this application, in its log's folder. Empty when
/// there are none, or with no identity.
///
/// An application shows the newest at start, as with
/// `dovetail::controls::CrashReportDialog`, and marks it seen when it is
/// closed.
pub fn crash_reports() -> Vec<CrashReport> {
  crate::log::folder().map_or_else(Vec::new, |dir| crash_reports_in(&dir))
}

/// The reports not yet seen in `dir`, newest first.
///
/// ```
/// let dir = std::env::temp_dir().join(format!("dovetail-doc-crash-{}", std::process::id()));
/// std::fs::create_dir_all(&dir).unwrap();
/// std::fs::write(dir.join("1-2.crash.txt"), "it panicked").unwrap();
///
/// let reports = dovetail_core::crash_reports_in(&dir);
/// assert_eq!(reports[0].text(), "it panicked");
/// // Once seen, it is not listed again.
/// reports[0].mark_seen().unwrap();
/// assert!(dovetail_core::crash_reports_in(&dir).is_empty());
/// # std::fs::remove_dir_all(&dir).unwrap();
/// ```
pub fn crash_reports_in(dir: &Path) -> Vec<CrashReport> {
  let Ok(entries) = std::fs::read_dir(dir) else {
    return Vec::new();
  };
  let mut paths: Vec<PathBuf> = entries
    .filter_map(|e| e.ok().map(|e| e.path()))
    .filter(|p| {
      p.is_file()
        && p
          .file_name()
          .and_then(|n| n.to_str())
          .is_some_and(|n| n.ends_with(CRASH_ENDING))
    })
    .collect();
  // Names start with the time, so the newest sorts last.
  paths.sort();
  paths
    .into_iter()
    .rev()
    .filter_map(|path| {
      let text = std::fs::read_to_string(&path).ok()?;
      let time = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok();
      Some(CrashReport { path, text, time })
    })
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn unseen_reports_are_listed_newest_first_and_marked_seen() {
    let dir = std::env::temp_dir()
      .join(format!("dovetail-crash-reports-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, text) in [
      ("2026-12-01T10-00-00Z-1.crash.txt", "older"),
      ("2026-12-02T10-00-00Z-2.crash.txt", "newer"),
      ("2026-11-01T10-00-00Z-3.crash.seen.txt", "seen"),
      ("2026-12-03T10-00-00Z-4.log", "a log"),
    ] {
      std::fs::write(dir.join(name), text).unwrap();
    }
    let reports = crash_reports_in(&dir);
    let texts: Vec<&str> = reports.iter().map(CrashReport::text).collect();
    assert_eq!(texts, ["newer", "older"]);
    assert_eq!(reports[0].folder(), Some(dir.as_path()));
    assert!(reports[0].time().is_some());
    reports[0].mark_seen().unwrap();
    assert!(
      dir
        .join("2026-12-02T10-00-00Z-2.crash.seen.txt")
        .exists()
    );
    let texts: Vec<String> = crash_reports_in(&dir)
      .iter()
      .map(|r| r.text().to_owned())
      .collect();
    assert_eq!(texts, ["older"]);
    assert!(crash_reports_in(&dir.join("missing")).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
  }
}
