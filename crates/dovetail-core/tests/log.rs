//! The log's filter and sink, which are the same for every thread (D0045).
//! Each test takes `ONE_AT_A_TIME`, since they change both.

use std::sync::{Arc, Mutex, PoisonError};

use dovetail_core::log::{self, Filter, Level, Record};
use dovetail_core::{detail, error, info, warning};

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Sends what is logged to a list, and returns the list.
fn collect(filter: Filter) -> Arc<Mutex<Vec<Record>>> {
  let kept = Arc::new(Mutex::new(Vec::new()));
  let into = Arc::clone(&kept);
  dovetail_core::host::set_log_sink(Some(Arc::new(move |r: &Record| {
    into.lock().unwrap().push(r.clone());
  })));
  log::set_filter(filter);
  kept
}

fn finish() {
  dovetail_core::host::set_log_sink(None);
  log::set_filter(Filter::default());
}

#[test]
fn the_macros_write_a_record_with_its_level_and_part() {
  let _one = ONE_AT_A_TIME
    .lock()
    .unwrap_or_else(PoisonError::into_inner);
  let kept = collect(Filter::new(Some(Level::Detail)));
  error!("files", "{} could not be saved", "board.txt");
  warning!("gpu", "the device was lost");
  info!("app", "opened {name}", name = "garden.txt");
  detail!("input", "key {:?}", 'A',);
  finish();
  let kept = kept.lock().unwrap();
  let seen: Vec<_> = kept
    .iter()
    .map(|r| (r.level, r.part.as_str(), r.message.as_str()))
    .collect();
  assert_eq!(
    seen,
    [
      (Level::Error, "files", "board.txt could not be saved"),
      (Level::Warning, "gpu", "the device was lost"),
      (Level::Info, "app", "opened garden.txt"),
      (Level::Detail, "input", "key 'A'"),
    ]
  );
  assert!(kept.windows(2).all(|w| w[0].after <= w[1].after));
}

#[test]
fn the_filter_decides_what_is_kept() {
  let _one = ONE_AT_A_TIME
    .lock()
    .unwrap_or_else(PoisonError::into_inner);
  let (filter, wrong) = Filter::parse("warning,input=detail,gpu=off");
  assert!(wrong.is_empty());
  let kept = collect(filter);
  assert!(!log::enabled(Level::Info, "app"));
  assert!(log::enabled(Level::Detail, "input"));
  assert!(!log::enabled(Level::Error, "gpu"));
  info!("app", "not kept");
  warning!("app", "kept");
  detail!("input", "kept");
  error!("gpu", "not kept");
  assert!(log::filter().keeps(Level::Warning, "app"));
  finish();
  let messages: Vec<_> = kept
    .lock()
    .unwrap()
    .iter()
    .map(|r| format!("{} {}", r.part, r.message))
    .collect();
  assert_eq!(messages, ["app kept", "input kept"]);
}

#[test]
fn a_filter_that_keeps_nothing_makes_no_message() {
  let _one = ONE_AT_A_TIME
    .lock()
    .unwrap_or_else(PoisonError::into_inner);
  let kept = collect(Filter::new(None));
  struct Costly;
  impl std::fmt::Display for Costly {
    fn fmt(
      &self,
      _: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
      panic!("a message no one keeps is not made");
    }
  }
  for level in Level::ALL {
    assert!(!log::enabled(level, "app"));
  }
  error!("app", "{}", Costly);
  finish();
  assert!(kept.lock().unwrap().is_empty());
}

#[test]
fn messages_from_many_threads_each_arrive_whole() {
  let _one = ONE_AT_A_TIME
    .lock()
    .unwrap_or_else(PoisonError::into_inner);
  let kept = collect(Filter::default());
  let threads: Vec<_> = (0..8)
    .map(|t| {
      std::thread::Builder::new()
        .name(format!("writer-{t}"))
        .spawn(move || {
          for i in 0..100 {
            info!("app", "thread {t} message {i}");
          }
        })
        .unwrap()
    })
    .collect();
  for thread in threads {
    thread.join().unwrap();
  }
  finish();
  let kept = kept.lock().unwrap();
  assert_eq!(kept.len(), 800);
  for t in 0..8 {
    let mine: Vec<_> = kept
      .iter()
      .filter(|r| r.thread.as_deref() == Some(&format!("writer-{t}")))
      .map(|r| r.message.clone())
      .collect();
    let expected: Vec<_> = (0..100)
      .map(|i| format!("thread {t} message {i}"))
      .collect();
    assert_eq!(mine, expected, "thread {t}'s messages, in order");
  }
}

/// What 10,000 `Info` lines cost through `info!` into a log file, and
/// what 10,000 messages nothing keeps cost. Run with
/// `cargo test -p dovetail-core --release --test log -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn measure_ten_thousand_lines() {
  let _one = ONE_AT_A_TIME
    .lock()
    .unwrap_or_else(PoisonError::into_inner);
  let dir = std::env::temp_dir()
    .join(format!("dovetail-log-measure-{}", std::process::id()));
  let file = log::LogFile::start(&dir, "measure").unwrap();
  let path = file.path().to_owned();
  dovetail_core::host::set_log_sink(Some(file.into_sink(false)));
  log::set_filter(Filter::default());
  for round in 0..3 {
    let started = std::time::Instant::now();
    for i in 0..10_000 {
      info!("app", "line {i} of round {round}, with some words after it");
    }
    let kept = started.elapsed();
    let started = std::time::Instant::now();
    for i in 0..10_000 {
      detail!("app", "line {i}, which nothing keeps");
    }
    let dropped = started.elapsed();
    println!(
      "round {round}: 10,000 kept lines in {kept:.1?} ({:.2?} each); \
       10,000 not kept in {dropped:.1?}",
      kept / 10_000
    );
  }
  finish();
  let size = std::fs::metadata(&path).unwrap().len();
  println!("file: {size} bytes");
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_capture_collects_every_level_and_the_sink_still_gets_what_it_keeps() {
  let _one = ONE_AT_A_TIME
    .lock()
    .unwrap_or_else(PoisonError::into_inner);
  let kept = collect(Filter::new(Some(Level::Warning)));
  let outer = log::capture();
  detail!("app", "one");
  {
    let inner = log::capture();
    warning!("app", "two");
    assert_eq!(inner.records().len(), 1);
    assert!(log::enabled(Level::Detail, "anything"));
  }
  info!("app", "three");
  // Another thread is not collected.
  std::thread::spawn(|| error!("app", "elsewhere"))
    .join()
    .unwrap();
  let collected: Vec<_> = outer
    .records()
    .into_iter()
    .map(|r| r.message)
    .collect();
  assert_eq!(collected, ["one", "two", "three"]);
  assert_eq!(outer.at_least(Level::Info).len(), 2);
  outer.clear();
  assert!(outer.records().is_empty());
  drop(outer);
  assert!(!log::enabled(Level::Detail, "app"));
  finish();
  let to_sink: Vec<_> = kept
    .lock()
    .unwrap()
    .iter()
    .map(|r| r.message.clone())
    .collect();
  assert_eq!(to_sink, ["two", "elsewhere"]);
}
