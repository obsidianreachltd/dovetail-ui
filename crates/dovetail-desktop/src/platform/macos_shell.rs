//! Reaching the user outside the window on macOS (M23 prototype, D0013),
//! through the Objective-C runtime in `libobjc`, AppKit and the
//! UserNotifications framework:
//!
//! - a status item in the menu bar, with an `NSMenu` whose items call a
//!   target class of our own;
//! - the dock tile's badge;
//! - notifications through `UNUserNotificationCenter`, which needs the
//!   application to run from a bundle, with a delegate class of our own
//!   for clicks, and blocks made by hand for its callbacks.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_void};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicI8, Ordering};

use dovetail_core::TaskbarProgress;

use crate::shell::{MenuEntry, PlatformEvent as ShellEvent};

type Id = *mut c_void;
type Sel = *const c_void;

/// `NSUTF8StringEncoding`.
const UTF8: usize = 4;
/// `NSVariableStatusItemLength`.
const VARIABLE_LENGTH: f64 = -1.0;
/// `UNAuthorizationOptionAlert | UNAuthorizationOptionBadge |
/// UNAuthorizationOptionSound`.
const AUTHORIZE: usize = (1 << 2) | (1 << 0) | (1 << 1);
/// `UNNotificationPresentationOptionList | Banner | Sound`.
const PRESENT: usize = (1 << 3) | (1 << 4) | (1 << 1);
/// `BLOCK_IS_GLOBAL`: a block that is never copied or freed.
const BLOCK_IS_GLOBAL: i32 = 1 << 28;

#[link(name = "objc")]
unsafe extern "C" {
  fn objc_getClass(name: *const c_char) -> Id;
  fn sel_registerName(name: *const c_char) -> Sel;
  fn objc_msgSend();
  fn objc_allocateClassPair(
    superclass: Id,
    name: *const c_char,
    extra_bytes: usize,
  ) -> Id;
  fn objc_registerClassPair(class: Id);
  fn class_addMethod(
    class: Id,
    name: Sel,
    imp: *const c_void,
    types: *const c_char,
  ) -> i8;
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
  static NSDeviceRGBColorSpace: Id;
}

#[link(name = "UserNotifications", kind = "framework")]
unsafe extern "C" {}

#[link(name = "System")]
unsafe extern "C" {
  static _NSConcreteGlobalBlock: c_void;
}

/// `NSSize`.
#[repr(C)]
struct NsSize {
  width: f64,
  height: f64,
}

/// A block's descriptor: its size, for a block with nothing captured.
#[repr(C)]
struct BlockDescriptor {
  reserved: usize,
  size: usize,
}

/// A block literal with nothing captured, as the compiler makes for a
/// global block.
#[repr(C)]
struct Block {
  isa: *const c_void,
  flags: i32,
  reserved: i32,
  invoke: *const c_void,
  descriptor: *const BlockDescriptor,
}

static DESCRIPTOR: BlockDescriptor =
  BlockDescriptor { reserved: 0, size: size_of::<Block>() };

/// A global block calling `invoke`, which lives for the process.
fn global_block(invoke: *const c_void) -> *mut Block {
  // Only the address of the runtime's global block class is taken. A
  // global block is never copied or freed, so leaking it is its whole
  // life.
  let isa = &raw const _NSConcreteGlobalBlock;
  Box::leak(Box::new(Block {
    isa,
    flags: BLOCK_IS_GLOBAL,
    reserved: 0,
    invoke,
    descriptor: &DESCRIPTOR,
  }))
}

fn class(name: &CStr) -> Id {
  // SAFETY: the name is a valid C string; an unknown class gives null.
  unsafe { objc_getClass(name.as_ptr()) }
}

fn sel(name: &CStr) -> Sel {
  // SAFETY: the name is a valid C string; selectors live for the process.
  unsafe { sel_registerName(name.as_ptr()) }
}

/// Casts `objc_msgSend` to a method's signature.
///
/// # Safety
///
/// `F` must be the signature of the method it is used to send, with the
/// receiver and selector first.
unsafe fn msg<F: Copy>() -> F {
  // SAFETY: the caller's promise; F is a function pointer.
  unsafe { std::mem::transmute_copy(&(objc_msgSend as unsafe extern "C" fn())) }
}

/// Sends a message that takes nothing and returns an object.
///
/// # Safety
///
/// `to` must be null or an object that answers `name` with an object.
unsafe fn send(
  to: Id,
  name: &CStr,
) -> Id {
  if to.is_null() {
    return std::ptr::null_mut();
  }
  // SAFETY: the caller's promise.
  unsafe { msg::<unsafe extern "C" fn(Id, Sel) -> Id>()(to, sel(name)) }
}

/// Sends a message that takes one object and returns nothing useful.
///
/// # Safety
///
/// `to` must be null or an object that takes `name` with one object.
unsafe fn send_with(
  to: Id,
  name: &CStr,
  value: Id,
) -> Id {
  if to.is_null() {
    return std::ptr::null_mut();
  }
  // SAFETY: the caller's promise.
  unsafe {
    msg::<unsafe extern "C" fn(Id, Sel, Id) -> Id>()(to, sel(name), value)
  }
}

/// A new NSString, owned by the caller.
fn ns_string(text: &str) -> Id {
  // SAFETY: alloc, then initWithBytes:length:encoding: with a pointer to
  // `text`'s bytes, read during the call only.
  unsafe {
    let init: unsafe extern "C" fn(Id, Sel, *const c_void, usize, usize) -> Id =
      msg();
    init(
      send(class(c"NSString"), c"alloc"),
      sel(c"initWithBytes:length:encoding:"),
      text.as_ptr().cast(),
      text.len(),
      UTF8,
    )
  }
}

/// The text of an NSString.
///
/// # Safety
///
/// `string` must be null or a live NSString.
unsafe fn read_string(string: Id) -> String {
  if string.is_null() {
    return String::new();
  }
  // SAFETY: UTF8String returns a C string that lives as long as the
  // string, copied at once.
  unsafe {
    let text = msg::<unsafe extern "C" fn(Id, Sel) -> *const c_char>()(
      string,
      sel(c"UTF8String"),
    );
    if text.is_null() {
      String::new()
    } else {
      CStr::from_ptr(text)
        .to_string_lossy()
        .into_owned()
    }
  }
}

/// An NSImage of straight RGBA pixels, `points` across, owned by the
/// caller.
fn image(
  width: u32,
  height: u32,
  rgba: &[u8],
  points: f64,
  template: bool,
) -> Id {
  if rgba.len() != (width * height * 4) as usize {
    return std::ptr::null_mut();
  }
  // SAFETY: as in `platform/macos.rs`'s menu icons: the bitmap rep makes
  // its own buffer of `width × 4 × height` bytes, exactly `rgba`'s length,
  // which is copied in; the image keeps the rep, which is released once.
  unsafe {
    let init_rep: unsafe extern "C" fn(
      Id,
      Sel,
      *mut *mut u8,
      isize,
      isize,
      isize,
      isize,
      i8,
      i8,
      Id,
      isize,
      isize,
    ) -> Id = msg();
    let rep = init_rep(
      send(class(c"NSBitmapImageRep"), c"alloc"),
      sel(c"initWithBitmapDataPlanes:pixelsWide:pixelsHigh:bitsPerSample:samplesPerPixel:hasAlpha:isPlanar:colorSpaceName:bytesPerRow:bitsPerPixel:"),
      std::ptr::null_mut(),
      width as isize,
      height as isize,
      8,
      4,
      1,
      0,
      NSDeviceRGBColorSpace,
      width as isize * 4,
      32,
    );
    if rep.is_null() {
      return std::ptr::null_mut();
    }
    let buffer = msg::<unsafe extern "C" fn(Id, Sel) -> *mut u8>()(
      rep,
      sel(c"bitmapData"),
    );
    if buffer.is_null() {
      send(rep, c"release");
      return std::ptr::null_mut();
    }
    std::ptr::copy_nonoverlapping(rgba.as_ptr(), buffer, rgba.len());
    let init_size: unsafe extern "C" fn(Id, Sel, NsSize) -> Id = msg();
    let image = init_size(
      send(class(c"NSImage"), c"alloc"),
      sel(c"initWithSize:"),
      NsSize {
        width: points,
        height: points * f64::from(height) / f64::from(width),
      },
    );
    if !image.is_null() {
      send_with(image, c"addRepresentation:", rep);
      msg::<unsafe extern "C" fn(Id, Sel, i8)>()(
        image,
        sel(c"setTemplate:"),
        i8::from(template),
      );
    }
    send(rep, c"release");
    image
  }
}

// ---------------------------------------------------------------------------
// The status item and its menu.

struct Shell {
  on_event: Rc<dyn Fn(ShellEvent)>,
  target: Id,
  item: Id,
}

thread_local! {
  static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

/// `-dovetailChoose:`, on our menu target.
extern "C" fn chosen(
  _: Id,
  _: Sel,
  sender: Id,
) {
  // SAFETY: the sender is the NSMenuItem chosen; `-tag` returns an
  // NSInteger.
  let tag = unsafe {
    msg::<unsafe extern "C" fn(Id, Sel) -> isize>()(sender, sel(c"tag"))
  };
  let on_event =
    SHELL.with_borrow(|s| s.as_ref().map(|s| Rc::clone(&s.on_event)));
  if let (Some(on_event), Ok(id)) = (on_event, u32::try_from(tag)) {
    on_event(ShellEvent::MenuChosen(id));
  }
}

/// Makes the target that menu items call. Call it on the main thread,
/// once AppKit runs.
pub(crate) fn start(on_event: Rc<dyn Fn(ShellEvent)>) -> Result<(), String> {
  let name = c"DovetailShellTarget";
  // SAFETY: a subclass of NSObject is made once with one method of the
  // type `v@:@`, which `chosen` matches; if it exists, it is reused. An
  // instance is made with alloc and init, and kept.
  let target = unsafe {
    let mut target_class =
      objc_allocateClassPair(class(c"NSObject"), name.as_ptr(), 0);
    if target_class.is_null() {
      target_class = objc_getClass(name.as_ptr());
    } else {
      let imp: extern "C" fn(Id, Sel, Id) = chosen;
      class_addMethod(
        target_class,
        sel(c"dovetailChoose:"),
        imp as *const c_void,
        c"v@:@".as_ptr(),
      );
      objc_registerClassPair(target_class);
    }
    send(send(target_class, c"alloc"), c"init")
  };
  if target.is_null() {
    return Err("could not make the menu target".into());
  }
  SHELL.with_borrow_mut(|s| {
    *s = Some(Shell {
      on_event,
      target,
      item: std::ptr::null_mut(),
    });
  });
  Ok(())
}

/// Takes the status item away.
pub(crate) fn stop() {
  remove_tray();
}

/// Shows the status item with an image and a tooltip, or changes them.
/// `rgba` is premultiplied. A `template` image is one colour, which the
/// menu bar colours as its text.
pub(crate) fn set_tray(
  width: u32,
  height: u32,
  rgba: &[u8],
  tooltip: &str,
  template: bool,
) -> bool {
  SHELL.with_borrow_mut(|s| {
    let Some(s) = s else {
      return false;
    };
    // SAFETY: `+[NSStatusBar systemStatusBar]` and
    // `-statusItemWithLength:` (a CGFloat) return objects; the item is
    // retained and kept. `-button` returns its NSStatusBarButton, which
    // takes an image and a tooltip; both are released after, as the
    // button keeps them.
    unsafe {
      if s.item.is_null() {
        let bar = send(class(c"NSStatusBar"), c"systemStatusBar");
        let with_length: unsafe extern "C" fn(Id, Sel, f64) -> Id = msg();
        let item =
          with_length(bar, sel(c"statusItemWithLength:"), VARIABLE_LENGTH);
        s.item = send(item, c"retain");
      }
      if s.item.is_null() {
        return false;
      }
      let button = send(s.item, c"button");
      // Menu bar pictures are 18 points high, and template images follow
      // a light or dark menu bar.
      let picture = image(width, height, rgba, 18.0, template);
      send_with(button, c"setImage:", picture);
      send(picture, c"release");
      let tip = ns_string(tooltip);
      send_with(button, c"setToolTip:", tip);
      send(tip, c"release");
      true
    }
  })
}

/// Sets the status item's menu.
pub(crate) fn set_menu(entries: Vec<MenuEntry>) {
  SHELL.with_borrow(|s| {
    let Some(s) = s else {
      return;
    };
    if s.item.is_null() {
      return;
    }
    // SAFETY: the target lives as long as the shell. The menu is owned
    // here, given to the status item, which keeps it, and released.
    unsafe {
      let menu = new_menu(&entries, s.target);
      send_with(s.item, c"setMenu:", menu);
      send(menu, c"release");
    }
  });
}

/// A new `NSMenu` of `entries`, with a menu of its own for each submenu,
/// whose items call `target`. The caller owns it, and releases it.
///
/// # Safety
///
/// `target` is the menu target, and outlives the menu.
unsafe fn new_menu(
  entries: &[MenuEntry],
  target: Id,
) -> Id {
  // SAFETY: a menu is made with initWithTitle:, and filled with items made
  // with initWithTitle:action:keyEquivalent:, each released once the menu
  // holds it. A submenu is released once its item holds it, and strings
  // after their last use.
  unsafe {
    let title = ns_string("");
    let menu =
      send_with(send(class(c"NSMenu"), c"alloc"), c"initWithTitle:", title);
    let set_flag: unsafe extern "C" fn(Id, Sel, i8) = msg();
    set_flag(menu, sel(c"setAutoenablesItems:"), 0);
    let new_item = |text: &str, action: Sel| {
      let text = ns_string(text);
      let init: unsafe extern "C" fn(Id, Sel, Id, Sel, Id) -> Id = msg();
      let item = init(
        send(class(c"NSMenuItem"), c"alloc"),
        sel(c"initWithTitle:action:keyEquivalent:"),
        text,
        action,
        title,
      );
      send(text, c"release");
      item
    };
    for entry in entries {
      match entry {
        MenuEntry::Item { id, text, enabled } => {
          let item = new_item(text, sel(c"dovetailChoose:"));
          send_with(item, c"setTarget:", target);
          msg::<unsafe extern "C" fn(Id, Sel, isize)>()(
            item,
            sel(c"setTag:"),
            *id as isize,
          );
          set_flag(item, sel(c"setEnabled:"), i8::from(*enabled));
          send_with(menu, c"addItem:", item);
          send(item, c"release");
        },
        MenuEntry::Separator => {
          send_with(
            menu,
            c"addItem:",
            send(class(c"NSMenuItem"), c"separatorItem"),
          );
        },
        MenuEntry::Submenu { text, entries } => {
          let item = new_item(text, std::ptr::null());
          let inner = new_menu(entries, target);
          send_with(item, c"setSubmenu:", inner);
          send(inner, c"release");
          set_flag(item, sel(c"setEnabled:"), i8::from(!entries.is_empty()));
          send_with(menu, c"addItem:", item);
          send(item, c"release");
        },
      }
    }
    send(title, c"release");
    menu
  }
}

/// Takes the status item away.
pub(crate) fn remove_tray() {
  SHELL.with_borrow_mut(|s| {
    if let Some(s) = s
      && !s.item.is_null()
    {
      // SAFETY: the item is ours; the status bar lets it go, and our
      // retain is released.
      unsafe {
        send_with(
          send(class(c"NSStatusBar"), c"systemStatusBar"),
          c"removeStatusItem:",
          s.item,
        );
        send(s.item, c"release");
      }
      s.item = std::ptr::null_mut();
    }
  });
}

/// Sets the dock tile's badge, or takes it away.
pub(crate) fn badge(count: Option<u32>) -> bool {
  // SAFETY: `NSApp`'s dock tile takes an NSString, or nil, as its badge.
  unsafe {
    let app = send(class(c"NSApplication"), c"sharedApplication");
    let tile = send(app, c"dockTile");
    if tile.is_null() {
      return false;
    }
    let label =
      count.map_or(std::ptr::null_mut(), |n| ns_string(&n.to_string()));
    send_with(tile, c"setBadgeLabel:", label);
    if !label.is_null() {
      send(label, c"release");
    }
    true
  }
}

/// A rectangle, as AppKit takes it.
#[repr(C)]
#[derive(Clone, Copy)]
struct NsRect {
  x: f64,
  y: f64,
  width: f64,
  height: f64,
}

thread_local! {
  /// The progress bar drawn in the dock tile, while one shows.
  static DOCK_BAR: std::cell::Cell<Id> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}

/// Shows `progress` in the dock tile, as a bar over the application's
/// icon, or takes it away (M23, D0033).
pub(crate) fn dock_progress(progress: TaskbarProgress) -> bool {
  let value = match progress {
    TaskbarProgress::None => None,
    TaskbarProgress::Unknown => Some(None),
    TaskbarProgress::Normal(f)
    | TaskbarProgress::Paused(f)
    | TaskbarProgress::Failed(f) => Some(Some(f64::from(f.clamp(0.0, 1.0)))),
  };
  // SAFETY: `NSApp`'s dock tile takes a content view, or nil, and draws it
  // when told to `display`. The view is an NSImageView showing the
  // application's icon, made with initWithFrame: (which takes an NSRect),
  // holding an NSProgressIndicator as its subview; both are released once
  // the tile and the view hold them. The bar is kept, unretained, while
  // the tile holds the view, to change its value.
  unsafe {
    let app = send(class(c"NSApplication"), c"sharedApplication");
    let tile = send(app, c"dockTile");
    if tile.is_null() {
      return false;
    }
    let init_frame: unsafe extern "C" fn(Id, Sel, NsRect) -> Id = msg();
    let set_double: unsafe extern "C" fn(Id, Sel, f64) = msg();
    let set_bool: unsafe extern "C" fn(Id, Sel, i8) = msg();
    match value {
      None => {
        send_with(tile, c"setContentView:", std::ptr::null_mut());
        DOCK_BAR.set(std::ptr::null_mut());
      },
      Some(fraction) => {
        let mut bar = DOCK_BAR.get();
        if bar.is_null() {
          let size: unsafe extern "C" fn(Id, Sel) -> NsSize = msg();
          let side = size(tile, sel(c"size"));
          let view = init_frame(
            send(class(c"NSImageView"), c"alloc"),
            sel(c"initWithFrame:"),
            NsRect {
              x: 0.0,
              y: 0.0,
              width: side.width,
              height: side.height,
            },
          );
          send_with(view, c"setImage:", send(app, c"applicationIconImage"));
          bar = init_frame(
            send(class(c"NSProgressIndicator"), c"alloc"),
            sel(c"initWithFrame:"),
            NsRect {
              x: side.width * 0.1,
              y: side.height * 0.08,
              width: side.width * 0.8,
              height: side.height * 0.14,
            },
          );
          // NSProgressIndicatorStyleBar.
          msg::<unsafe extern "C" fn(Id, Sel, usize)>()(
            bar,
            sel(c"setStyle:"),
            0,
          );
          set_double(bar, sel(c"setMinValue:"), 0.0);
          set_double(bar, sel(c"setMaxValue:"), 1.0);
          send_with(view, c"addSubview:", bar);
          send(bar, c"release");
          send_with(tile, c"setContentView:", view);
          send(view, c"release");
          DOCK_BAR.set(bar);
        }
        set_bool(bar, sel(c"setIndeterminate:"), i8::from(fraction.is_none()));
        if let Some(f) = fraction {
          set_double(bar, sel(c"setDoubleValue:"), f);
        }
      },
    }
    send(tile, c"display");
    true
  }
}

// ---------------------------------------------------------------------------
// Notifications.

/// What a click on a notification calls.
type OnClick = Arc<dyn Fn(String) + Send + Sync>;

thread_local! {
  /// What a click on a notification calls, by the notification's id.
  static CLICKS: RefCell<Vec<(String, OnClick)>> =
    const { RefCell::new(Vec::new()) };
}

/// Whether the user allowed notifications: unknown (-1), no (0) or yes (1).
static ALLOWED: AtomicI8 = AtomicI8::new(-1);

/// The description of an `NSError`, or `None` for nil.
///
/// # Safety
///
/// `error` must be null or a live NSError.
unsafe fn error_text(error: Id) -> Option<String> {
  if error.is_null() {
    return None;
  }
  // SAFETY: `-localizedDescription` returns an NSString, read at once.
  Some(unsafe { read_string(send(error, c"localizedDescription")) })
}

/// The block for `requestAuthorizationWithOptions:completionHandler:`.
/// macOS refuses an application it does not accept, such as an unsigned
/// bundle, without asking the user, and says so only here.
extern "C" fn authorized(
  _: *mut Block,
  granted: i8,
  error: Id,
) {
  ALLOWED.store(i8::from(granted != 0), Ordering::Relaxed);
  // SAFETY: the system passes a live NSError, or nil.
  match unsafe { error_text(error) } {
    Some(e) => dovetail_core::warning!(
      "shell",
      "macOS refused notifications ({e}). The bundle must be \
       signed, at least ad hoc: `dovetail build --package` without \
       `--no-sign` does it."
    ),
    None if granted == 0 => dovetail_core::warning!(
      "shell",
      "notifications are turned off for this application in \
       System Settings."
    ),
    None => {},
  }
}

/// The block for `addNotificationRequest:withCompletionHandler:`.
extern "C" fn added(
  _: *mut Block,
  error: Id,
) {
  // SAFETY: the system passes a live NSError, or nil.
  if let Some(e) = unsafe { error_text(error) } {
    dovetail_core::warning!("shell", "macOS did not show a notification ({e})");
  }
}

/// `-userNotificationCenter:willPresentNotification:withCompletionHandler:`:
/// show notifications while the application is in front too.
extern "C" fn will_present(
  _: Id,
  _: Sel,
  _: Id,
  _: Id,
  handler: *mut Block,
) {
  // SAFETY: the handler is a block taking UNNotificationPresentationOptions,
  // called once through its invoke function.
  unsafe {
    let invoke: extern "C" fn(*mut Block, usize) =
      std::mem::transmute((*handler).invoke);
    invoke(handler, PRESENT);
  }
}

/// `-userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:`.
extern "C" fn did_receive(
  _: Id,
  _: Sel,
  _: Id,
  response: Id,
  handler: *mut Block,
) {
  // SAFETY: the response is a UNNotificationResponse: its
  // `actionIdentifier` and its notification's request's `identifier` are
  // NSStrings. The handler is a block taking nothing, called once.
  unsafe {
    let action = read_string(send(response, c"actionIdentifier"));
    let id = read_string(send(
      send(send(response, c"notification"), c"request"),
      c"identifier",
    ));
    let call = CLICKS.with_borrow(|c| {
      c.iter()
        .find(|(i, _)| *i == id)
        .map(|(_, call)| Arc::clone(call))
    });
    if let Some(call) = call {
      call(action);
    }
    let invoke: extern "C" fn(*mut Block) =
      std::mem::transmute((*handler).invoke);
    invoke(handler);
  }
}

/// Shows notifications through `UNUserNotificationCenter`.
pub(crate) struct Notifier {
  center: Id,
  next: u64,
  /// The completion block of each request, made once.
  added: *mut Block,
}

impl Notifier {
  /// Sets up notifications. Fails when the application does not run from
  /// a bundle, which the system refuses.
  pub(crate) fn new() -> Result<Notifier, String> {
    // SAFETY: `+[NSBundle mainBundle]` and `-bundleIdentifier` return
    // objects, or nil. `+currentNotificationCenter` returns the center,
    // which lives for the process. The delegate is a subclass of NSObject
    // made once with two methods whose type strings match `will_present`
    // and `did_receive`, kept for the process, as the center does not
    // retain it. The authorization and request blocks are global.
    unsafe {
      let bundle = send(class(c"NSBundle"), c"mainBundle");
      if send(bundle, c"bundleIdentifier").is_null() {
        return Err("the application does not run from a bundle".into());
      }
      let center_class = class(c"UNUserNotificationCenter");
      if center_class.is_null() {
        return Err("no UserNotifications framework".into());
      }
      let center = send(center_class, c"currentNotificationCenter");
      let name = c"DovetailNotificationDelegate";
      let mut delegate_class =
        objc_allocateClassPair(class(c"NSObject"), name.as_ptr(), 0);
      if delegate_class.is_null() {
        delegate_class = objc_getClass(name.as_ptr());
      } else {
        let present: extern "C" fn(Id, Sel, Id, Id, *mut Block) = will_present;
        let receive: extern "C" fn(Id, Sel, Id, Id, *mut Block) = did_receive;
        class_addMethod(
          delegate_class,
          sel(c"userNotificationCenter:willPresentNotification:withCompletionHandler:"),
          present as *const c_void,
          c"v@:@@@?".as_ptr(),
        );
        class_addMethod(
          delegate_class,
          sel(c"userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:"),
          receive as *const c_void,
          c"v@:@@@?".as_ptr(),
        );
        objc_registerClassPair(delegate_class);
      }
      let delegate = send(send(delegate_class, c"alloc"), c"init");
      send_with(center, c"setDelegate:", delegate);
      let ask: unsafe extern "C" fn(Id, Sel, usize, *mut Block) = msg();
      let done: extern "C" fn(*mut Block, i8, Id) = authorized;
      ask(
        center,
        sel(c"requestAuthorizationWithOptions:completionHandler:"),
        AUTHORIZE,
        global_block(done as *const c_void),
      );
      let done: extern "C" fn(*mut Block, Id) = added;
      let added = global_block(done as *const c_void);
      Ok(Notifier { center, next: 0, added })
    }
  }

  /// Whether the user allowed notifications, once they have answered.
  #[cfg(feature = "prototypes")]
  pub(crate) fn allowed(&self) -> Option<bool> {
    match ALLOWED.load(Ordering::Relaxed) {
      -1 => None,
      a => Some(a == 1),
    }
  }

  /// Takes the notification `id`, as `show` gave it, away from the
  /// notification centre, shown or still waiting.
  pub(crate) fn withdraw(
    &self,
    id: &str,
  ) {
    CLICKS.with_borrow_mut(|c| c.retain(|(i, _)| i != id));
    // SAFETY: an autoreleased array of one string, which each method
    // reads during the call.
    unsafe {
      let text = ns_string(id);
      let ids = send_with(class(c"NSArray"), c"arrayWithObject:", text);
      send(text, c"release");
      send_with(
        self.center,
        c"removeDeliveredNotificationsWithIdentifiers:",
        ids,
      );
      send_with(
        self.center,
        c"removePendingNotificationRequestsWithIdentifiers:",
        ids,
      );
    }
  }

  /// Shows a notification with up to two buttons, each an id and a label,
  /// and gives its id. `on_click` is called on the main thread with the
  /// button's id, or `com.apple.UNNotificationDefaultActionIdentifier`
  /// for the notification itself.
  pub(crate) fn show(
    &mut self,
    title: &str,
    body: &str,
    buttons: &[(&str, &str)],
    on_click: Arc<dyn Fn(String) + Send + Sync>,
  ) -> Result<String, String> {
    self.next += 1;
    let id = format!("dovetail-{}", self.next);
    // SAFETY: each object is made with its class's own constructors, given
    // to the next, and released once the next holds it. The arrays and
    // sets are autoreleased class constructors, held by what takes them.
    // The completion block is global, made in `new`, and lives for the
    // process.
    unsafe {
      let content = send(
        send(class(c"UNMutableNotificationContent"), c"alloc"),
        c"init",
      );
      for (setter, text) in [
        (c"setTitle:", title),
        (c"setBody:", body),
      ] {
        let s = ns_string(text);
        send_with(content, setter, s);
        send(s, c"release");
      }
      if !buttons.is_empty() {
        let category_id = ns_string(&format!("{id}-buttons"));
        let make_action: unsafe extern "C" fn(Id, Sel, Id, Id, usize) -> Id =
          msg();
        let actions: Vec<Id> = buttons
          .iter()
          .take(2)
          .map(|(button, label)| {
            let (b, l) = (ns_string(button), ns_string(label));
            let a = make_action(
              class(c"UNNotificationAction"),
              sel(c"actionWithIdentifier:title:options:"),
              b,
              l,
              0,
            );
            send(b, c"release");
            send(l, c"release");
            a
          })
          .collect();
        let array: unsafe extern "C" fn(Id, Sel, *const Id, usize) -> Id =
          msg();
        let actions = array(
          class(c"NSArray"),
          sel(c"arrayWithObjects:count:"),
          actions.as_ptr(),
          actions.len(),
        );
        let empty = array(
          class(c"NSArray"),
          sel(c"arrayWithObjects:count:"),
          std::ptr::null(),
          0,
        );
        let make_category: unsafe extern "C" fn(
          Id,
          Sel,
          Id,
          Id,
          Id,
          usize,
        ) -> Id = msg();
        let category = make_category(
          class(c"UNNotificationCategory"),
          sel(c"categoryWithIdentifier:actions:intentIdentifiers:options:"),
          category_id,
          actions,
          empty,
          0,
        );
        let set = send_with(class(c"NSSet"), c"setWithObject:", category);
        send_with(self.center, c"setNotificationCategories:", set);
        send_with(content, c"setCategoryIdentifier:", category_id);
        send(category_id, c"release");
      }
      let request_id = ns_string(&id);
      let make_request: unsafe extern "C" fn(Id, Sel, Id, Id, Id) -> Id = msg();
      let request = make_request(
        class(c"UNNotificationRequest"),
        sel(c"requestWithIdentifier:content:trigger:"),
        request_id,
        content,
        std::ptr::null_mut(),
      );
      send(request_id, c"release");
      send(content, c"release");
      if request.is_null() {
        return Err("could not make the request".into());
      }
      let add: unsafe extern "C" fn(Id, Sel, Id, *mut Block) = msg();
      add(
        self.center,
        sel(c"addNotificationRequest:withCompletionHandler:"),
        request,
        self.added,
      );
    }
    CLICKS.with_borrow_mut(|c| c.push((id.clone(), on_click)));
    Ok(id)
  }
}
