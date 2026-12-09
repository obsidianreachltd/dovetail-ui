//! Timers and tasks end with the component that started them (M36,
//! D0046): their callbacks never run once it is removed, so they may change
//! its state with `update`.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dovetail::log::Level;
use dovetail::prelude::*;
use dovetail::{Cancelled, Progress, Task, TaskEnd, spawn_task, with_owner};
use dovetail_testing::{TestUi, label};

thread_local! {
  /// How many times a timer's callback ran.
  static FIRED: Cell<u32> = const { Cell::new(0) };
  /// How many times a task's progress callback ran.
  static PROGRESS: Cell<u32> = const { Cell::new(0) };
  /// How many times a task's end callback ran.
  static ENDED: Cell<u32> = const { Cell::new(0) };
}

/// Set by the work once it sees it was cancelled.
static STOPPED: AtomicBool = AtomicBool::new(false);

fn counts() -> (u32, u32, u32) {
  (FIRED.get(), PROGRESS.get(), ENDED.get())
}

fn reset() {
  FIRED.set(0);
  PROGRESS.set(0);
  ENDED.set(0);
}

fn running() -> usize {
  dovetail::host::tasks_running()
}

/// Starts timers and a task from its buttons, and changes its own state
/// from their callbacks with `update`, as the guide's spacing check does.
#[component]
fn Checker() -> View {
  let shown = use_state(|| 0u32);
  let wait = move |_| {
    Task::after(
      Duration::from_millis(300),
      Callback::new(move |()| {
        FIRED.set(FIRED.get() + 1);
        shown.update(|n| *n += 1);
      }),
    );
  };
  let chain = move |_| {
    // A timer that starts a second one, which has the same owner.
    Task::after(
      Duration::from_millis(100),
      Callback::new(move |()| {
        FIRED.set(FIRED.get() + 1);
        shown.update(|n| *n += 1);
        Task::after(
          Duration::from_millis(100),
          Callback::new(move |()| {
            FIRED.set(FIRED.get() + 1);
            shown.update(|n| *n += 1);
          }),
        );
      }),
    );
  };
  let keep = move |_| {
    // Started with no owner, so it fires after the checker has gone.
    with_owner(None, || {
      Task::after(
        Duration::from_millis(300),
        Callback::new(|()| FIRED.set(FIRED.get() + 1)),
      )
    });
  };
  let work = move |_| {
    STOPPED.store(false, Ordering::SeqCst);
    spawn_task(
      |cx| -> Result<(), Cancelled> {
        loop {
          if cx.check().is_err() {
            STOPPED.store(true, Ordering::SeqCst);
            return Err(Cancelled);
          }
          cx.progress(0.5, "checking");
          std::thread::sleep(Duration::from_millis(2));
        }
      },
      Some(Callback::new(move |_: Progress| {
        PROGRESS.set(PROGRESS.get() + 1);
        shown.update(|n| *n += 1);
      })),
      Callback::new(move |_: TaskEnd<(), Cancelled>| {
        ENDED.set(ENDED.get() + 1);
        shown.update(|n| *n += 1);
      }),
    );
  };
  ui! {
    Column {
      Button { text: "Wait", on_click: wait }
      Button { text: "Chain", on_click: chain }
      Button { text: "Keep", on_click: keep }
      Button { text: "Work", on_click: work }
    }
  }
}

/// Shows a `Checker` until Close is pressed.
#[component]
fn Holder() -> View {
  let open = use_state(|| true);
  if open.get() {
    ui! {
      Column {
        Checker {}
        Button { text: "Close", on_click: move |_| open.set(false) }
      }
    }
  } else {
    ui! { Column {} }
  }
}

#[test]
fn a_timer_never_runs_after_its_component_is_removed() {
  reset();
  let mut ui = TestUi::new(ui! { Holder {} });
  ui.click(label("Wait"));
  assert_eq!(dovetail::host::timers_waiting(), 1);
  ui.advance(Duration::from_millis(100));
  ui.click(label("Close"));
  assert_eq!(dovetail::host::timers_waiting(), 0, "the timer ended");
  ui.advance(Duration::from_secs(1));
  assert_eq!(counts(), (0, 0, 0));
  assert!(ui.logged(Level::Warning).is_empty(), "nothing was logged");
}

#[test]
fn a_timer_runs_while_its_component_lives() {
  reset();
  let mut ui = TestUi::new(ui! { Holder {} });
  ui.click(label("Wait"));
  ui.advance(Duration::from_millis(400));
  assert_eq!(counts(), (1, 0, 0));
  assert_eq!(running(), 0);
}

#[test]
fn a_timer_started_by_a_timer_ends_with_the_same_component() {
  reset();
  let mut ui = TestUi::new(ui! { Holder {} });
  ui.click(label("Chain"));
  ui.advance(Duration::from_millis(150));
  assert_eq!(counts(), (1, 0, 0), "the first timer fired");
  assert_eq!(dovetail::host::timers_waiting(), 1, "the second waits");
  ui.click(label("Close"));
  ui.advance(Duration::from_secs(1));
  assert_eq!(counts(), (1, 0, 0), "the second never fired");
  assert_eq!(running(), 0);
}

#[test]
fn a_timer_with_no_owner_runs_after_the_component_is_removed() {
  reset();
  let mut ui = TestUi::new(ui! { Holder {} });
  ui.click(label("Keep"));
  ui.click(label("Close"));
  assert_eq!(dovetail::host::timers_waiting(), 1);
  ui.advance(Duration::from_millis(400));
  assert_eq!(counts(), (1, 0, 0));
}

#[test]
fn a_timer_started_outside_any_component_runs_as_before() {
  reset();
  let mut ui = TestUi::new(ui! { Holder {} });
  Task::after(
    Duration::from_millis(300),
    Callback::new(|()| FIRED.set(FIRED.get() + 1)),
  );
  ui.click(label("Close"));
  ui.advance(Duration::from_millis(400));
  assert_eq!(counts(), (1, 0, 0));
}

#[test]
fn a_task_never_calls_back_after_its_component_is_removed() {
  reset();
  let mut ui = TestUi::new(ui! { Holder {} });
  ui.click(label("Work"));
  ui.wait_until("progress", |_| PROGRESS.get() > 0);
  let seen = PROGRESS.get();
  ui.click(label("Close"));
  assert_eq!(running(), 0, "the task ended with its component");
  // The work sees it was cancelled, and stops.
  let start = std::time::Instant::now();
  while !STOPPED.load(Ordering::SeqCst) {
    assert!(
      start.elapsed() < Duration::from_secs(10),
      "the work stopped"
    );
    std::thread::sleep(Duration::from_millis(5));
  }
  dovetail::host::run_task_messages();
  ui.update();
  assert_eq!(counts(), (0, seen, 0), "no progress or end came after");
  assert!(ui.logged(Level::Warning).is_empty(), "nothing was logged");
}

#[test]
fn a_task_started_outside_any_component_runs_to_its_end() {
  reset();
  let mut ui = TestUi::new(ui! { Holder {} });
  let task = spawn_task(
    |_| Ok::<_, Cancelled>(7),
    None,
    Callback::new(|end: TaskEnd<i32, Cancelled>| {
      assert_eq!(end, TaskEnd::Done(7));
      ENDED.set(ENDED.get() + 1);
    }),
  );
  ui.click(label("Close"));
  ui.run_tasks();
  assert!(!task.is_running());
  assert_eq!(counts(), (0, 0, 1));
}

thread_local! {
  /// A handle kept outside its component, as a menu or a tray icon might.
  static KEPT: Cell<Option<Signal<u32>>> = const { Cell::new(None) };
}

#[component]
fn Keeper() -> View {
  let count = use_state(|| 0u32);
  KEPT.set(Some(count));
  ui! { Column {} }
}

#[component]
fn KeeperHolder() -> View {
  let open = use_state(|| true);
  if open.get() {
    ui! {
      Column {
        Keeper {}
        Button { text: "Close", on_click: move |_| open.set(false) }
      }
    }
  } else {
    ui! { Column {} }
  }
}

#[test]
fn a_late_change_to_state_that_has_gone_is_logged_not_a_panic() {
  let mut ui = TestUi::new(ui! { KeeperHolder {} });
  let count = KEPT.get().unwrap();
  count.update(|n| *n += 1);
  assert!(ui.logged(Level::Warning).is_empty());
  ui.click(label("Close"));
  count.update(|n| *n += 1);
  let warnings = ui.logged(Level::Warning);
  assert_eq!(warnings.len(), 1, "{warnings:?}");
  assert_eq!(warnings[0].part, "state");
  assert!(
    warnings[0].message.contains("late_callbacks.rs:"),
    "names where the change was made: {}",
    warnings[0].message
  );
}
