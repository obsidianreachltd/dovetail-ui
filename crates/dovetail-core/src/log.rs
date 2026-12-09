//! The log: messages from the framework and the application, each with a
//! level and a part (D0045).
//!
//! Write with the macros [`error!`](crate::error), [`warning!`](crate::warning),
//! [`info!`](crate::info) and [`detail!`](crate::detail), which take the
//! part first, then a format string:
//!
//! ```
//! dovetail_core::warning!("files", "{} could not be read", "board.txt");
//! ```
//!
//! A message can be sent from any thread. Which messages are kept is set
//! by a [`Filter`], read from the `DOVETAIL_LOG` environment variable, and
//! where they go by the host, with [`host::set_log_sink`](crate::host::set_log_sink).
//! Until a host sets one, messages go to `stderr`.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};
use std::time::{Duration, Instant};

pub use crate::log_file::{
  CRASH_ENDING, KEPT_RUNS, LogFile, MOST_BYTES, folder, write_crash_report,
};

/// How much a message matters. Each level keeps the ones before it too:
/// `Info` keeps errors, warnings and information, and not details.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
  /// Something failed, and the user may notice.
  Error = 1,
  /// Something went wrong, and was worked round.
  Warning = 2,
  /// Something worth knowing happened, such as a file opened.
  Info = 3,
  /// Every step, for finding a problem, such as each key press.
  Detail = 4,
}

impl Level {
  /// Every level, from the one that matters most.
  pub const ALL: [Level; 4] = [
    Level::Error,
    Level::Warning,
    Level::Info,
    Level::Detail,
  ];

  /// Its name in `DOVETAIL_LOG` and in the log's file: `error`, `warning`,
  /// `info` or `detail`.
  pub fn name(self) -> &'static str {
    match self {
      Level::Error => "error",
      Level::Warning => "warning",
      Level::Info => "info",
      Level::Detail => "detail",
    }
  }

  fn from_name(name: &str) -> Option<Level> {
    Level::ALL
      .into_iter()
      .find(|l| l.name().eq_ignore_ascii_case(name))
  }
}

impl fmt::Display for Level {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str(self.name())
  }
}

/// Which messages are kept: a level for every part, and a level for each
/// part named. A level of `None` keeps nothing.
///
/// Its text is a list split by commas, such as `warning,gpu=detail`: a
/// level alone is for every part, and `part=level` for one part. `off` in
/// place of a level keeps nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
  every: Option<Level>,
  parts: Vec<(String, Option<Level>)>,
}

impl Default for Filter {
  /// Keeps `Info` and above, from every part.
  fn default() -> Filter {
    Filter::new(Some(Level::Info))
  }
}

impl Filter {
  /// A filter that keeps `level` and above from every part.
  pub fn new(level: Option<Level>) -> Filter {
    Filter { every: level, parts: Vec::new() }
  }

  /// The same filter, with `part` kept at `level` instead.
  #[must_use]
  pub fn with_part(
    mut self,
    part: &str,
    level: Option<Level>,
  ) -> Filter {
    self.parts.retain(|(p, _)| p != part);
    self.parts.push((part.to_owned(), level));
    self
  }

  /// Reads a filter's text, such as `warning,gpu=detail`, on top of
  /// [`Filter::default`]. Returns the filter and the pieces of the text
  /// that could not be read, which are skipped.
  pub fn parse(text: &str) -> (Filter, Vec<String>) {
    let mut filter = Filter::default();
    let mut wrong = Vec::new();
    for piece in text
      .split(',')
      .map(str::trim)
      .filter(|p| !p.is_empty())
    {
      let (part, level) = match piece.split_once('=') {
        Some((part, level)) => (Some(part.trim()), level.trim()),
        None => (None, piece),
      };
      let level = if level.eq_ignore_ascii_case("off") {
        Some(None)
      } else {
        Level::from_name(level).map(Some)
      };
      match (part, level) {
        (None, Some(level)) => filter.every = level,
        (Some(part), Some(level)) if is_part(part) => {
          filter = filter.with_part(part, level);
        },
        _ => wrong.push(piece.to_owned()),
      }
    }
    (filter, wrong)
  }

  /// The filter the environment asks for: `DOVETAIL_LOG`, read with
  /// [`Filter::parse`], and `DOVETAIL_LOG_INPUT`, which keeps the `input`
  /// part's details. Returns the pieces that could not be read too.
  pub fn from_env() -> (Filter, Vec<String>) {
    Filter::from_vars(
      std::env::var("DOVETAIL_LOG").ok().as_deref(),
      std::env::var_os("DOVETAIL_LOG_INPUT").is_some(),
    )
  }

  fn from_vars(
    log: Option<&str>,
    input: bool,
  ) -> (Filter, Vec<String>) {
    let (filter, wrong) =
      log.map_or_else(|| (Filter::default(), Vec::new()), Filter::parse);
    if input {
      (filter.with_part("input", Some(Level::Detail)), wrong)
    } else {
      (filter, wrong)
    }
  }

  /// Whether a message at `level` from `part` is kept.
  pub fn keeps(
    &self,
    level: Level,
    part: &str,
  ) -> bool {
    let most = self
      .parts
      .iter()
      .find(|(p, _)| p == part)
      .map_or(self.every, |(_, l)| *l);
    most.is_some_and(|most| level <= most)
  }

  /// The least important level any part keeps, or `None`.
  fn widest(&self) -> Option<Level> {
    self
      .parts
      .iter()
      .map(|(_, l)| *l)
      .chain([self.every])
      .flatten()
      .max()
  }
}

/// Whether `part` can be a part's name: letters, digits, `-`, `_` and
/// `.`, and not empty.
fn is_part(part: &str) -> bool {
  !part.is_empty()
    && part
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// One message, as a sink is given it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
  /// How much it matters.
  pub level: Level,
  /// The part of the framework or application that wrote it.
  pub part: String,
  /// What it says.
  pub message: String,
  /// How long after the log was first used it was written.
  pub after: Duration,
  /// The name of the thread that wrote it, if it has one.
  pub thread: Option<String>,
}

impl fmt::Display for Record {
  /// The record as a line of the log's file, without the line's end, such
  /// as `   12.345 warning gpu: the device was lost`.
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    write!(
      f,
      "{:>9.3} {:<7} {}: {}",
      self.after.as_secs_f64(),
      self.level,
      self.part,
      self.message
    )
  }
}

/// Where kept messages go. Called on the thread that wrote the message,
/// one message at a time.
pub type Sink = Arc<dyn Fn(&Record) + Send + Sync>;

struct Log {
  filter: Filter,
  sink: Option<Sink>,
}

static LOG: RwLock<Option<Log>> = RwLock::new(None);
/// The least important level any part keeps, as a number, so a message
/// that nothing keeps costs one load. 0 keeps nothing.
static WIDEST: AtomicU8 = AtomicU8::new(Level::Info as u8);
/// Messages go to the sink one at a time, so lines from threads do not
/// mix.
static WRITING: Mutex<()> = Mutex::new(());
static STARTED: OnceLock<Instant> = OnceLock::new();

fn with_log<R>(f: impl FnOnce(Option<&Log>) -> R) -> R {
  let log = LOG.read().unwrap_or_else(PoisonError::into_inner);
  f(log.as_ref())
}

fn change(f: impl FnOnce(&mut Log)) {
  let mut log = LOG
    .write()
    .unwrap_or_else(PoisonError::into_inner);
  let log =
    log.get_or_insert_with(|| Log { filter: Filter::default(), sink: None });
  f(log);
  WIDEST.store(
    log.filter.widest().map_or(0, |l| l as u8),
    Ordering::Relaxed,
  );
}

/// Sets which messages are kept, for every thread.
pub fn set_filter(filter: Filter) {
  change(|log| log.filter = filter);
}

/// The filter in use.
pub fn filter() -> Filter {
  with_log(|log| log.map_or_else(Filter::default, |l| l.filter.clone()))
}

/// Sets where kept messages go, for every thread. With `None`, they go to
/// `stderr`, as before a host set a sink. The host calls this; an
/// application does not.
pub fn set_sink(sink: Option<Sink>) {
  change(|log| log.sink = sink);
}

/// Whether a message at `level` from `part` would be kept, by the filter
/// or by a [`Capture`] on this thread. Check it before making a message
/// that is costly to make.
pub fn enabled(
  level: Level,
  part: &str,
) -> bool {
  kept_by_filter(level, part) || capturing()
}

fn kept_by_filter(
  level: Level,
  part: &str,
) -> bool {
  level as u8 <= WIDEST.load(Ordering::Relaxed)
    && with_log(|log| {
      log.map_or_else(
        || Filter::default().keeps(level, part),
        |l| l.filter.keeps(level, part),
      )
    })
}

thread_local! {
  /// The captures running on this thread, each collecting every message
  /// written on it.
  static CAPTURES: RefCell<Vec<Rc<RefCell<Vec<Record>>>>> =
    const { RefCell::new(Vec::new()) };
}

fn capturing() -> bool {
  CAPTURES.with_borrow(|c| !c.is_empty())
}

/// Collects every message written on this thread while it lives, at every
/// level, whatever the filter keeps. Messages the filter keeps still go to
/// the sink as well. For tests: `dovetail-testing`'s `TestUi` and
/// `TestWindows` hold one, and return what it collected with `logged`.
///
/// Messages written on other threads, such as in a task's work, are not
/// collected.
///
/// ```
/// use dovetail_core::log::{self, Level};
///
/// let capture = log::capture();
/// dovetail_core::detail!("app", "a detail the filter does not keep");
/// let records = capture.records();
/// assert_eq!(records[0].level, Level::Detail);
/// assert_eq!(records[0].message, "a detail the filter does not keep");
/// ```
pub fn capture() -> Capture {
  let records = Rc::new(RefCell::new(Vec::new()));
  CAPTURES.with_borrow_mut(|c| c.push(Rc::clone(&records)));
  Capture { records }
}

/// The messages collected on one thread, from [`capture`] until it is
/// dropped.
#[derive(Debug)]
pub struct Capture {
  records: Rc<RefCell<Vec<Record>>>,
}

impl Capture {
  /// Every message collected so far, oldest first.
  pub fn records(&self) -> Vec<Record> {
    self.records.borrow().clone()
  }

  /// The messages collected so far at `level` or more important, oldest
  /// first. `Level::Warning` gives warnings and errors.
  pub fn at_least(
    &self,
    level: Level,
  ) -> Vec<Record> {
    self
      .records
      .borrow()
      .iter()
      .filter(|r| r.level <= level)
      .cloned()
      .collect()
  }

  /// Forgets what was collected so far.
  pub fn clear(&self) {
    self.records.borrow_mut().clear();
  }
}

impl Drop for Capture {
  fn drop(&mut self) {
    // `try_with`: a capture dropped as the thread ends finds no list.
    let _ = CAPTURES.try_with(|c| {
      c.borrow_mut()
        .retain(|r| !Rc::ptr_eq(r, &self.records));
    });
  }
}

/// Writes a message, if the filter keeps it. The macros call this.
pub fn write(
  level: Level,
  part: &str,
  message: fmt::Arguments<'_>,
) {
  let to_sink = kept_by_filter(level, part);
  if !to_sink && !capturing() {
    return;
  }
  let started = *STARTED.get_or_init(Instant::now);
  let record = Record {
    level,
    part: part.to_owned(),
    message: message.to_string(),
    after: started.elapsed(),
    thread: std::thread::current().name().map(str::to_owned),
  };
  CAPTURES.with_borrow(|captures| {
    for capture in captures {
      capture.borrow_mut().push(record.clone());
    }
  });
  if !to_sink {
    return;
  }
  let sink = with_log(|log| log.and_then(|l| l.sink.clone()));
  let _one_at_a_time = WRITING
    .lock()
    .unwrap_or_else(PoisonError::into_inner);
  match sink {
    Some(sink) => sink(&record),
    None => eprintln!("{record}"),
  }
}

/// Logs an error: something failed, and the user may notice.
///
/// ```
/// dovetail_core::error!("files", "the board could not be saved: {}", "disk full");
/// ```
#[macro_export]
macro_rules! error {
  ($part:expr, $($message:tt)+) => {
    $crate::log::write($crate::log::Level::Error, $part, format_args!($($message)+))
  };
}

/// Logs a warning: something went wrong, and was worked round.
///
/// ```
/// dovetail_core::warning!("fonts", "no font has {:?}", '\u{1F600}');
/// ```
#[macro_export]
macro_rules! warning {
  ($part:expr, $($message:tt)+) => {
    $crate::log::write($crate::log::Level::Warning, $part, format_args!($($message)+))
  };
}

/// Logs information: something worth knowing happened.
///
/// ```
/// dovetail_core::info!("app", "opened {}", "garden.txt");
/// ```
#[macro_export]
macro_rules! info {
  ($part:expr, $($message:tt)+) => {
    $crate::log::write($crate::log::Level::Info, $part, format_args!($($message)+))
  };
}

/// Logs a detail: every step, for finding a problem. Not kept unless the
/// filter asks for it.
///
/// ```
/// dovetail_core::detail!("input", "key {} pressed", "A");
/// ```
#[macro_export]
macro_rules! detail {
  ($part:expr, $($message:tt)+) => {
    $crate::log::write($crate::log::Level::Detail, $part, format_args!($($message)+))
  };
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn levels_keep_the_ones_that_matter_more() {
    let filter = Filter::new(Some(Level::Warning));
    assert!(filter.keeps(Level::Error, "gpu"));
    assert!(filter.keeps(Level::Warning, "gpu"));
    assert!(!filter.keeps(Level::Info, "gpu"));
    assert!(!filter.keeps(Level::Detail, "gpu"));
    assert!(!Filter::new(None).keeps(Level::Error, "gpu"));
  }

  #[test]
  fn the_default_keeps_information_from_every_part() {
    let filter = Filter::default();
    assert!(filter.keeps(Level::Info, "app"));
    assert!(!filter.keeps(Level::Detail, "app"));
  }

  #[test]
  fn a_filter_is_read_from_its_text() {
    let (filter, wrong) = Filter::parse("warning, gpu=detail ,input=off");
    assert!(wrong.is_empty(), "{wrong:?}");
    assert!(!filter.keeps(Level::Info, "app"));
    assert!(filter.keeps(Level::Warning, "app"));
    assert!(filter.keeps(Level::Detail, "gpu"));
    assert!(!filter.keeps(Level::Error, "input"));
  }

  #[test]
  fn level_names_are_read_whatever_their_case() {
    let (filter, wrong) = Filter::parse("ERROR,Gpu=Detail");
    assert!(wrong.is_empty(), "{wrong:?}");
    assert!(!filter.keeps(Level::Warning, "app"));
    // Parts are names in code, so their case matters.
    assert!(filter.keeps(Level::Detail, "Gpu"));
    assert!(!filter.keeps(Level::Detail, "gpu"));
  }

  #[test]
  fn the_last_level_given_wins() {
    let (filter, _) = Filter::parse("gpu=error,gpu=detail,off,info");
    assert!(filter.keeps(Level::Detail, "gpu"));
    assert!(filter.keeps(Level::Info, "app"));
  }

  #[test]
  fn pieces_that_cannot_be_read_are_skipped_and_returned() {
    let (filter, wrong) =
      Filter::parse("loud,gpu=,=info,gpu=detail,two words=info");
    assert_eq!(
      wrong,
      [
        "loud",
        "gpu=",
        "=info",
        "two words=info"
      ]
    );
    assert!(filter.keeps(Level::Detail, "gpu"));
    assert!(filter.keeps(Level::Info, "app"));
  }

  #[test]
  fn empty_text_is_the_default() {
    assert_eq!(Filter::parse(""), (Filter::default(), Vec::new()));
    assert_eq!(Filter::parse(" , "), (Filter::default(), Vec::new()));
  }

  #[test]
  fn log_input_keeps_the_input_parts_details() {
    let (filter, _) = Filter::from_vars(None, true);
    assert!(filter.keeps(Level::Detail, "input"));
    assert!(!filter.keeps(Level::Detail, "gpu"));
    // With `DOVETAIL_LOG` too, both apply.
    let (filter, _) = Filter::from_vars(Some("error"), true);
    assert!(filter.keeps(Level::Detail, "input"));
    assert!(!filter.keeps(Level::Warning, "gpu"));
    let (filter, _) = Filter::from_vars(None, false);
    assert_eq!(filter, Filter::default());
  }

  #[test]
  fn the_widest_level_is_the_least_important_any_part_keeps() {
    assert_eq!(Filter::new(None).widest(), None);
    assert_eq!(
      Filter::new(Some(Level::Warning))
        .with_part("gpu", Some(Level::Detail))
        .widest(),
      Some(Level::Detail)
    );
    assert_eq!(
      Filter::new(None)
        .with_part("gpu", Some(Level::Error))
        .widest(),
      Some(Level::Error)
    );
  }

  #[test]
  fn a_record_is_one_line() {
    let record = Record {
      level: Level::Warning,
      part: "gpu".into(),
      message: "the device was lost".into(),
      after: Duration::from_millis(12_345),
      thread: None,
    };
    assert_eq!(
      record.to_string(),
      "   12.345 warning gpu: the device was lost"
    );
  }
}
