//! D0055: the system's own request to quit, as Quit in the Dock's menu and
//! logging out send it on macOS. Elsewhere no system asks, and the
//! program asks itself in the same way.
//!
//! Each case runs in a copy of this program, as it ends with the case.
//!
//! `cargo test -p dovetail-testing --features windows --test quit --
//! --ignored`

use std::cell::Cell;
use std::process::{Command, ExitCode};
use std::time::Duration;

use dovetail::desktop::{
  Application, Context, ExitPolicy, Frame, WindowId, run,
};
use dovetail::prelude::*;
use dovetail_core::{CloseGuard, Element, ElementKind, Window};

/// What a copy prints when its window is asked, when its components are
/// removed, and when `run` returns.
const ASK: &str = "window asked";
const REMOVED: &str = "components removed";
const RETURNED: &str = "run returned";

thread_local! {
  static GUARD: Cell<Option<CloseGuard>> = const { Cell::new(None) };
  static ASKED: Cell<u32> = const { Cell::new(0) };
  static CLEAN: Cell<bool> = const { Cell::new(false) };
}

/// Says when the component that holds it is removed.
struct Held;

impl Drop for Held {
  fn drop(&mut self) {
    println!("{REMOVED}");
  }
}

#[component]
fn Work() -> View {
  let guard = use_state(CloseGuard::new).get();
  let _held = use_state(|| std::rc::Rc::new(Held));
  GUARD.set(Some(guard));
  let content: View = Element::new(ElementKind::Column)
    .close_guard(
      guard,
      Callback::new(move |()| {
        ASKED.set(ASKED.get() + 1);
        println!("{ASK}");
        if CLEAN.get() {
          guard.close_now();
        }
      }),
    )
    .children([ui! { Text { value: "Work" } }])
    .into();
  ui! { Window { title: "Work", size: (300.0, 200.0), { content } } }
}

/// Asks the system to quit, once with work to keep and once without.
struct Driver {
  logging_out: bool,
  step: u32,
}

impl Driver {
  fn wait(
    &self,
    cx: &mut Context<'_>,
  ) {
    cx.wake_after(Duration::from_millis(50));
  }
}

impl Application for Driver {
  fn started(
    &mut self,
    cx: &mut Context<'_>,
  ) {
    // As `run_windows` does on macOS: only a quit ends it.
    cx.set_exit_policy(ExitPolicy::KeepRunning);
    cx.set_root(ui! { Work {} });
    self.wait(cx);
  }

  fn draw(
    &mut self,
    _: &mut Context<'_>,
    _: WindowId,
    _: &mut Frame,
  ) {
  }

  fn woke(
    &mut self,
    cx: &mut Context<'_>,
  ) {
    let open = cx.window_count() == 1;
    match self.step {
      0 if open && GUARD.get().is_some() => {
        cx.quit_from_system(self.logging_out);
        self.step = 1;
      },
      1 if ASKED.get() == 1 => {
        assert!(open, "the window stays open while it asks");
        GUARD.get().expect("built").keep_open();
        self.step = 2;
      },
      2 => {
        assert!(open, "the window stays open after Cancel");
        CLEAN.set(true);
        cx.quit_from_system(self.logging_out);
        self.step = 3;
      },
      _ => {},
    }
    self.wait(cx);
  }
}

/// Runs one case in this process.
fn case(logging_out: bool) {
  run(Driver { logging_out, step: 0 }).expect("the application ran");
  println!("{RETURNED}");
}

/// Runs one case in a copy of this program, for half a minute at most.
fn check(name: &str) -> Result<(), String> {
  let program = std::env::current_exe().map_err(|e| e.to_string())?;
  let mut child = Command::new(program)
    .arg(name)
    .stdout(std::process::Stdio::piped())
    .spawn()
    .map_err(|e| e.to_string())?;
  let mut ended = None;
  for _ in 0..300 {
    ended = child.try_wait().map_err(|e| e.to_string())?;
    if ended.is_some() {
      break;
    }
    std::thread::sleep(Duration::from_millis(100));
  }
  if ended.is_none() {
    let _ = child.kill();
  }
  let out = child
    .wait_with_output()
    .map_err(|e| e.to_string())?;
  let text = String::from_utf8_lossy(&out.stdout);
  if ended.is_none() {
    return Err(format!("it did not end; it printed {text:?}"));
  }
  if out.status.code() != Some(0) {
    return Err(format!("it ended with {}", out.status));
  }
  if text.matches(ASK).count() != 2 {
    return Err(format!("each request asks the window once: {text:?}"));
  }
  if text.matches(REMOVED).count() != 1 {
    return Err(format!("its components were not removed: {text:?}"));
  }
  // When the user logs out of macOS, the system ends the process.
  let returns = name != "log-out" || !cfg!(target_os = "macos");
  if text.contains(RETURNED) != returns {
    return Err(format!("`run` returned, or did not: {text:?}"));
  }
  Ok(())
}

fn main() -> ExitCode {
  let args: Vec<String> = std::env::args().skip(1).collect();
  match args.first().map(String::as_str) {
    Some("quit") => case(false),
    Some("log-out") => case(true),
    _ if args.iter().any(|a| a == "--ignored") => {
      let mut failed = false;
      for name in ["quit", "log-out"] {
        match check(name) {
          Ok(()) => println!("test {name} ... ok"),
          Err(e) => {
            println!("test {name} ... FAILED: {e}");
            failed = true;
          },
        }
      }
      return ExitCode::from(u8::from(failed));
    },
    _ => println!("ignored: run with --ignored, as it opens windows"),
  }
  ExitCode::SUCCESS
}
