//! Catching a panic on the UI thread (M29, D0045).
//!
//! winit calls [`Caught`], which runs each of the [`Runner`]'s methods
//! inside `catch_unwind`, so no unwinding crosses winit or the system's own
//! code. A panic is kept, the loop is told to end, and no more of the
//! application's code runs. This also stops winit on Windows waiting for
//! ever after a panic in a timer.
//!
//! Once the loop has ended, [`end_after_panic`] runs the rescues, writes
//! the report beside the log, and ends the program, dropping nothing.

use std::any::Any;
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use dovetail_core::PanicReport;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::ActiveEventLoop;

use super::{Application, Runner, UserEvent};

/// What a panic was given.
pub(super) type Payload = Box<dyn Any + Send>;

/// The [`Runner`], with each method it gives winit run inside
/// `catch_unwind`.
pub(super) struct Caught<'r, A: Application>(pub(super) &'r mut Runner<A>);

thread_local! {
  /// Whether one of the runner's methods is running.
  static HANDLING: Cell<bool> = const { Cell::new(false) };
}

/// True while an event is being handled, as when a system dialog runs a
/// loop of its own: winit then holds back events.
pub(super) fn handling() -> bool {
  HANDLING.get()
}

impl<A: Application> Caught<'_, A> {
  /// Runs `work`, unless a panic has happened already. A panic is kept in
  /// the runner, and the loop told to end.
  fn guard(
    &mut self,
    event_loop: &ActiveEventLoop,
    work: impl FnOnce(&mut Runner<A>),
  ) {
    if self.0.panicked.is_some() {
      event_loop.exit();
      return;
    }
    let runner = &mut *self.0;
    HANDLING.set(true);
    let done = catch_unwind(AssertUnwindSafe(|| work(runner)));
    HANDLING.set(false);
    if let Err(payload) = done {
      self.0.panicked = Some(payload);
      // The loop cannot end while the system waits for an answer.
      self.0.shell.give_up_quit();
      event_loop.exit();
    }
  }
}

impl<A: Application> ApplicationHandler<UserEvent> for Caught<'_, A> {
  fn new_events(
    &mut self,
    event_loop: &ActiveEventLoop,
    cause: StartCause,
  ) {
    self.guard(event_loop, |r| r.new_events(event_loop, cause));
  }

  fn resumed(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    self.guard(event_loop, |r| r.resumed(event_loop));
  }

  fn user_event(
    &mut self,
    event_loop: &ActiveEventLoop,
    event: UserEvent,
  ) {
    self.guard(event_loop, |r| r.user_event(event_loop, event));
  }

  fn window_event(
    &mut self,
    event_loop: &ActiveEventLoop,
    id: winit::window::WindowId,
    event: WindowEvent,
  ) {
    self.guard(event_loop, |r| r.window_event(event_loop, id, event));
  }

  fn about_to_wait(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    self.guard(event_loop, |r| r.about_to_wait(event_loop));
  }

  fn exiting(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    self.guard(event_loop, |r| r.exiting(event_loop));
  }
}

/// Ends the program after a panic on the UI thread: runs the rescues,
/// writes the report beside the log, and exits with code 101, as a panic
/// does. Windows, the GPU and the application are not dropped: their state
/// is not to be trusted, and dropping a GPU that never drew can end the
/// process on Windows (issue #34).
pub(super) fn end_after_panic<A: Application>(
  runner: &mut Runner<A>,
  payload: &Payload,
) -> ! {
  let report = dovetail_core::host::take_panic_report().unwrap_or_else(|| {
    // Another hook replaced the desktop's: only the message is known.
    PanicReport {
      message: dovetail_core::host::payload_text(payload.as_ref()),
      place: "an unknown place".to_owned(),
      thread: std::thread::current().name().map(str::to_owned),
      backtrace: "not kept".to_owned(),
    }
  });
  let saved = dovetail_core::host::run_rescues();
  let gpu = catch_unwind(AssertUnwindSafe(|| {
    runner.shell.gpu.as_ref().map(|gpu| {
      let info = gpu.adapter_info();
      format!("{} ({:?})", info.name, info.backend)
    })
  }))
  .ok()
  .flatten();
  let first = dovetail_core::identity().map_or_else(
    || {
      format!(
        "Dovetail {}, {} {}, process {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::process::id()
      )
    },
    |identity| crate::logging::first_line(&identity),
  );
  let text = report_text(&first, gpu.as_deref(), &report, &saved);
  match dovetail_core::log::folder() {
    Some(dir) => match dovetail_core::log::write_crash_report(&dir, &text) {
      Ok(path) => {
        dovetail_core::error!(
          "panic",
          "the program ended; its report is in {}",
          path.display()
        );
      },
      Err(e) => {
        dovetail_core::error!(
          "panic",
          "the report could not be written in {}: {e}\n{text}",
          dir.display()
        );
      },
    },
    // No identity, so no folder: the report goes to the log alone.
    None => dovetail_core::error!("panic", "the program ended:\n{text}"),
  }
  crate::platform::end_now(101)
}

/// A panic's report, as written to its file. It holds what the panic
/// said and where, what the rescues saved, and the program, the system and
/// the GPU, but nothing of the user's work.
fn report_text(
  first: &str,
  gpu: Option<&str>,
  report: &PanicReport,
  saved: &[String],
) -> String {
  let thread = report
    .thread
    .as_deref()
    .map_or_else(String::new, |t| format!(", on the thread \"{t}\""));
  let saved = if saved.is_empty() {
    "Nothing was saved before it ended.".to_owned()
  } else {
    let lines: Vec<String> = saved.iter().map(|s| format!("- {s}")).collect();
    format!("Saved before it ended:\n{}", lines.join("\n"))
  };
  format!(
    "{first}\nGPU: {}\n\nThe program panicked at {}{thread}:\n{}\n\n{saved}\n\n\
     The calls that led to it:\n{}\n",
    gpu.unwrap_or("none"),
    report.place,
    report.message,
    report.backtrace.trim_end()
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_report_says_what_happened_and_what_was_saved() {
    let report = PanicReport {
      message: "index out of bounds".into(),
      place: "src/board.rs:12:5".into(),
      thread: Some("main".into()),
      backtrace: "   0: board::place\n".into(),
    };
    let text = report_text(
      "Board Editor 0.1.0, Dovetail 0.1.0, windows x86_64, process 7",
      Some("Test GPU (Vulkan)"),
      &report,
      &["a recovery copy of a Board was written".into()],
    );
    assert_eq!(
      text,
      "Board Editor 0.1.0, Dovetail 0.1.0, windows x86_64, process 7\n\
       GPU: Test GPU (Vulkan)\n\n\
       The program panicked at src/board.rs:12:5, on the thread \"main\":\n\
       index out of bounds\n\n\
       Saved before it ended:\n\
       - a recovery copy of a Board was written\n\n\
       The calls that led to it:\n   0: board::place\n"
    );
    let none = report_text("x", None, &report, &[]);
    assert!(none.contains("GPU: none"), "{none}");
    assert!(
      none.contains("Nothing was saved before it ended."),
      "{none}"
    );
  }
}
