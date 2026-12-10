//! The log's file: one for each run, in a `logs` folder, with only the
//! newest kept (D0045).

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::Date;
use crate::log::{Record, Sink};

/// How many runs' files are kept, with the new one.
pub const KEPT_RUNS: usize = 10;

/// How large a run's file may grow. Past this, the rest of the run is not
/// written, and one line says so, so a loop of messages cannot fill the
/// disk.
pub const MOST_BYTES: u64 = 10 * 1024 * 1024;

/// A run's log file, open for writing.
#[derive(Debug)]
pub struct LogFile {
  path: PathBuf,
  file: File,
}

impl LogFile {
  /// Makes a new file for this run in `dir`, which is made if needed,
  /// starting with `first_line`. Its name is the time in UTC and the
  /// process's id, such as `2026-12-09T14-03-22Z-4711.log`. Older files
  /// past the newest [`KEPT_RUNS`] are removed; files that are not logs
  /// are left alone.
  ///
  /// # Errors
  ///
  /// When the folder or the file cannot be made, or the first line cannot
  /// be written.
  pub fn start(
    dir: &Path,
    first_line: &str,
  ) -> io::Result<LogFile> {
    LogFile::start_at(dir, first_line, SystemTime::now(), KEPT_RUNS)
  }

  fn start_at(
    dir: &Path,
    first_line: &str,
    now: SystemTime,
    keep: usize,
  ) -> io::Result<LogFile> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{}-{}.log", stamp(now), std::process::id()));
    let mut file = OpenOptions::new()
      .append(true)
      .create(true)
      .open(&path)?;
    file.write_all(first_line.as_bytes())?;
    file.write_all(b"\n")?;
    remove_old(dir, &path, keep);
    Ok(LogFile { path, file })
  }

  /// Where the file is.
  pub fn path(&self) -> &Path {
    &self.path
  }

  /// A sink that writes each record to this file as a line, and to
  /// `stderr` too when `also_stderr`. Each line is written to the system
  /// at once, with no buffer, so a panic or `process::exit` loses none.
  pub fn into_sink(
    self,
    also_stderr: bool,
  ) -> Sink {
    self.into_sink_with_limit(also_stderr, MOST_BYTES)
  }

  fn into_sink_with_limit(
    self,
    also_stderr: bool,
    most: u64,
  ) -> Sink {
    let written = self.file.metadata().map_or(0, |m| m.len());
    let state = Mutex::new(Writing { file: self.file, written, full: false });
    Arc::new(move |record: &Record| {
      let line = format!("{record}\n");
      if also_stderr {
        eprint!("{line}");
      }
      let mut state = state
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
      state.write(&line, most);
    })
  }
}

struct Writing {
  file: File,
  written: u64,
  full: bool,
}

impl Writing {
  fn write(
    &mut self,
    line: &str,
    most: u64,
  ) {
    if self.full {
      return;
    }
    if self.written + line.len() as u64 > most {
      self.full = true;
      let _ = writeln!(
        self.file,
        "The log is full, at {most} bytes. The rest of this run is not written."
      );
      return;
    }
    // A line that cannot be written is lost: there is nowhere to say so.
    if self.file.write_all(line.as_bytes()).is_ok() {
      self.written += line.len() as u64;
    }
  }
}

/// The time as `2026-12-09T14-03-22Z`, in UTC, which sorts as text and
/// can be part of a file's name on every system.
fn stamp(now: SystemTime) -> String {
  let seconds = now
    .duration_since(UNIX_EPOCH)
    .map_or(0, |d| d.as_secs() as i64);
  let date = Date::from_days_since_epoch(seconds.div_euclid(86_400))
    .unwrap_or(Date::new(1970, 1, 1).expect("a real date"));
  let in_day = seconds.rem_euclid(86_400);
  format!(
    "{:04}-{:02}-{:02}T{:02}-{:02}-{:02}Z",
    date.year(),
    date.month(),
    date.day(),
    in_day / 3600,
    in_day / 60 % 60,
    in_day % 60
  )
}

/// The ending of a panic report's file name.
pub const CRASH_ENDING: &str = ".crash.txt";

/// The ending of a report's file name once the user has seen it.
pub(crate) const SEEN_ENDING: &str = ".crash.seen.txt";

/// The folder the log's files and panic reports are written in: `logs` in
/// the application's own folder, [`app_settings_dir`](crate::app_settings_dir),
/// beside its settings. `None` with no identity, or when the system does
/// not say where settings go.
pub fn folder() -> Option<PathBuf> {
  crate::identity().and_then(|i| folder_for(&i))
}

fn folder_for(identity: &crate::Identity) -> Option<PathBuf> {
  Some(crate::files::app_settings_dir_of(identity)?.join("logs"))
}

/// Writes a panic's report into `dir`, which is made if needed, whole or
/// not at all. Its name is the time in UTC and the process's id, as a
/// log's, ending with [`CRASH_ENDING`], such as
/// `2026-12-09T14-03-22Z-4711.crash.txt`. Older reports past the newest
/// [`KEPT_RUNS`] are removed.
///
/// # Errors
///
/// When the folder or the file cannot be made.
pub fn write_crash_report(
  dir: &Path,
  text: &str,
) -> io::Result<PathBuf> {
  write_crash_report_at(dir, text, SystemTime::now())
}

fn write_crash_report_at(
  dir: &Path,
  text: &str,
  now: SystemTime,
) -> io::Result<PathBuf> {
  std::fs::create_dir_all(dir)?;
  let path = dir.join(format!(
    "{}-{}{CRASH_ENDING}",
    stamp(now),
    std::process::id()
  ));
  crate::files::write_whole(&path, text.as_bytes())?;
  // Seen or not, only the newest are kept.
  remove_old_with(dir, &path, KEPT_RUNS, |name| {
    name.ends_with(CRASH_ENDING) || name.ends_with(SEEN_ENDING)
  });
  Ok(path)
}

/// Removes the oldest `.log` files in `dir`, by name, so `keep` are left.
/// `newest` is never removed.
fn remove_old(
  dir: &Path,
  newest: &Path,
  keep: usize,
) {
  remove_old_with(dir, newest, keep, |name| {
    Path::new(name)
      .extension()
      .is_some_and(|e| e == "log")
  });
}

/// Removes the oldest files in `dir` whose names `is_kind` accepts, by
/// name, so `keep` are left. `newest` is never removed.
fn remove_old_with(
  dir: &Path,
  newest: &Path,
  keep: usize,
  is_kind: impl Fn(&str) -> bool,
) {
  let Ok(entries) = std::fs::read_dir(dir) else {
    return;
  };
  let mut logs: Vec<PathBuf> = entries
    .filter_map(|e| e.ok().map(|e| e.path()))
    .filter(|p| {
      p.is_file()
        && p
          .file_name()
          .and_then(|n| n.to_str())
          .is_some_and(&is_kind)
    })
    .filter(|p| p != newest)
    .collect();
  // Names start with the time, so they sort oldest first.
  logs.sort();
  let extra = (logs.len() + 1).saturating_sub(keep);
  for old in logs.into_iter().take(extra) {
    let _ = std::fs::remove_file(old);
  }
}

#[cfg(test)]
mod tests {
  use std::time::Duration;

  use super::*;
  use crate::log::Level;

  fn test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
      .join(format!("dovetail-log-file-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
  }

  fn record(message: &str) -> Record {
    Record {
      level: Level::Warning,
      part: "gpu".into(),
      message: message.into(),
      after: Duration::from_millis(1500),
      thread: None,
    }
  }

  fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
  }

  #[test]
  fn the_time_is_written_in_utc_and_sorts() {
    assert_eq!(stamp(at(0)), "1970-01-01T00-00-00Z");
    // 2026-12-09 14:03:22 UTC.
    assert_eq!(stamp(at(1_796_825_002)), "2026-12-09T14-03-22Z");
    assert!(stamp(at(1_796_825_002)) < stamp(at(1_796_825_003)));
  }

  #[test]
  fn a_run_starts_a_file_with_its_first_line_and_records() {
    let dir = test_dir("start");
    let file = LogFile::start(&dir, "My App 1.0").unwrap();
    let path = file.path().to_owned();
    assert!(path.starts_with(&dir));
    let name = path
      .file_name()
      .unwrap()
      .to_str()
      .unwrap()
      .to_owned();
    assert!(
      name.ends_with(&format!("Z-{}.log", std::process::id())),
      "{name}"
    );
    let sink = file.into_sink(false);
    sink(&record("the device was lost"));
    sink(&record("it came back"));
    assert_eq!(
      std::fs::read_to_string(&path).unwrap(),
      "My App 1.0\n    1.500 warning gpu: the device was lost\n    1.500 \
       warning gpu: it came back\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn only_the_newest_runs_are_kept() {
    let dir = test_dir("keep");
    std::fs::create_dir_all(&dir).unwrap();
    // Not logs: left alone.
    std::fs::write(dir.join("notes.txt"), "").unwrap();
    std::fs::write(dir.join("2026-01-01T00-00-00Z.crash.txt"), "").unwrap();
    for day in 0..5 {
      LogFile::start_at(&dir, "run", at(day * 86_400), 3).unwrap();
    }
    let mut names: Vec<String> = std::fs::read_dir(&dir)
      .unwrap()
      .map(|e| e.unwrap().file_name().into_string().unwrap())
      .collect();
    names.sort();
    let pid = std::process::id();
    assert_eq!(
      names,
      [
        format!("1970-01-03T00-00-00Z-{pid}.log"),
        format!("1970-01-04T00-00-00Z-{pid}.log"),
        format!("1970-01-05T00-00-00Z-{pid}.log"),
        "2026-01-01T00-00-00Z.crash.txt".to_owned(),
        "notes.txt".to_owned(),
      ]
    );
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn the_folder_is_named_by_the_id_or_the_name() {
    let mut identity = crate::Identity {
      name: "Board Editor".into(),
      id: "com.example.board".into(),
      publisher: "Example".into(),
      version: "1.2.0".into(),
    };
    let Some(base) =
      crate::settings_dir("x").and_then(|d| d.parent().map(Path::to_path_buf))
    else {
      return;
    };
    assert_eq!(
      folder_for(&identity),
      Some(base.join("com.example.board").join("logs"))
    );
    identity.id.clear();
    assert_eq!(
      folder_for(&identity),
      Some(base.join("Board Editor").join("logs"))
    );
  }

  #[test]
  fn the_log_is_in_the_applications_settings_folder() {
    for id in ["com.example.board", ""] {
      let identity = crate::Identity {
        name: "Board Editor".into(),
        id: id.into(),
        ..crate::Identity::default()
      };
      let Some(app) = crate::files::app_settings_dir_of(&identity) else {
        return;
      };
      assert_eq!(folder_for(&identity), Some(app.join("logs")));
    }
  }

  #[test]
  fn a_crash_report_is_written_whole_and_only_the_newest_kept() {
    let dir = test_dir("crash");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("1970-01-01T00-00-00Z-1.log"), "a log").unwrap();
    let mut first = None;
    for day in 0..12 {
      let path =
        write_crash_report_at(&dir, "the report", at(day * 86_400)).unwrap();
      first.get_or_insert(path);
    }
    let pid = std::process::id();
    let newest = dir.join(format!("1970-01-12T00-00-00Z-{pid}.crash.txt"));
    assert_eq!(std::fs::read_to_string(&newest).unwrap(), "the report");
    let names: Vec<String> = std::fs::read_dir(&dir)
      .unwrap()
      .map(|e| e.unwrap().file_name().into_string().unwrap())
      .collect();
    assert_eq!(
      names
        .iter()
        .filter(|n| n.ends_with(CRASH_ENDING))
        .count(),
      KEPT_RUNS
    );
    assert!(!first.unwrap().exists(), "the oldest went");
    assert!(names.contains(&"1970-01-01T00-00-00Z-1.log".to_owned()));
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_full_file_says_so_once_and_takes_no_more() {
    let dir = test_dir("full");
    let file = LogFile::start(&dir, "run").unwrap();
    let path = file.path().to_owned();
    let line = format!("{}\n", record("x"));
    // Room for the first line and two records.
    let most = 4 + 2 * line.len() as u64;
    let sink = file.into_sink_with_limit(false, most);
    for _ in 0..5 {
      sink(&record("x"));
    }
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.matches("gpu: x").count(), 2, "{text}");
    assert_eq!(text.matches("The log is full").count(), 1, "{text}");
    assert!(text.ends_with("The rest of this run is not written.\n"));
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_folder_that_cannot_be_made_is_an_error() {
    let dir = test_dir("blocked");
    std::fs::create_dir_all(&dir).unwrap();
    let blocker = dir.join("logs");
    std::fs::write(&blocker, "a file, not a folder").unwrap();
    assert!(LogFile::start(&blocker, "run").is_err());
    let _ = std::fs::remove_dir_all(&dir);
  }
}
