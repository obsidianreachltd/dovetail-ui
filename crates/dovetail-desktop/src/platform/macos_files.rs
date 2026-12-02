//! Files from the system on macOS (M21 prototype, D0013), through the
//! Objective-C runtime in `libobjc`:
//!
//! - `draggingUpdated:`, added to winit's window delegate, which winit
//!   does not have: AppKit then asks it on every move where the files are
//!   and whether they would be taken there;
//! - the pointer's place in a window, from `NSWindow`;
//! - `application:openURLs:`, added to the application's delegate, which
//!   AppKit calls with the files the Finder asks the application to open.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::path::PathBuf;

use crate::files::SystemDrop;

type Id = *mut c_void;
type Sel = *const c_void;

/// `NSDragOperationCopy`.
const DRAG_COPY: usize = 1;

#[link(name = "objc")]
unsafe extern "C" {
  fn objc_getClass(name: *const c_char) -> Id;
  fn sel_registerName(name: *const c_char) -> Sel;
  fn objc_msgSend();
  fn object_getClass(object: Id) -> Id;
  fn class_addMethod(
    class: Id,
    name: Sel,
    imp: *const c_void,
    types: *const c_char,
  ) -> i8;
}

/// `NSPoint`, in points. Two doubles come back in registers on both
/// x86_64 and arm64, so plain objc_msgSend returns it.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct NsPoint {
  x: f64,
  y: f64,
}

fn sel(name: &CStr) -> Sel {
  // SAFETY: the name is a valid C string; selectors live for the process.
  unsafe { sel_registerName(name.as_ptr()) }
}

/// Sends a message that takes nothing and returns an object.
///
/// # Safety
///
/// `to` must be an object, or null, that answers `name` with an object.
unsafe fn send_id(
  to: Id,
  name: &CStr,
) -> Id {
  if to.is_null() {
    return std::ptr::null_mut();
  }
  // SAFETY: the caller promises the signature; objc_msgSend is cast to it.
  unsafe {
    let send: unsafe extern "C" fn(Id, Sel) -> Id =
      std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    send(to, sel(name))
  }
}

/// Sends a message that takes nothing and returns an `NSPoint`.
///
/// # Safety
///
/// `to` must be a live object that answers `name` with an `NSPoint`.
unsafe fn send_point(
  to: Id,
  name: &CStr,
) -> NsPoint {
  // SAFETY: the caller promises the signature; objc_msgSend is cast to it.
  unsafe {
    let send: unsafe extern "C" fn(Id, Sel) -> NsPoint =
      std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    send(to, sel(name))
  }
}

/// A point in the window of `view` to one in `view`, from its top-left
/// corner, in points.
///
/// # Safety
///
/// `view` must be a live `NSView`.
unsafe fn in_view(
  view: Id,
  point: NsPoint,
  height: f64,
) -> (f64, f64) {
  // SAFETY: `-[NSView convertPoint:fromView:]` takes an NSPoint and a view,
  // nil for the window, and returns an NSPoint; `-isFlipped` returns a
  // BOOL. objc_msgSend is cast to exactly those signatures.
  unsafe {
    let convert: unsafe extern "C" fn(Id, Sel, NsPoint, Id) -> NsPoint =
      std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    let p = convert(
      view,
      sel(c"convertPoint:fromView:"),
      point,
      std::ptr::null_mut(),
    );
    let flipped: unsafe extern "C" fn(Id, Sel) -> i8 =
      std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    if flipped(view, sel(c"isFlipped")) != 0 {
      (p.x, p.y)
    } else {
      (p.x, height - p.y)
    }
  }
}

/// A window's view, its height in points, and what to tell of drags.
struct Tracked {
  view: Id,
  height: Box<dyn Fn() -> f64>,
  handler: Box<dyn Fn(SystemDrop) -> bool>,
}

/// What to call with files to open.
type OpenHandler = Box<dyn Fn(Vec<PathBuf>)>;

thread_local! {
  /// The tracked windows, by their delegate.
  static TRACKED: RefCell<HashMap<usize, Tracked>> = RefCell::new(HashMap::new());
  /// What to call with files to open, and files that came before it.
  static OPEN: RefCell<(Option<OpenHandler>, Vec<PathBuf>)> =
    const { RefCell::new((None, Vec::new())) };
}

/// `-draggingUpdated:`, added to winit's window delegate.
extern "C" fn dragging_updated(
  this: Id,
  _: Sel,
  sender: Id,
) -> usize {
  // SAFETY: AppKit gives the delegate and a live NSDraggingInfo, whose
  // `draggingLocation` is an NSPoint in the window.
  let location = unsafe { send_point(sender, c"draggingLocation") };
  TRACKED.with_borrow(|t| {
    let Some(tracked) = t.get(&(this as usize)) else {
      return DRAG_COPY;
    };
    // SAFETY: the view lives as long as its window, which is tracked.
    let point = unsafe { in_view(tracked.view, location, (tracked.height)()) };
    if (tracked.handler)(SystemDrop::Over { point }) {
      DRAG_COPY
    } else {
      0
    }
  })
}

/// Tells `handler` where files dragged over the window of `view`, winit's
/// `NSView`, are on every move, in points from the top left, and refuses
/// the drop where it answers false. `height` gives the view's height in
/// points. winit still sends its own file events for entering, leaving
/// and dropping.
pub(crate) fn track_drags(
  view: *mut c_void,
  height: Box<dyn Fn() -> f64>,
  handler: Box<dyn Fn(SystemDrop) -> bool>,
) -> bool {
  // SAFETY: the view is a live NSView. `-window` and `-delegate` return
  // objects, or null. The method is added with the type string of one
  // that takes an object and returns an NSUInteger, as `dragging_updated`
  // does. winit's delegate class does not have it; if it did, nothing
  // would change.
  unsafe {
    let window = send_id(view, c"window");
    let delegate = send_id(window, c"delegate");
    if delegate.is_null() {
      return false;
    }
    class_addMethod(
      object_getClass(delegate),
      sel(c"draggingUpdated:"),
      dragging_updated as *const c_void,
      c"Q@:@".as_ptr(),
    );
    TRACKED.with_borrow_mut(|t| {
      t.insert(delegate as usize, Tracked { view, height, handler })
    });
  }
  true
}

/// Stops telling of drags over the window of `view`, before it closes, so
/// its delegate's address can be used again.
pub(crate) fn untrack_drags(view: *mut c_void) {
  TRACKED.with_borrow_mut(|t| t.retain(|_, tracked| tracked.view != view));
}

/// Where the pointer is in the window of `view`, in points from its top
/// left, read from AppKit. `height` is the view's height in points.
pub(crate) fn pointer_in(
  view: *mut c_void,
  height: f64,
) -> Option<(f64, f64)> {
  // SAFETY: the view is a live NSView; `-window` returns its window, whose
  // `mouseLocationOutsideOfEventStream` is an NSPoint in the window.
  unsafe {
    let window = send_id(view, c"window");
    if window.is_null() {
      return None;
    }
    let location = send_point(window, c"mouseLocationOutsideOfEventStream");
    Some(in_view(view, location, height))
  }
}

/// The path of a file `NSURL`, if it is one.
///
/// # Safety
///
/// `url` must be a live `NSURL`.
unsafe fn path_of(url: Id) -> Option<PathBuf> {
  // SAFETY: `-path` returns an NSString or nil, and `-UTF8String` a C
  // string that lives as long as the string, copied straight away.
  unsafe {
    let path = send_id(url, c"path");
    if path.is_null() {
      return None;
    }
    let utf8: unsafe extern "C" fn(Id, Sel) -> *const c_char =
      std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    let text = utf8(path, sel(c"UTF8String"));
    (!text.is_null()).then(|| {
      PathBuf::from(
        CStr::from_ptr(text)
          .to_string_lossy()
          .into_owned(),
      )
    })
  }
}

/// `-application:openURLs:`, added to the application's delegate.
extern "C" fn open_urls(
  _: Id,
  _: Sel,
  _: Id,
  urls: Id,
) {
  // SAFETY: AppKit gives a live NSArray of NSURLs. `-count` returns an
  // NSUInteger and `-objectAtIndex:` takes one and returns an object.
  let files: Vec<PathBuf> = unsafe {
    let count: unsafe extern "C" fn(Id, Sel) -> usize =
      std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    let at: unsafe extern "C" fn(Id, Sel, usize) -> Id =
      std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    (0..count(urls, sel(c"count")))
      .filter_map(|i| path_of(at(urls, sel(c"objectAtIndex:"), i)))
      .collect()
  };
  OPEN.with_borrow_mut(|(handler, early)| match handler {
    Some(handler) => handler(files),
    None => early.extend(files),
  });
}

/// Adds `application:openURLs:` to the application's delegate, so files
/// the Finder sends are kept. Call it after winit's event loop is made,
/// which sets the delegate, and before it runs, when AppKit sends the
/// files the application was opened with. False when there is no
/// delegate yet.
pub(crate) fn listen_for_open_files() -> bool {
  // SAFETY: `+[NSApplication sharedApplication]` and `-delegate` take
  // nothing and return objects. The method is added with the type string
  // of one that takes two objects and returns nothing, as `open_urls`
  // does.
  unsafe {
    let app = send_id(
      objc_getClass(c"NSApplication".as_ptr()),
      c"sharedApplication",
    );
    let delegate = send_id(app, c"delegate");
    if delegate.is_null() {
      return false;
    }
    class_addMethod(
      object_getClass(delegate),
      sel(c"application:openURLs:"),
      open_urls as *const c_void,
      c"v@:@@".as_ptr(),
    );
  }
  true
}

/// Calls `handler` with files the application is asked to open, starting
/// with any that came before.
pub(crate) fn on_open_files(handler: Box<dyn Fn(Vec<PathBuf>)>) {
  let early = OPEN.with_borrow_mut(|(h, early)| {
    *h = None;
    std::mem::take(early)
  });
  if !early.is_empty() {
    handler(early);
  }
  OPEN.with_borrow_mut(|(h, _)| *h = Some(handler));
}
