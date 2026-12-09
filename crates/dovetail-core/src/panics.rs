//! What happens when the program panics (D0045): rescues that save what
//! they can, and a hook that keeps a report of the panic.
//!
//! The desktop catches a panic on the UI thread, runs the rescues, writes
//! the report beside the log and ends the program. Rescues are registered
//! by the crates that hold the user's work, such as `dovetail-documents`.

use std::any::Any;
use std::backtrace::Backtrace;
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, PanicHookInfo};
use std::rc::Rc;
use std::sync::Once;

type RescueFn = Rc<dyn Fn() -> Option<String>>;

thread_local! {
  static RESCUES: RefCell<Vec<(u64, RescueFn)>> = const { RefCell::new(Vec::new()) };
  static NEXT: Cell<u64> = const { Cell::new(0) };
  static REPORT: RefCell<Option<PanicReport>> = const { RefCell::new(None) };
}

/// Registers `rescue`, which runs if the program panics on this thread, the
/// UI thread, before it ends. It saves what it can, such as a recovery copy
/// of a document, and returns a short note for the panic's report, such as
/// "a recovery copy of a Board was written", or `None` when it had nothing
/// to save. The note must hold nothing of the user's work.
///
/// The state the rescue reads may have been in the middle of a change when
/// the panic happened, so it reads with `try_` methods, such as
/// [`Signal::try_map`](crate::Signal::try_map), and gives up when they
/// fail. A rescue that panics stops only itself.
///
/// The rescue is kept while the returned [`Rescue`] lives.
///
/// ```
/// let rescue = dovetail_core::on_panic(|| Some("nothing to save".into()));
/// assert_eq!(dovetail_core::host::run_rescues(), ["nothing to save"]);
/// drop(rescue);
/// assert!(dovetail_core::host::run_rescues().is_empty());
/// ```
pub fn on_panic(rescue: impl Fn() -> Option<String> + 'static) -> Rescue {
  let id = NEXT.get();
  NEXT.set(id + 1);
  RESCUES.with_borrow_mut(|r| r.push((id, Rc::new(rescue))));
  Rescue { id }
}

/// A rescue registered with [`on_panic`]. Dropping it removes the rescue.
#[must_use = "the rescue is removed when this is dropped"]
#[derive(Debug)]
pub struct Rescue {
  id: u64,
}

impl Drop for Rescue {
  fn drop(&mut self) {
    let id = self.id;
    // The thread may be ending, or the rescues running.
    let _ = RESCUES.try_with(|r| {
      if let Ok(mut r) = r.try_borrow_mut() {
        r.retain(|(i, _)| *i != id);
      }
    });
  }
}

/// Runs every rescue registered on this thread, oldest first, each inside
/// its own `catch_unwind`, and returns their notes. The desktop calls it
/// after a panic; a test calls it to check what its rescues save.
pub fn run_rescues() -> Vec<String> {
  let rescues: Vec<RescueFn> =
    RESCUES.with_borrow(|r| r.iter().map(|(_, f)| Rc::clone(f)).collect());
  rescues
    .into_iter()
    .filter_map(|rescue| {
      std::panic::catch_unwind(AssertUnwindSafe(|| rescue()))
        .unwrap_or_else(|_| Some("a rescue panicked".to_owned()))
    })
    .collect()
}

/// What the panic hook kept of a panic.
#[derive(Clone, Debug)]
pub struct PanicReport {
  /// The panic's message.
  pub message: String,
  /// Where it happened, as `file:line:column`.
  pub place: String,
  /// The thread's name, if it has one.
  pub thread: Option<String>,
  /// The calls that led to it.
  pub backtrace: String,
}

/// Installs the panic hook, once. It keeps the hook already there and
/// calls it too. For a panic on any thread it logs an error under the
/// `panic` part, the backtrace as information, and keeps a
/// [`PanicReport`] for [`take_panic_report`] on that thread. It touches no
/// application state.
pub fn install_panic_hook() {
  static INSTALLED: Once = Once::new();
  INSTALLED.call_once(|| {
    let earlier = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
      keep_report(info);
      earlier(info);
    }));
  });
}

fn keep_report(info: &PanicHookInfo<'_>) {
  let message = payload_text(info.payload());
  let place = info
    .location()
    .map_or_else(|| "an unknown place".to_owned(), ToString::to_string);
  let thread = std::thread::current().name().map(str::to_owned);
  let backtrace = Backtrace::force_capture().to_string();
  crate::error!("panic", "panicked at {place}: {message}");
  crate::info!("panic", "the calls that led to it:\n{backtrace}");
  let report = PanicReport { message, place, thread, backtrace };
  // The thread may be ending; the first report is the one that counts.
  let _ = REPORT.try_with(|r| {
    if let Ok(mut r) = r.try_borrow_mut()
      && r.is_none()
    {
      *r = Some(report);
    }
  });
}

/// The report the hook kept of the first panic on this thread since the
/// last call, if there was one.
pub fn take_panic_report() -> Option<PanicReport> {
  REPORT.with_borrow_mut(Option::take)
}

/// A panic's message, from what `panic!` was given.
pub fn payload_text(payload: &(dyn Any + Send)) -> String {
  if let Some(s) = payload.downcast_ref::<&str>() {
    (*s).to_owned()
  } else if let Some(s) = payload.downcast_ref::<String>() {
    s.clone()
  } else {
    "a panic with no message".to_owned()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn rescues_run_in_order_and_one_that_panics_stops_only_itself() {
    let _a = on_panic(|| Some("first".into()));
    let _b = on_panic(|| panic!("a broken rescue"));
    let _c = on_panic(|| None);
    let _d = on_panic(|| Some("last".into()));
    assert_eq!(run_rescues(), ["first", "a rescue panicked", "last"]);
  }

  #[test]
  fn a_rescue_dropped_while_rescues_run_does_not_panic() {
    let inner = Rc::new(RefCell::new(None::<Rescue>));
    let held = Rc::clone(&inner);
    *inner.borrow_mut() = Some(on_panic(move || {
      held.borrow_mut().take();
      Some("dropped itself".into())
    }));
    assert_eq!(run_rescues(), ["dropped itself"]);
  }

  #[test]
  fn the_hook_keeps_the_first_report_on_its_thread() {
    install_panic_hook();
    let report = std::thread::Builder::new()
      .name("panicking".into())
      .spawn(|| {
        let _ = std::panic::catch_unwind(|| panic!("the first: {}", 1));
        let _ = std::panic::catch_unwind(|| panic!("the second"));
        take_panic_report()
      })
      .unwrap()
      .join()
      .unwrap()
      .expect("a report");
    assert_eq!(report.message, "the first: 1");
    assert!(report.place.contains("panics.rs"), "{}", report.place);
    assert_eq!(report.thread.as_deref(), Some("panicking"));
    assert!(!report.backtrace.is_empty());
    assert!(
      take_panic_report().is_none(),
      "kept for its own thread only"
    );
  }
}
