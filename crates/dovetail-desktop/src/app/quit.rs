//! Quitting the whole application (M19, D0055).
//!
//! Each window's close guard is asked, one after another, and nothing
//! closes until all have agreed. So a user who cancels at the last question
//! still has every window. When all agree, the application ends as it does
//! after its last window.
//!
//! On macOS the system's Quit is answered with "cancel", and the
//! application ends itself, so [`run`](super::run) returns. When the user
//! logs out that answer would stop the log-out, so the system waits
//! instead, until the windows agree or one of them asks the user something.

use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::WindowId as WinitId;

use super::{Application, Runner, Shell, UserEvent, WindowId, caught};
use crate::platform::{OnQuit, QuitAnswer};

/// A request to quit that is not settled yet.
#[derive(Debug, Default)]
pub(super) struct Quit {
  /// The window whose guard has asked its user something.
  waiting: Option<WinitId>,
  /// Windows that agreed after asking their user. They are not asked
  /// again. A window that agreed at once is asked again after each
  /// question, as its user may have changed something meanwhile.
  answered: Vec<WinitId>,
  /// The system waits for the answer, as it does when logging out.
  system_waits: bool,
}

/// How an application that every window lets quit comes to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Quitting {
  /// The event loop ends, and `run` returns. A test's loop goes on.
  ByLoop,
  /// The system ends the process, as it is logging out.
  BySystem,
}

/// Passes the system's requests to quit to the event loop.
pub(super) fn answer(proxy: EventLoopProxy<UserEvent>) -> OnQuit {
  Box::new(move |logging_out| {
    // While an event is handled, as while a system dialog is open, the
    // loop cannot answer, so waiting for it would never end.
    let system_waits = logging_out && !caught::handling();
    match proxy.send_event(UserEvent::Quit { system_waits }) {
      Err(_) => QuitAnswer::Now,
      Ok(()) if system_waits => QuitAnswer::Wait,
      Ok(()) => QuitAnswer::Cancel,
    }
  })
}

impl Shell {
  /// Forgets a request to quit: the application goes on.
  pub(super) fn give_up_quit(&mut self) {
    if self
      .quit
      .take()
      .is_some_and(|quit| quit.system_waits)
    {
      crate::platform::answer_quit(false);
    }
  }

  /// A window that agreed to quit and is used again is asked again. Tests
  /// leave this out: their windows gain focus late, or by chance.
  pub(super) fn used_while_quitting(
    &mut self,
    id: WinitId,
  ) {
    if let Some(quit) = &mut self.quit
      && !self.pumped
    {
      quit.answered.retain(|w| *w != id);
    }
  }

  /// The windows in the order they are asked: the one in front first, and
  /// the others as they were opened.
  fn windows_to_ask(&self) -> Vec<WinitId> {
    let mut ids: Vec<WinitId> = self.windows.keys().copied().collect();
    ids.sort_by_key(|id| (!self.windows[id].window.has_focus(), *id));
    ids
  }

  /// Asks each window that has not agreed yet. True when all agree now;
  /// false when one asks its user something, or the quit is given up.
  fn all_agree(&mut self) -> bool {
    for id in self.windows_to_ask() {
      let Some(quit) = &self.quit else {
        return false;
      };
      let Some((guard, _)) = self.guard_of(id) else {
        continue;
      };
      if quit.answered.contains(&id) {
        continue;
      }
      // Its question could not be answered while a modal window blocks it.
      if let Some(modal) = self.blocker(id) {
        self.bring_to_front(modal);
        self.give_up_quit();
        return false;
      }
      self.ask_guard(id);
      if dovetail_core::host::take_close_request(guard) {
        continue;
      }
      self.bring_to_front(id);
      if let Some(quit) = &mut self.quit {
        quit.waiting = Some(id);
        // The user can answer only once the system stops waiting.
        if std::mem::take(&mut quit.system_waits) {
          crate::platform::answer_quit(false);
        }
      }
      return false;
    }
    true
  }
}

impl<A: Application> Runner<A> {
  /// Asks every window whether the application may quit. Asked while a
  /// quit waits, it asks again.
  pub(super) fn quit(
    &mut self,
    event_loop: &ActiveEventLoop,
    system_waits: bool,
  ) {
    if self.shell.quitting.is_some() && !self.shell.pumped {
      return;
    }
    let quit = self.shell.quit.get_or_insert_default();
    quit.waiting = None;
    quit.system_waits |= system_waits;
    self.ask_to_quit(event_loop);
  }

  /// Goes on with a quit once the window it waits for has answered.
  pub(super) fn go_on_quitting(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    let kept = dovetail_core::host::take_kept_open();
    let Some(id) = self.shell.quit.as_ref().and_then(|q| q.waiting) else {
      return;
    };
    if let Some((guard, _)) = self.shell.guard_of(id) {
      if dovetail_core::host::take_close_request(guard) {
        if let Some(quit) = &mut self.shell.quit {
          quit.answered.push(id);
        }
      } else {
        if kept.contains(&guard) {
          self.shell.give_up_quit();
        }
        return;
      }
    }
    // It agreed, or it has gone.
    if let Some(quit) = &mut self.shell.quit {
      quit.waiting = None;
    }
    self.ask_to_quit(event_loop);
  }

  fn ask_to_quit(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    if !self.shell.all_agree() {
      return;
    }
    let system_waits = self
      .shell
      .quit
      .as_ref()
      .is_some_and(|q| q.system_waits);
    self.shell.quitting = Some(if system_waits {
      Quitting::BySystem
    } else {
      Quitting::ByLoop
    });
    // The application has the last word on the windows it opened itself.
    // The first goes last, as closing it closes those components opened.
    let mut own: Vec<WinitId> = self
      .shell
      .windows
      .iter()
      .filter(|(_, e)| e.hosted.is_none())
      .map(|(id, _)| *id)
      .collect();
    own.sort_by_key(|id| self.shell.primary == Some(*id));
    for id in &own {
      self.app.close_requested(
        &mut Self::context(&mut self.shell, event_loop),
        WindowId(*id),
      );
    }
    if own
      .iter()
      .any(|id| self.shell.windows.contains_key(id))
    {
      self.shell.quitting = None;
      self.shell.give_up_quit();
      return;
    }
    self.shell.quit = None;
    if self.shell.pumped {
      // The loop goes on for the next test, so the components go here.
      self.shell.root = None;
      self.shell.serve_host(event_loop);
      self.shell.close_hosted();
    } else if system_waits {
      crate::platform::answer_quit(true);
    } else {
      event_loop.exit();
    }
  }
}
