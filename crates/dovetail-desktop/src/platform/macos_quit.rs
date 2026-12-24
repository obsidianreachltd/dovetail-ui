//! Quitting on macOS (M19, D0055), through the Objective-C runtime in
//! `libobjc` (D0013).
//!
//! AppKit ends a program that is told to quit with `exit`, so the event
//! loop never returns and nothing asks about unsaved work. winit owns the
//! application's delegate and does not answer
//! `applicationShouldTerminate:`, so that method is added to its class.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_void};

use super::macos_windows::{sel, send_id};
use super::{OnQuit, QuitAnswer};

type Id = *mut c_void;
type Sel = *const c_void;

/// `NSTerminateCancel`, `NSTerminateNow` and `NSTerminateLater`.
const CANCEL: usize = 0;
const NOW: usize = 1;
const LATER: usize = 2;

/// `kAEQuitReason`: why the system asks, in its quit event. Only logging
/// out, restarting and shutting down give a reason.
const QUIT_REASON: u32 = u32::from_be_bytes(*b"why?");

#[link(name = "objc")]
unsafe extern "C" {
  fn objc_getClass(name: *const c_char) -> Id;
  fn objc_msgSend();
  fn object_getClass(object: Id) -> Id;
  fn class_addMethod(
    class: Id,
    name: Sel,
    imp: *const c_void,
    types: *const c_char,
  ) -> i8;
}

thread_local! {
  static QUIT: RefCell<Option<OnQuit>> = const { RefCell::new(None) };
}

/// The shared `NSApplication`.
fn application() -> Id {
  // SAFETY: the class name is a valid C string, and
  // `+[NSApplication sharedApplication]` takes nothing and returns an
  // object that lives as long as the process.
  unsafe {
    send_id(
      objc_getClass(c"NSApplication".as_ptr()),
      c"sharedApplication",
    )
  }
}

/// True when the event being handled is the system's quit event with a
/// reason, as when the user logs out.
fn logging_out() -> bool {
  // SAFETY: `+[NSAppleEventManager sharedAppleEventManager]` and
  // `-currentAppleEvent` take nothing and return objects, the second null
  // when no event is handled. `-attributeDescriptorForKeyword:` takes a
  // four-character code and returns an object or null.
  unsafe {
    let manager = send_id(
      objc_getClass(c"NSAppleEventManager".as_ptr()),
      c"sharedAppleEventManager",
    );
    let event = send_id(manager, c"currentAppleEvent");
    if event.is_null() {
      return false;
    }
    let attribute: unsafe extern "C" fn(Id, Sel, u32) -> Id =
      std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    let name = sel(c"attributeDescriptorForKeyword:");
    !attribute(event, name, QUIT_REASON).is_null()
  }
}

/// `-applicationShouldTerminate:`, added to the application's delegate.
extern "C" fn should_terminate(
  _: Id,
  _: Sel,
  _: Id,
) -> usize {
  let answer = QUIT.with_borrow(|quit| {
    quit
      .as_ref()
      .map_or(QuitAnswer::Now, |quit| quit(logging_out()))
  });
  match answer {
    QuitAnswer::Now => NOW,
    QuitAnswer::Cancel => CANCEL,
    QuitAnswer::Wait => LATER,
  }
}

/// `-dovetailAnswerQuit:`, added to the application's delegate: tells the
/// application to quit when it is given an object, and not to for null.
extern "C" fn answer(
  _: Id,
  _: Sel,
  yes: Id,
) {
  // SAFETY: `-[NSApplication replyToApplicationShouldTerminate:]` takes a
  // BOOL and returns nothing; objc_msgSend is cast to that signature.
  unsafe {
    let reply: unsafe extern "C" fn(Id, Sel, i8) =
      std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    reply(
      application(),
      sel(c"replyToApplicationShouldTerminate:"),
      i8::from(!yes.is_null()),
    );
  }
}

/// Calls `quit` when the application is asked to quit; without one it
/// quits at once, as AppKit does by itself. Call it after winit's event
/// loop is made, which sets the delegate.
pub(crate) fn on_quit(quit: Option<OnQuit>) {
  let listen = quit.is_some();
  QUIT.set(quit);
  if !listen {
    return;
  }
  // SAFETY: `-delegate` takes nothing and returns an object or null. Each
  // method is added with the type string that its function matches: one
  // takes an object and returns an NSUInteger, and the other takes an
  // object and returns nothing. If the class has them already,
  // class_addMethod does nothing.
  unsafe {
    let delegate = send_id(application(), c"delegate");
    if delegate.is_null() {
      return;
    }
    let class = object_getClass(delegate);
    class_addMethod(
      class,
      sel(c"applicationShouldTerminate:"),
      should_terminate as *const c_void,
      c"Q@:@".as_ptr(),
    );
    class_addMethod(
      class,
      sel(c"dovetailAnswerQuit:"),
      answer as *const c_void,
      c"v@:@".as_ptr(),
    );
  }
}

/// Performs the delegate's method `name` on the next turn of the run loop,
/// with an object for `yes` and null for no.
///
/// # Safety
///
/// `delegate` must be a live object whose method `name` takes one object
/// and returns nothing.
unsafe fn perform_later(
  delegate: Id,
  name: &CStr,
  yes: bool,
) {
  // SAFETY: `-performSelectorOnMainThread:withObject:waitUntilDone:` takes
  // a selector, an object or null, and a BOOL, and returns nothing. It
  // runs in the run loop's common modes, which AppKit's wait is one of.
  // The caller promises the rest.
  unsafe {
    let perform: unsafe extern "C" fn(Id, Sel, Sel, Id, i8) =
      std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    perform(
      delegate,
      sel(c"performSelectorOnMainThread:withObject:waitUntilDone:"),
      sel(name),
      if yes { delegate } else { std::ptr::null_mut() },
      0,
    );
  }
}

/// Answers a request to quit that was told to wait, on the next turn of
/// the run loop: AppKit then sends winit its last event, which must not
/// come while winit handles another.
pub(crate) fn answer_quit(quit: bool) {
  // SAFETY: the delegate has `dovetailAnswerQuit:`, which takes one object
  // and returns nothing: only `on_quit`, which adds it, lets a request
  // wait.
  unsafe {
    let delegate = send_id(application(), c"delegate");
    if !delegate.is_null() {
      perform_later(delegate, c"dovetailAnswerQuit:", quit);
    }
  }
}

/// Sends this program the quit event the Dock sends, or with `logging_out`
/// the one sent when the user logs out, on the next turn of the run loop.
/// For tests.
#[cfg(feature = "testing")]
pub(crate) fn quit_from_system(logging_out: bool) {
  // SAFETY: the method is added to the delegate's
  // class with the type string `send_quit` matches, and then performed as
  // in `answer_quit`.
  unsafe {
    let delegate = send_id(application(), c"delegate");
    if delegate.is_null() {
      return;
    }
    class_addMethod(
      object_getClass(delegate),
      sel(c"dovetailSendQuit:"),
      send_quit as *const c_void,
      c"v@:@".as_ptr(),
    );
    perform_later(delegate, c"dovetailSendQuit:", logging_out);
  }
}

/// `-dovetailSendQuit:`: sends the quit event to this program, with a
/// reason when it is given an object. The system handles it at once.
#[cfg(feature = "testing")]
extern "C" fn send_quit(
  _: Id,
  _: Sel,
  logging_out: Id,
) {
  /// The class and kind of the quit event, and `kAEReallyLogOut`.
  const CORE: u32 = u32::from_be_bytes(*b"aevt");
  const QUIT: u32 = u32::from_be_bytes(*b"quit");
  const LOG_OUT: u32 = u32::from_be_bytes(*b"rlgo");
  /// `NSAppleEventSendNoReply`.
  const NO_REPLY: usize = 1;

  // SAFETY: each message is sent with the signature its method has. The
  // event takes its class, its kind, a target, and a 16-bit and a 32-bit
  // id; an enumeration's descriptor takes a four-character code; setting
  // an attribute takes a descriptor and a code; sending takes options, a
  // time, and null for the error. The run loop's pool keeps the objects.
  unsafe {
    let class = objc_getClass(c"NSAppleEventDescriptor".as_ptr());
    let make: unsafe extern "C" fn(Id, Sel, u32, u32, Id, i16, i32) -> Id =
      std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    // kAutoGenerateReturnID and kAnyTransactionID.
    let event = make(
      class,
      sel(c"appleEventWithEventClass:eventID:targetDescriptor:returnID:transactionID:"),
      CORE,
      QUIT,
      send_id(class, c"currentProcessDescriptor"),
      -1,
      0,
    );
    if !logging_out.is_null() {
      let code: unsafe extern "C" fn(Id, Sel, u32) -> Id =
        std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
      let reason = code(class, sel(c"descriptorWithEnumCode:"), LOG_OUT);
      let set: unsafe extern "C" fn(Id, Sel, Id, u32) =
        std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
      set(
        event,
        sel(c"setAttributeDescriptor:forKeyword:"),
        reason,
        QUIT_REASON,
      );
    }
    let send: unsafe extern "C" fn(Id, Sel, usize, f64, *mut Id) -> Id =
      std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    send(
      event,
      sel(c"sendEventWithOptions:timeout:error:"),
      NO_REPLY,
      5.0,
      std::ptr::null_mut(),
    );
  }
}
