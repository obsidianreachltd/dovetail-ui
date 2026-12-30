//! The event loop driven a step at a time, for tests that use real
//! windows (M20, decision D0026).
//!
//! winit allows one event loop for each process, and on macOS it must run
//! on the main thread. A test program made with `harness = false` makes
//! one [`Pumped`] loop in `main`, and its tests take turns with it. Each
//! test asks for work to be done with a [`Context`], and waits by pumping
//! the loop: the work runs the next time the loop goes round, before it
//! waits, so the test keeps control between steps.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use winit::event::WindowEvent;
use winit::event_loop::EventLoop;
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};

use super::{
  Application, Context, Error, Runner, UserEvent, caught::Caught, finish,
  lifecycle, start,
};

/// How long one step of the loop may wait for events.
const STEP: Duration = Duration::from_millis(5);

/// The application a pumped loop runs: it does nothing of its own.
struct Nothing;

impl Application for Nothing {
  fn started(
    &mut self,
    _: &mut Context<'_>,
  ) {
  }

  fn draw(
    &mut self,
    _: &mut Context<'_>,
    _: super::WindowId,
    _: &mut super::Frame,
  ) {
  }
}

/// An event loop that a test drives one step at a time.
///
/// Closing the last window does not end it, so one loop serves every test
/// in a program. The clipboard is kept in memory, and there are no native
/// menus or file dialogs, so a test reaches nothing outside its windows.
pub struct Pumped {
  event_loop: EventLoop<UserEvent>,
  runner: Runner<Nothing>,
  _tasks: lifecycle::TaskWaker,
}

impl std::fmt::Debug for Pumped {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("Pumped").finish_non_exhaustive()
  }
}

impl Pumped {
  /// Makes the event loop. A process may make only one, and on macOS only
  /// on the main thread.
  ///
  /// # Errors
  ///
  /// [`Error::EventLoop`] when the event loop cannot be made, as when one has
  /// been made already.
  pub fn new() -> Result<Self, Error> {
    let event_loop = EventLoop::<UserEvent>::with_user_event()
      .build()
      .map_err(Error::from)?;
    let (shell, tasks) = start(&event_loop, true);
    let runner = Runner {
      app: Nothing,
      shell,
      started: false,
      queued: Vec::new(),
      panicked: None,
    };
    Ok(Self { event_loop, runner, _tasks: tasks })
  }

  /// Lets the loop go round once, waiting a few milliseconds at most for
  /// events.
  ///
  /// # Errors
  ///
  /// [`Error::Ended`] when the event loop has ended.
  pub fn pump(&mut self) -> Result<(), Error> {
    let status = self
      .event_loop
      .pump_app_events(Some(STEP), &mut Caught(&mut self.runner));
    // A panic caught in the loop goes on in the test, which then fails as
    // it would have without the loop (M29).
    if let Some(payload) = self.runner.panicked.take() {
      std::panic::resume_unwind(payload);
    }
    match status {
      PumpStatus::Continue => Ok(()),
      PumpStatus::Exit(code) => Err(Error::Ended(code)),
    }
  }

  /// Runs `work` with a [`Context`] the next time the loop goes round, and
  /// returns what it gives.
  ///
  /// # Errors
  ///
  /// [`Error::Ended`] when the event loop ends, and [`Error::Stalled`] when
  /// it goes round many times without doing the work.
  pub fn with<R: 'static>(
    &mut self,
    work: impl FnOnce(&mut Context<'_>) -> R + 'static,
  ) -> Result<R, Error> {
    let slot = Rc::new(RefCell::new(None));
    let out = Rc::clone(&slot);
    self.runner.queued.push(Box::new(move |cx| {
      *out.borrow_mut() = Some(work(cx));
    }));
    // The work runs before the loop waits, so one or two turns do it.
    for _ in 0..1000 {
      self.pump()?;
      if let Some(result) = slot.borrow_mut().take() {
        return Ok(result);
      }
    }
    Err(Error::Stalled)
  }
}

/// Whether `event` is from the real mouse. A test's windows ignore it: the
/// mouse may be over one by chance, and its wheel would zoom or scroll
/// what the test is working on.
pub(super) fn is_mouse(event: &WindowEvent) -> bool {
  matches!(
    event,
    WindowEvent::CursorMoved { .. }
      | WindowEvent::CursorEntered { .. }
      | WindowEvent::CursorLeft { .. }
      | WindowEvent::MouseInput { .. }
      | WindowEvent::MouseWheel { .. }
      | WindowEvent::PinchGesture { .. }
  )
}

impl Drop for Pumped {
  fn drop(&mut self) {
    finish(&mut self.runner);
  }
}

#[cfg(test)]
mod tests {
  use winit::dpi::PhysicalPosition;
  use winit::event::{
    DeviceId, ElementState, MouseButton, MouseScrollDelta, TouchPhase,
  };

  use super::*;

  #[test]
  fn the_real_mouse_is_told_from_other_events() {
    let device_id = DeviceId::dummy();
    for mouse in [
      WindowEvent::CursorMoved {
        device_id,
        position: PhysicalPosition::new(1.0, 1.0),
      },
      WindowEvent::CursorEntered { device_id },
      WindowEvent::CursorLeft { device_id },
      WindowEvent::MouseInput {
        device_id,
        state: ElementState::Pressed,
        button: MouseButton::Left,
      },
      WindowEvent::MouseWheel {
        device_id,
        delta: MouseScrollDelta::LineDelta(0.0, 1.0),
        phase: TouchPhase::Moved,
      },
      WindowEvent::PinchGesture {
        device_id,
        delta: 0.1,
        phase: TouchPhase::Moved,
      },
    ] {
      assert!(is_mouse(&mouse), "{mouse:?}");
    }
    for other in [
      WindowEvent::RedrawRequested,
      WindowEvent::CloseRequested,
      WindowEvent::Focused(true),
    ] {
      assert!(!is_mouse(&other), "{other:?}");
    }
  }
}
