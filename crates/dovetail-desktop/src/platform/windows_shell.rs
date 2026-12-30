//! Reaching the user outside the window on Windows (M23 prototype,
//! D0013), through `user32.dll`, `shell32.dll`, `ole32.dll`,
//! `advapi32.dll` and WinRT in `runtimeobject.dll`:
//!
//! - a tray icon with `Shell_NotifyIconW`, on a hidden message-only window
//!   whose messages winit's loop hands on, with a menu from
//!   `TrackPopupMenuEx` and balloon notifications;
//! - toast notifications through WinRT, called through COM by hand, with
//!   the application's id registered for the user;
//! - progress and an overlay icon on the taskbar button, with
//!   `ITaskbarList3`.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::ptr;
use std::rc::Rc;
#[cfg(feature = "prototypes")]
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use dovetail_core::TaskbarProgress;

#[cfg(feature = "prototypes")]
use crate::shell::Activation;
use crate::shell::{MenuEntry, PlatformEvent as ShellEvent};

type Handle = *mut c_void;
type HResult = i32;

const S_OK: HResult = 0;
const E_NOINTERFACE: HResult = 0x8000_4002_u32 as i32;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Guid {
  data1: u32,
  data2: u16,
  data3: u16,
  data4: [u8; 8],
}

pub(crate) const fn guid(
  data1: u32,
  data2: u16,
  data3: u16,
  data4: [u8; 8],
) -> Guid {
  Guid { data1, data2, data3, data4 }
}

const IID_IUNKNOWN: Guid = guid(0, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
#[cfg(feature = "prototypes")]
const IID_IAGILE_OBJECT: Guid = guid(
  0x94EA_2B94,
  0xE9CC,
  0x49E0,
  [
    0xC0, 0xFF, 0xEE, 0x64, 0xCA, 0x8F, 0x5B, 0x90,
  ],
);
const IID_TOAST_MANAGER_STATICS: Guid = guid(
  0x50AC_103F,
  0xD235,
  0x4598,
  [
    0xBB, 0xEF, 0x98, 0xFE, 0x4D, 0x1A, 0x3A, 0xD4,
  ],
);
const IID_TOAST_FACTORY: Guid = guid(
  0x0412_4B20,
  0x82C6,
  0x4229,
  [
    0xB1, 0x09, 0xFD, 0x9E, 0xD4, 0x66, 0x2B, 0x53,
  ],
);
const IID_XML_DOCUMENT_IO: Guid = guid(
  0x6CD0_E74E,
  0xEE65,
  0x4489,
  [
    0x9E, 0xBF, 0xCA, 0x43, 0xE8, 0x7B, 0xA6, 0x37,
  ],
);
const IID_XML_DOCUMENT: Guid = guid(
  0xF7F3_A506,
  0x1E87,
  0x42D6,
  [
    0xBC, 0xFB, 0xB8, 0xC8, 0x09, 0xFA, 0x54, 0x94,
  ],
);
#[cfg(feature = "prototypes")]
/// `TypedEventHandler<ToastNotification, IInspectable>`.
const IID_ACTIVATED_HANDLER: Guid = guid(
  0xAB54_DE2D,
  0x97D9,
  0x5528,
  [
    0xB6, 0xAD, 0x10, 0x5A, 0xFE, 0x15, 0x65, 0x30,
  ],
);
#[cfg(feature = "prototypes")]
const IID_TOAST_ACTIVATED_ARGS: Guid = guid(
  0xE3BF_92F3,
  0xC197,
  0x436F,
  [
    0x82, 0x65, 0x06, 0x25, 0x82, 0x4F, 0x8D, 0xAC,
  ],
);
#[cfg(feature = "prototypes")]
/// The prototype's toast activator class, named in the registry as its
/// application id's `CustomActivator`. Made up for the prototype.
const CLSID_ACTIVATOR: Guid = guid(
  0x6D1A_1F0B,
  0x5C2E,
  0x4E8B,
  [
    0x9F, 0x3A, 0x2B, 0x7C, 0x1D, 0x0E, 0x4A, 0x51,
  ],
);
#[cfg(feature = "prototypes")]
const CLSID_ACTIVATOR_TEXT: &str = "{6D1A1F0B-5C2E-4E8B-9F3A-2B7C1D0E4A51}";
const IID_ACTIVATION_CALLBACK: Guid = guid(
  0x53E3_1837,
  0x6600,
  0x4A81,
  [
    0x93, 0x95, 0x75, 0xCF, 0xFE, 0x74, 0x6F, 0x94,
  ],
);
const IID_CLASS_FACTORY: Guid = guid(1, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const CLASS_E_NOAGGREGATION: HResult = 0x8004_0110_u32 as i32;
const CLSCTX_LOCAL_SERVER: u32 = 4;
const REGCLS_MULTIPLEUSE: u32 = 1;
const CLSID_TASKBAR_LIST: Guid = guid(
  0x56FD_F344,
  0xFD6D,
  0x11D0,
  [
    0x95, 0x8A, 0x00, 0x60, 0x97, 0xC9, 0xA0, 0x90,
  ],
);
const IID_TASKBAR_LIST3: Guid = guid(
  0xEA1A_FB91,
  0x9E28,
  0x4B86,
  [
    0x90, 0xE9, 0x9E, 0x9F, 0x8A, 0x5E, 0xEF, 0xAF,
  ],
);

/// `WNDCLASSEXW`.
#[repr(C)]
struct WndClass {
  size: u32,
  style: u32,
  procedure: unsafe extern "system" fn(Handle, u32, usize, isize) -> isize,
  class_extra: i32,
  window_extra: i32,
  instance: Handle,
  icon: Handle,
  cursor: Handle,
  background: Handle,
  menu_name: *const u16,
  class_name: *const u16,
  small_icon: Handle,
}

/// `NOTIFYICONDATAW`, as Windows Vista and later have it.
#[repr(C)]
struct NotifyIconData {
  size: u32,
  window: Handle,
  id: u32,
  flags: u32,
  callback_message: u32,
  icon: Handle,
  tip: [u16; 128],
  state: u32,
  state_mask: u32,
  info: [u16; 256],
  version: u32,
  info_title: [u16; 64],
  info_flags: u32,
  guid: Guid,
  balloon_icon: Handle,
}

#[cfg(feature = "prototypes")]
/// `NOTIFYICONIDENTIFIER`.
#[repr(C)]
struct NotifyIconId {
  size: u32,
  window: Handle,
  id: u32,
  guid: Guid,
}

#[cfg(feature = "prototypes")]
#[repr(C)]
#[derive(Default)]
struct Rect {
  left: i32,
  top: i32,
  right: i32,
  bottom: i32,
}

#[repr(C)]
#[derive(Default)]
struct Point {
  x: i32,
  y: i32,
}

const HWND_MESSAGE: isize = -3;
const WM_NULL: u32 = 0;
const WM_APP: u32 = 0x8000;
const TRAY_MESSAGE: u32 = WM_APP + 1;
const WM_CONTEXTMENU: u32 = 0x007B;
const NIN_SELECT: u32 = 0x0400;
const NIN_KEYSELECT: u32 = 0x0401;
const NIN_BALLOONUSERCLICK: u32 = 0x0405;
const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIM_SETVERSION: u32 = 4;
const NIF_MESSAGE: u32 = 0x01;
const NIF_ICON: u32 = 0x02;
const NIF_TIP: u32 = 0x04;
const NIF_INFO: u32 = 0x10;
const NIF_SHOWTIP: u32 = 0x80;
const NIIF_INFO: u32 = 0x01;
const NOTIFYICON_VERSION_4: u32 = 4;
const MF_STRING: u32 = 0;
const MF_GRAYED: u32 = 0x01;
const MF_POPUP: u32 = 0x10;
const MF_SEPARATOR: u32 = 0x800;
const TPM_RIGHTBUTTON: u32 = 0x02;
const TPM_NONOTIFY: u32 = 0x80;
const TPM_RETURNCMD: u32 = 0x100;
const CLSCTX_INPROC_SERVER: u32 = 1;
const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
const KEY_WRITE: u32 = 0x2_0006;
const REG_SZ: u32 = 1;

#[link(name = "user32")]
unsafe extern "system" {
  fn RegisterClassExW(class: *const WndClass) -> u16;
  fn CreateWindowExW(
    ex_style: u32,
    class: *const u16,
    name: *const u16,
    style: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    parent: Handle,
    menu: Handle,
    instance: Handle,
    param: *mut c_void,
  ) -> Handle;
  fn DestroyWindow(window: Handle) -> i32;
  fn DefWindowProcW(
    window: Handle,
    message: u32,
    w: usize,
    l: isize,
  ) -> isize;
  fn RegisterWindowMessageW(name: *const u16) -> u32;
  fn CreatePopupMenu() -> Handle;
  fn AppendMenuW(
    menu: Handle,
    flags: u32,
    id: usize,
    text: *const u16,
  ) -> i32;
  fn TrackPopupMenuEx(
    menu: Handle,
    flags: u32,
    x: i32,
    y: i32,
    window: Handle,
    params: *mut c_void,
  ) -> i32;
  fn DestroyMenu(menu: Handle) -> i32;
  fn SetForegroundWindow(window: Handle) -> i32;
  fn PostMessageW(
    window: Handle,
    message: u32,
    w: usize,
    l: isize,
  ) -> i32;
  fn GetCursorPos(point: *mut Point) -> i32;
  fn CreateIcon(
    instance: Handle,
    width: i32,
    height: i32,
    planes: u8,
    bits_per_pixel: u8,
    and_bits: *const u8,
    xor_bits: *const u8,
  ) -> Handle;
  fn DestroyIcon(icon: Handle) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
  fn GetModuleHandleW(name: *const u16) -> Handle;
}

#[link(name = "shell32")]
unsafe extern "system" {
  fn Shell_NotifyIconW(
    message: u32,
    data: *mut NotifyIconData,
  ) -> i32;
  #[cfg(feature = "prototypes")]
  fn Shell_NotifyIconGetRect(
    id: *const NotifyIconId,
    rect: *mut Rect,
  ) -> HResult;
  fn SetCurrentProcessExplicitAppUserModelID(id: *const u16) -> HResult;
  #[cfg(feature = "prototypes")]
  fn SHQueryUserNotificationState(state: *mut i32) -> HResult;
}

#[link(name = "ole32")]
unsafe extern "system" {
  fn OleInitialize(reserved: *mut c_void) -> HResult;
  fn CoRegisterClassObject(
    class: *const Guid,
    object: *mut c_void,
    context: u32,
    flags: u32,
    cookie: *mut u32,
  ) -> HResult;
  fn CoRevokeClassObject(cookie: u32) -> HResult;
  fn CoCreateInstance(
    class: *const Guid,
    outer: *mut c_void,
    context: u32,
    id: *const Guid,
    object: *mut *mut c_void,
  ) -> HResult;
}

#[link(name = "advapi32")]
unsafe extern "system" {
  fn RegCreateKeyExW(
    key: isize,
    sub_key: *const u16,
    reserved: u32,
    class: *const u16,
    options: u32,
    access: u32,
    security: *mut c_void,
    result: *mut isize,
    disposition: *mut u32,
  ) -> i32;
  fn RegSetValueExW(
    key: isize,
    name: *const u16,
    reserved: u32,
    kind: u32,
    data: *const u8,
    size: u32,
  ) -> i32;
  fn RegCloseKey(key: isize) -> i32;
  fn RegDeleteKeyValueW(
    key: isize,
    sub_key: *const u16,
    name: *const u16,
  ) -> i32;
}

#[link(name = "runtimeobject")]
unsafe extern "system" {
  fn RoInitialize(kind: u32) -> HResult;
  fn RoGetActivationFactory(
    class: Handle,
    id: *const Guid,
    factory: *mut *mut c_void,
  ) -> HResult;
  fn RoActivateInstance(
    class: Handle,
    instance: *mut *mut c_void,
  ) -> HResult;
  fn WindowsCreateString(
    text: *const u16,
    length: u32,
    string: *mut Handle,
  ) -> HResult;
  fn WindowsDeleteString(string: Handle) -> HResult;
  #[cfg(feature = "prototypes")]
  fn WindowsGetStringRawBuffer(
    string: Handle,
    length: *mut u32,
  ) -> *const u16;
}

fn wide(text: &str) -> Vec<u16> {
  OsStr::new(text)
    .encode_wide()
    .chain([0])
    .collect()
}

/// Copies `text` into a fixed buffer, cut short to fit with its zero.
fn fill(
  buffer: &mut [u16],
  text: &str,
) {
  let units: Vec<u16> = OsStr::new(text).encode_wide().collect();
  let n = units.len().min(buffer.len() - 1);
  buffer[..n].copy_from_slice(&units[..n]);
  buffer[n] = 0;
}

/// The function at `index` in a COM object's method table.
///
/// # Safety
///
/// `object` must be a live COM object with at least `index + 1` methods,
/// and `F` that method's signature.
pub(super) unsafe fn method<F: Copy>(
  object: *mut c_void,
  index: usize,
) -> F {
  // SAFETY: the caller's promise: the first field of a COM object points
  // at its table of method pointers.
  unsafe {
    let table = *object.cast::<*const *const c_void>();
    std::mem::transmute_copy(&*table.add(index))
  }
}

/// Releases a COM object, if there is one.
///
/// # Safety
///
/// `object` must be null or a live COM object the caller holds.
pub(super) unsafe fn release(object: *mut c_void) {
  if !object.is_null() {
    // SAFETY: Release is the third method of every COM object.
    unsafe {
      method::<unsafe extern "system" fn(*mut c_void) -> u32>(object, 2)(
        object,
      );
    }
  }
}

/// Asks a COM object for another of its interfaces.
///
/// # Safety
///
/// `object` must be a live COM object.
unsafe fn query(
  object: *mut c_void,
  id: &Guid,
) -> Result<*mut c_void, HResult> {
  let mut out = ptr::null_mut();
  // SAFETY: QueryInterface is the first method of every COM object.
  let result = unsafe {
    method::<
      unsafe extern "system" fn(
        *mut c_void,
        *const Guid,
        *mut *mut c_void,
      ) -> HResult,
    >(object, 0)(object, id, &mut out)
  };
  if result < 0 { Err(result) } else { Ok(out) }
}

/// A WinRT string, deleted when dropped.
struct HString(Handle);

impl HString {
  fn new(text: &str) -> Result<HString, HResult> {
    let units: Vec<u16> = OsStr::new(text).encode_wide().collect();
    let mut string = ptr::null_mut();
    // SAFETY: the text and its length in UTF-16 units; the string made is
    // deleted on drop.
    let result = unsafe {
      WindowsCreateString(units.as_ptr(), units.len() as u32, &mut string)
    };
    if result < 0 {
      Err(result)
    } else {
      Ok(HString(string))
    }
  }
}

impl Drop for HString {
  fn drop(&mut self) {
    // SAFETY: the string is ours, deleted once. Null is the empty string.
    unsafe { WindowsDeleteString(self.0) };
  }
}

#[cfg(feature = "prototypes")]
/// The text of a WinRT string the caller holds.
///
/// # Safety
///
/// `string` must be a live HSTRING, or null.
unsafe fn read_hstring(string: Handle) -> String {
  let mut length = 0;
  // SAFETY: the caller's promise; the buffer lives as long as the string.
  unsafe {
    let text = WindowsGetStringRawBuffer(string, &mut length);
    if text.is_null() {
      return String::new();
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(text, length as usize))
  }
}

// ---------------------------------------------------------------------------
// The message window and the tray icon.

/// What the message window does with its messages.
struct Shell {
  window: Handle,
  on_event: Rc<dyn Fn(ShellEvent)>,
  menu: Vec<MenuEntry>,
  taskbar_created: u32,
}

thread_local! {
  static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

/// Adds `entries` to `menu`, with a menu of its own for each submenu.
///
/// # Safety
///
/// `menu` is a menu made with `CreatePopupMenu` and not destroyed.
unsafe fn fill_menu(
  menu: Handle,
  entries: &[MenuEntry],
) {
  for entry in entries {
    // SAFETY: the caller gives a live menu, and each text lives through
    // the call that copies it. A submenu's handle goes to the menu it is
    // added to, which destroys it; one that could not be added is
    // destroyed here.
    unsafe {
      match entry {
        MenuEntry::Item { id, text, enabled } => {
          let text = wide(text);
          let flags = MF_STRING | if *enabled { 0 } else { MF_GRAYED };
          AppendMenuW(menu, flags, *id as usize, text.as_ptr());
        },
        MenuEntry::Separator => {
          AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        },
        MenuEntry::Submenu { text, entries } => {
          let inner = CreatePopupMenu();
          if inner.is_null() {
            continue;
          }
          fill_menu(inner, entries);
          let text = wide(text);
          let grey = if entries.is_empty() { MF_GRAYED } else { 0 };
          let flags = MF_STRING | MF_POPUP | grey;
          if AppendMenuW(menu, flags, inner as usize, text.as_ptr()) == 0 {
            DestroyMenu(inner);
          }
        },
      }
    }
  }
}

/// Shows the tray icon's menu where the pointer is, and gives the chosen
/// entry's id.
fn show_menu(
  window: Handle,
  entries: &[MenuEntry],
) -> Option<u32> {
  // SAFETY: the menu is made, filled with wide strings that live through
  // each call, shown, and destroyed. SetForegroundWindow first and a
  // WM_NULL after are what Windows asks for, so the menu closes when the
  // user clicks elsewhere.
  unsafe {
    let menu = CreatePopupMenu();
    if menu.is_null() {
      return None;
    }
    fill_menu(menu, entries);
    let mut point = Point::default();
    GetCursorPos(&mut point);
    SetForegroundWindow(window);
    let chosen = TrackPopupMenuEx(
      menu,
      TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
      point.x,
      point.y,
      window,
      ptr::null_mut(),
    );
    PostMessageW(window, WM_NULL, 0, 0);
    DestroyMenu(menu);
    (chosen > 0).then_some(chosen as u32)
  }
}

unsafe extern "system" fn window_procedure(
  window: Handle,
  message: u32,
  w: usize,
  l: isize,
) -> isize {
  // The handler is taken out of the cell before it is called: showing a
  // menu runs a loop of its own, which calls this again.
  let found = SHELL.with_borrow(|s| {
    s.as_ref()
      .filter(|s| s.window == window)
      .map(|s| (Rc::clone(&s.on_event), s.menu.clone(), s.taskbar_created))
  });
  if let Some((on_event, menu, taskbar_created)) = found {
    if message == TRAY_MESSAGE {
      // With NOTIFYICON_VERSION_4, the event is the low word of l. A click
      // sends NIN_SELECT and also the button's own messages, so only
      // NIN_SELECT and NIN_KEYSELECT count, or each click came twice.
      match (l as u32) & 0xFFFF {
        NIN_SELECT | NIN_KEYSELECT => {
          on_event(ShellEvent::TrayClicked);
        },
        WM_CONTEXTMENU => {
          on_event(ShellEvent::MenuOpened);
          if let Some(id) = show_menu(window, &menu) {
            on_event(ShellEvent::MenuChosen(id));
          }
        },
        NIN_BALLOONUSERCLICK => on_event(ShellEvent::BalloonClicked),
        _ => {},
      }
      return 0;
    }
    if message == taskbar_created && taskbar_created != 0 {
      on_event(ShellEvent::TaskbarRestarted);
      return 0;
    }
  }
  // SAFETY: every other message gets the system's default handling.
  unsafe { DefWindowProcW(window, message, w, l) }
}

/// Makes the hidden window that gets the tray icon's messages, on this
/// thread, which must be the one winit's loop runs on.
pub(crate) fn start(on_event: Rc<dyn Fn(ShellEvent)>) -> Result<(), String> {
  let class_name = wide("DovetailShellWindow");
  // SAFETY: the class is registered once per process (a second time fails
  // harmlessly), with a procedure that lives for the process. The window
  // is message-only, so it is never shown.
  let window = unsafe {
    let instance = GetModuleHandleW(ptr::null());
    let class = WndClass {
      size: size_of::<WndClass>() as u32,
      style: 0,
      procedure: window_procedure,
      class_extra: 0,
      window_extra: 0,
      instance,
      icon: ptr::null_mut(),
      cursor: ptr::null_mut(),
      background: ptr::null_mut(),
      menu_name: ptr::null(),
      class_name: class_name.as_ptr(),
      small_icon: ptr::null_mut(),
    };
    RegisterClassExW(&class);
    CreateWindowExW(
      0,
      class_name.as_ptr(),
      ptr::null(),
      0,
      0,
      0,
      0,
      0,
      HWND_MESSAGE as Handle,
      ptr::null_mut(),
      instance,
      ptr::null_mut(),
    )
  };
  if window.is_null() {
    return Err("could not make the message window".into());
  }
  let name = wide("TaskbarCreated");
  // SAFETY: a wide string ending in a zero.
  let taskbar_created = unsafe { RegisterWindowMessageW(name.as_ptr()) };
  SHELL.with_borrow_mut(|s| {
    *s = Some(Shell {
      window,
      on_event,
      menu: Vec::new(),
      taskbar_created,
    });
  });
  Ok(())
}

/// Takes the tray icon away and closes the message window.
pub(crate) fn stop() {
  remove_tray();
  if let Some(shell) = SHELL.with_borrow_mut(Option::take) {
    // SAFETY: the window is ours, destroyed once.
    unsafe { DestroyWindow(shell.window) };
  }
}

/// Sets the menu the tray icon shows.
pub(crate) fn set_menu(entries: Vec<MenuEntry>) {
  SHELL.with_borrow_mut(|s| {
    if let Some(s) = s {
      s.menu = entries;
    }
  });
}

fn shell_window() -> Option<Handle> {
  SHELL.with_borrow(|s| s.as_ref().map(|s| s.window))
}

/// An icon made from straight RGBA pixels, destroyed when dropped.
pub(crate) struct Icon(Handle);

impl Icon {
  pub(crate) fn new(
    width: u32,
    height: u32,
    rgba: &[u8],
  ) -> Option<Icon> {
    if rgba.len() != (width * height * 4) as usize {
      return None;
    }
    let bgra: Vec<u8> = rgba
      .as_chunks::<4>()
      .0
      .iter()
      .flat_map(|p| [p[2], p[1], p[0], p[3]])
      .collect();
    // The mask is unused with alpha, but must be there: one bit a pixel,
    // each row a whole number of 16-bit words.
    let mask = vec![0u8; (width.div_ceil(16) * 2 * height) as usize];
    // SAFETY: both buffers are the size CreateIcon reads for this size,
    // 32 bits a pixel and 1 bit a pixel in the mask.
    let icon = unsafe {
      CreateIcon(
        GetModuleHandleW(ptr::null()),
        width as i32,
        height as i32,
        1,
        32,
        mask.as_ptr(),
        bgra.as_ptr(),
      )
    };
    (!icon.is_null()).then_some(Icon(icon))
  }
}

impl Drop for Icon {
  fn drop(&mut self) {
    // SAFETY: the icon is ours, destroyed once.
    unsafe { DestroyIcon(self.0) };
  }
}

fn notify_data(window: Handle) -> NotifyIconData {
  NotifyIconData {
    size: size_of::<NotifyIconData>() as u32,
    window,
    id: 1,
    flags: 0,
    callback_message: TRAY_MESSAGE,
    icon: ptr::null_mut(),
    tip: [0; 128],
    state: 0,
    state_mask: 0,
    info: [0; 256],
    version: 0,
    info_title: [0; 64],
    info_flags: 0,
    guid: guid(0, 0, 0, [0; 8]),
    balloon_icon: ptr::null_mut(),
  }
}

/// Adds the tray icon, or changes it if it is there. False when the
/// system refused.
pub(crate) fn set_tray(
  icon: &Icon,
  tooltip: &str,
  adding: bool,
) -> bool {
  let Some(window) = shell_window() else {
    return false;
  };
  let mut data = notify_data(window);
  data.flags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
  data.icon = icon.0;
  fill(&mut data.tip, tooltip);
  // SAFETY: the data is filled in and its size given; the icon lives
  // while it is shown, as the caller keeps it.
  unsafe {
    if adding {
      if Shell_NotifyIconW(NIM_ADD, &mut data) == 0 {
        return false;
      }
      data.version = NOTIFYICON_VERSION_4;
      Shell_NotifyIconW(NIM_SETVERSION, &mut data) != 0
    } else {
      Shell_NotifyIconW(NIM_MODIFY, &mut data) != 0
    }
  }
}

/// Takes the tray icon away.
pub(crate) fn remove_tray() {
  if let Some(window) = shell_window() {
    let mut data = notify_data(window);
    // SAFETY: as in set_tray.
    unsafe { Shell_NotifyIconW(NIM_DELETE, &mut data) };
  }
}

#[cfg(feature = "prototypes")]
/// Where the tray icon is on the screen, in pixels: left, top, right and
/// bottom. `None` when it is not shown, or is in the overflow.
pub(crate) fn tray_rect() -> Option<[i32; 4]> {
  let window = shell_window()?;
  let id = NotifyIconId {
    size: size_of::<NotifyIconId>() as u32,
    window,
    id: 1,
    guid: guid(0, 0, 0, [0; 8]),
  };
  let mut rect = Rect::default();
  // SAFETY: the identifier and the rectangle are locals of the right type.
  let result = unsafe { Shell_NotifyIconGetRect(&id, &mut rect) };
  (result >= 0).then_some([
    rect.left,
    rect.top,
    rect.right,
    rect.bottom,
  ])
}

#[cfg(feature = "prototypes")]
/// Whether the user can be shown notifications now, as
/// `SHQueryUserNotificationState` says: 5 when they can, and otherwise
/// why not (1 away or locked, 2 busy with a full-screen program, 3 a
/// full-screen game, 4 presenting, 6 quiet time after signing in, 7 a
/// full-screen Store application).
pub(crate) fn notification_state() -> Option<i32> {
  let mut state = 0;
  // SAFETY: the state is a local of the right type.
  let result = unsafe { SHQueryUserNotificationState(&mut state) };
  (result >= 0).then_some(state)
}

/// Shows a balloon notification from the tray icon, which must be there.
pub(crate) fn balloon(
  title: &str,
  text: &str,
) -> bool {
  let Some(window) = shell_window() else {
    return false;
  };
  let mut data = notify_data(window);
  data.flags = NIF_INFO;
  data.info_flags = NIIF_INFO;
  fill(&mut data.info_title, title);
  fill(&mut data.info, text);
  // SAFETY: as in set_tray.
  unsafe { Shell_NotifyIconW(NIM_MODIFY, &mut data) != 0 }
}

// ---------------------------------------------------------------------------
// Toast notifications.

#[cfg(feature = "prototypes")]
/// The handler for a toast's `Activated` event: a COM object, called on a
/// thread of the system's, so its count is atomic and what it calls is
/// `Send` and `Sync`.
#[repr(C)]
struct Activated {
  methods: *const ActivatedMethods,
  references: AtomicU32,
  on_activated: Arc<dyn Fn(String) + Send + Sync>,
}

#[cfg(feature = "prototypes")]
#[repr(C)]
struct ActivatedMethods {
  query_interface: unsafe extern "system" fn(
    *mut Activated,
    *const Guid,
    *mut *mut c_void,
  ) -> HResult,
  add_ref: unsafe extern "system" fn(*mut Activated) -> u32,
  release: unsafe extern "system" fn(*mut Activated) -> u32,
  invoke: unsafe extern "system" fn(
    *mut Activated,
    *mut c_void,
    *mut c_void,
  ) -> HResult,
}

#[cfg(feature = "prototypes")]
static ACTIVATED_METHODS: ActivatedMethods = ActivatedMethods {
  query_interface: activated_query_interface,
  add_ref: activated_add_ref,
  release: activated_release,
  invoke: activated_invoke,
};

#[cfg(feature = "prototypes")]
unsafe extern "system" fn activated_query_interface(
  this: *mut Activated,
  id: *const Guid,
  object: *mut *mut c_void,
) -> HResult {
  // SAFETY: COM passes a live object, an id and a place for the answer.
  // The handler can be called from any thread, so it says it is agile.
  unsafe {
    let id = *id;
    if id == IID_IUNKNOWN
      || id == IID_IAGILE_OBJECT
      || id == IID_ACTIVATED_HANDLER
    {
      activated_add_ref(this);
      *object = this.cast();
      S_OK
    } else {
      *object = ptr::null_mut();
      E_NOINTERFACE
    }
  }
}

#[cfg(feature = "prototypes")]
unsafe extern "system" fn activated_add_ref(this: *mut Activated) -> u32 {
  // SAFETY: COM only calls this on a live object.
  unsafe { (*this).references.fetch_add(1, Ordering::Relaxed) + 1 }
}

#[cfg(feature = "prototypes")]
unsafe extern "system" fn activated_release(this: *mut Activated) -> u32 {
  // SAFETY: as in add_ref. The last release frees what Box::into_raw made.
  unsafe {
    let n = (*this).references.fetch_sub(1, Ordering::AcqRel) - 1;
    if n == 0 {
      drop(Box::from_raw(this));
    }
    n
  }
}

#[cfg(feature = "prototypes")]
unsafe extern "system" fn activated_invoke(
  this: *mut Activated,
  _sender: *mut c_void,
  args: *mut c_void,
) -> HResult {
  // SAFETY: the system gives this live object and the event's arguments,
  // an IInspectable that is an IToastActivatedEventArgs, whose first own
  // method gives the arguments as an HSTRING the caller frees.
  unsafe {
    let mut arguments = String::new();
    if !args.is_null()
      && let Ok(activated) = query(args, &IID_TOAST_ACTIVATED_ARGS)
    {
      let mut string = ptr::null_mut();
      let get: unsafe extern "system" fn(*mut c_void, *mut Handle) -> HResult =
        method(activated, 6);
      if get(activated, &mut string) >= 0 {
        arguments = read_hstring(string);
        WindowsDeleteString(string);
      }
      release(activated);
    }
    ((*this).on_activated)(arguments);
  }
  S_OK
}

/// What the activator calls with a clicked toast's arguments.
pub(crate) type OnActivate = Arc<dyn Fn(String) + Send + Sync>;

static ON_ACTIVATE: Mutex<Option<OnActivate>> = Mutex::new(None);

/// A COM object with no state: only its method table. One static object
/// serves every call, so counting references is not needed.
#[repr(C)]
struct Stateless {
  methods: *const c_void,
}

// SAFETY: the object holds only a pointer to a static table of functions,
// which is never written.
unsafe impl Sync for Stateless {}

/// `INotificationActivationCallback`'s methods.
#[repr(C)]
struct CallbackMethods {
  query_interface: unsafe extern "system" fn(
    *mut Stateless,
    *const Guid,
    *mut *mut c_void,
  ) -> HResult,
  add_ref: unsafe extern "system" fn(*mut Stateless) -> u32,
  release: unsafe extern "system" fn(*mut Stateless) -> u32,
  activate: unsafe extern "system" fn(
    *mut Stateless,
    *const u16,
    *const u16,
    *const c_void,
    u32,
  ) -> HResult,
}

/// `IClassFactory`'s methods.
#[repr(C)]
struct FactoryMethods {
  query_interface: unsafe extern "system" fn(
    *mut Stateless,
    *const Guid,
    *mut *mut c_void,
  ) -> HResult,
  add_ref: unsafe extern "system" fn(*mut Stateless) -> u32,
  release: unsafe extern "system" fn(*mut Stateless) -> u32,
  create_instance: unsafe extern "system" fn(
    *mut Stateless,
    *mut c_void,
    *const Guid,
    *mut *mut c_void,
  ) -> HResult,
  lock_server: unsafe extern "system" fn(*mut Stateless, i32) -> HResult,
}

static CALLBACK_METHODS: CallbackMethods = CallbackMethods {
  query_interface: callback_query_interface,
  add_ref: stateless_count,
  release: stateless_count,
  activate: callback_activate,
};

static FACTORY_METHODS: FactoryMethods = FactoryMethods {
  query_interface: factory_query_interface,
  add_ref: stateless_count,
  release: stateless_count,
  create_instance: factory_create_instance,
  lock_server: factory_lock_server,
};

static CALLBACK: Stateless = Stateless {
  methods: (&raw const CALLBACK_METHODS).cast(),
};
static FACTORY: Stateless = Stateless {
  methods: (&raw const FACTORY_METHODS).cast(),
};

unsafe extern "system" fn stateless_count(_: *mut Stateless) -> u32 {
  1
}

unsafe extern "system" fn callback_query_interface(
  this: *mut Stateless,
  id: *const Guid,
  object: *mut *mut c_void,
) -> HResult {
  // SAFETY: COM passes an id and a place for the answer.
  unsafe {
    if *id == IID_IUNKNOWN || *id == IID_ACTIVATION_CALLBACK {
      *object = this.cast();
      S_OK
    } else {
      *object = ptr::null_mut();
      E_NOINTERFACE
    }
  }
}

/// A wide string ending in a zero, as text.
///
/// # Safety
///
/// `text` must be null or point at UTF-16 ending in a zero.
unsafe fn read_wide(text: *const u16) -> String {
  if text.is_null() {
    return String::new();
  }
  // SAFETY: the caller's promise: every unit up to the zero is readable.
  unsafe {
    let mut n = 0;
    while *text.add(n) != 0 {
      n += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(text, n))
  }
}

unsafe extern "system" fn callback_activate(
  _: *mut Stateless,
  _app_id: *const u16,
  arguments: *const u16,
  _data: *const c_void,
  _count: u32,
) -> HResult {
  // SAFETY: Windows gives the clicked toast's arguments as a wide string
  // ending in a zero.
  let arguments = unsafe { read_wide(arguments) };
  let on_activate = ON_ACTIVATE.lock().ok().and_then(|a| a.clone());
  if let Some(on_activate) = on_activate {
    on_activate(arguments);
  }
  S_OK
}

unsafe extern "system" fn factory_query_interface(
  this: *mut Stateless,
  id: *const Guid,
  object: *mut *mut c_void,
) -> HResult {
  // SAFETY: COM passes an id and a place for the answer.
  unsafe {
    if *id == IID_IUNKNOWN || *id == IID_CLASS_FACTORY {
      *object = this.cast();
      S_OK
    } else {
      *object = ptr::null_mut();
      E_NOINTERFACE
    }
  }
}

unsafe extern "system" fn factory_create_instance(
  _: *mut Stateless,
  outer: *mut c_void,
  id: *const Guid,
  object: *mut *mut c_void,
) -> HResult {
  if !outer.is_null() {
    return CLASS_E_NOAGGREGATION;
  }
  // SAFETY: COM passes an id and a place for the answer; the callback is
  // a static object, never written.
  unsafe {
    callback_query_interface((&raw const CALLBACK).cast_mut(), id, object)
  }
}

unsafe extern "system" fn factory_lock_server(
  _: *mut Stateless,
  _: i32,
) -> HResult {
  S_OK
}

/// Sets a string value under `HKEY_CURRENT_USER`, making the key if it is
/// not there. `None` sets the key's default value.
pub(crate) fn set_user_string(
  path: &str,
  name: Option<&str>,
  value: &str,
) -> bool {
  let path = wide(path);
  let name = name.map(wide);
  let value = wide(value);
  let mut key = 0isize;
  // SAFETY: wide strings ending in zeros, the value's length in bytes with
  // its zero, and a key that is closed.
  unsafe {
    if RegCreateKeyExW(
      HKEY_CURRENT_USER,
      path.as_ptr(),
      0,
      ptr::null(),
      0,
      KEY_WRITE,
      ptr::null_mut(),
      &mut key,
      ptr::null_mut(),
    ) != 0
    {
      return false;
    }
    let done = RegSetValueExW(
      key,
      name.as_ref().map_or(ptr::null(), |n| n.as_ptr()),
      0,
      REG_SZ,
      value.as_ptr().cast(),
      (value.len() * 2) as u32,
    ) == 0;
    RegCloseKey(key);
    done
  }
}

const CLSID_SHELL_LINK: Guid =
  guid(0x0002_1401, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_SHELL_LINK: Guid =
  guid(0x0002_14F9, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_PROPERTY_STORE: Guid = guid(
  0x886D_8EEB,
  0x8CF2,
  0x4446,
  [
    0x8D, 0x02, 0xCD, 0xBA, 0x1D, 0xBD, 0xCF, 0x99,
  ],
);
const IID_PERSIST_FILE: Guid =
  guid(0x0000_010B, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
/// The format id of the `System.AppUserModel` properties.
const APP_USER_MODEL: Guid = guid(
  0x9F4C_2855,
  0x9F79,
  0x4B39,
  [
    0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3,
  ],
);
const VT_LPWSTR: u16 = 31;
const VT_CLSID: u16 = 72;

/// `PROPERTYKEY`.
#[repr(C)]
struct PropertyKey {
  format: Guid,
  id: u32,
}

/// `PROPVARIANT` holding a pointer: a string or a GUID.
#[repr(C)]
struct PropVariant {
  kind: u16,
  reserved: [u16; 3],
  pointer: *const c_void,
  padding: usize,
}

/// Sets this process's application id, which windows, the taskbar and
/// notifications use (M27).
pub(crate) fn set_app_id(id: &str) {
  let id = wide(id);
  // SAFETY: a wide string ending in a zero, read during the call.
  unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
}

/// Where the prototype's Start menu shortcut goes.
pub(crate) fn shortcut_path(name: &str) -> Option<std::path::PathBuf> {
  std::env::var_os("APPDATA").map(|d| {
    std::path::PathBuf::from(d)
      .join(r"Microsoft\Windows\Start Menu\Programs")
      .join(format!("{name}.lnk"))
  })
}

#[cfg(feature = "prototypes")]
/// Makes a Start menu shortcut to this program, named `name`, carrying the
/// application id and the toast activator's class, as Windows asks of
/// unpackaged programs whose toasts are clicked.
fn make_shortcut(
  app_id: &str,
  name: &str,
) -> Result<(), String> {
  let path = shortcut_path(name).ok_or("no APPDATA folder")?;
  let exe = std::env::current_exe().map_err(|e| e.to_string())?;
  shortcut_to(&path, &exe, app_id, CLSID_ACTIVATOR)
}

/// A GUID from its text, such as `{6D1A1F0B-5C2E-4E8B-9F3A-2B7C1D0E4A51}`.
pub(crate) fn parse_guid(text: &str) -> Option<Guid> {
  let hex: String = text
    .chars()
    .filter(char::is_ascii_hexdigit)
    .collect();
  if hex.len() != 32 {
    return None;
  }
  let n = |from: usize, len: usize| {
    u64::from_str_radix(&hex[from..from + len], 16).ok()
  };
  let mut tail = [0u8; 8];
  for (i, b) in tail.iter_mut().enumerate() {
    *b = n(16 + i * 2, 2)? as u8;
  }
  Some(guid(
    n(0, 8)? as u32,
    n(8, 4)? as u16,
    n(12, 4)? as u16,
    tail,
  ))
}

/// Makes a shortcut at `path` to `target`, carrying the application id
/// `app_id` and the toast activator's class `activator` (M23, M27).
pub(crate) fn shortcut_to(
  path: &std::path::Path,
  target: &std::path::Path,
  app_id: &str,
  activator: Guid,
) -> Result<(), String> {
  let (exe, path, id) = (
    wide(&target.to_string_lossy()),
    wide(&path.to_string_lossy()),
    wide(app_id),
  );
  // SAFETY: a ShellLink is made with COM on this thread; SetPath is
  // IShellLinkW's method 20; the property store's SetValue and Commit are
  // its methods 6 and 7, given keys and PROPVARIANTs whose pointers live
  // through each call; IPersistFile's Save is its method 6. Every object
  // is released once.
  unsafe {
    OleInitialize(ptr::null_mut());
    let mut link = ptr::null_mut();
    let result = CoCreateInstance(
      &CLSID_SHELL_LINK,
      ptr::null_mut(),
      CLSCTX_INPROC_SERVER,
      &IID_SHELL_LINK,
      &mut link,
    );
    if result < 0 {
      return Err(format!("ShellLink: {result:#x}"));
    }
    let set_path: unsafe extern "system" fn(
      *mut c_void,
      *const u16,
    ) -> HResult = method(link, 20);
    set_path(link, exe.as_ptr());
    let store = match query(link, &IID_PROPERTY_STORE) {
      Ok(s) => s,
      Err(e) => {
        release(link);
        return Err(format!("IPropertyStore: {e:#x}"));
      },
    };
    let set: unsafe extern "system" fn(
      *mut c_void,
      *const PropertyKey,
      *const PropVariant,
    ) -> HResult = method(store, 6);
    let id_value = PropVariant {
      kind: VT_LPWSTR,
      reserved: [0; 3],
      pointer: id.as_ptr().cast(),
      padding: 0,
    };
    let class = activator;
    let class_value = PropVariant {
      kind: VT_CLSID,
      reserved: [0; 3],
      pointer: (&raw const class).cast(),
      padding: 0,
    };
    let r1 = set(
      store,
      &PropertyKey { format: APP_USER_MODEL, id: 5 },
      &id_value,
    );
    let r2 = set(
      store,
      &PropertyKey { format: APP_USER_MODEL, id: 26 },
      &class_value,
    );
    let commit: unsafe extern "system" fn(*mut c_void) -> HResult =
      method(store, 7);
    let r3 = commit(store);
    release(store);
    if r1 < 0 || r2 < 0 || r3 < 0 {
      release(link);
      return Err(format!(
        "the shortcut's properties: {r1:#x} {r2:#x} {r3:#x}"
      ));
    }
    let file = match query(link, &IID_PERSIST_FILE) {
      Ok(f) => f,
      Err(e) => {
        release(link);
        return Err(format!("IPersistFile: {e:#x}"));
      },
    };
    let save: unsafe extern "system" fn(
      *mut c_void,
      *const u16,
      i32,
    ) -> HResult = method(file, 6);
    let result = save(file, path.as_ptr(), 1);
    release(file);
    release(link);
    if result < 0 {
      return Err(format!("saving the shortcut: {result:#x}"));
    }
  }
  Ok(())
}

/// Shows toast notifications for one application id.
pub(crate) struct Toaster {
  notifier: *mut c_void,
  factory: *mut c_void,
  /// The activator's registration, taken away when the Toaster goes.
  cookie: Option<u32>,
  /// Toasts shown, each with its key, kept so their events still come
  /// and so they can be hidden.
  shown: Vec<(u64, *mut c_void)>,
}

impl Toaster {
  #[cfg(feature = "prototypes")]
  /// Registers `app_id` for the user with `name`, and makes a notifier for
  /// it. The error is the step that failed and its HRESULT.
  pub(crate) fn new(
    app_id: &str,
    name: &str,
    activation: Activation,
  ) -> Result<Toaster, String> {
    // The application id's name, for the notification's header. With an
    // activator, its class and this program to start for it; named in the
    // registry as the id's `CustomActivator`, or on a Start menu shortcut.
    let key = format!(r"Software\Classes\AppUserModelId\{app_id}");
    if activation != Activation::Registry {
      let (path, value) = (wide(&key), wide("CustomActivator"));
      // SAFETY: wide strings ending in zeros. A value that is not there
      // gives an error, which does not matter.
      unsafe {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, path.as_ptr(), value.as_ptr())
      };
    }
    if activation != Activation::Shortcut
      && let Some(path) = shortcut_path(name)
    {
      let _ = std::fs::remove_file(path);
    }
    let registered = set_user_string(&key, Some("DisplayName"), name)
      && (activation != Activation::Registry
        || set_user_string(
          &key,
          Some("CustomActivator"),
          CLSID_ACTIVATOR_TEXT,
        ))
      && (activation == Activation::None
        || std::env::current_exe().is_ok_and(|exe| {
          set_user_string(
            &format!(
              r"Software\Classes\CLSID\{CLSID_ACTIVATOR_TEXT}\LocalServer32"
            ),
            None,
            &format!("\"{}\"", exe.display()),
          )
        }));
    if activation == Activation::Shortcut {
      make_shortcut(app_id, name)?;
    }
    if !registered {
      return Err("could not register the application id".into());
    }
    Toaster::make(
      app_id,
      (activation != Activation::None).then_some(CLSID_ACTIVATOR),
    )
  }

  /// Sets up toasts for an application with an identity (M23, D0033):
  /// `app_id` is registered for the user with `name`, and its activator's
  /// class `activator`, such as `{6D1A…}`, with this program to start for
  /// it. The Start menu shortcut that carries both is made by its
  /// installer, or by [`ensure_shortcut`] while developing. No
  /// `CustomActivator` is named: with it, Windows showed no toasts.
  pub(crate) fn for_app(
    app_id: &str,
    name: &str,
    activator: &str,
  ) -> Result<Toaster, String> {
    let class = parse_guid(activator).ok_or("the activator is not a GUID")?;
    let key = format!(r"Software\Classes\AppUserModelId\{app_id}");
    let (path, value) = (wide(&key), wide("CustomActivator"));
    // SAFETY: wide strings ending in zeros. A value that is not there
    // gives an error, which does not matter.
    unsafe {
      RegDeleteKeyValueW(HKEY_CURRENT_USER, path.as_ptr(), value.as_ptr())
    };
    let registered = set_user_string(&key, Some("DisplayName"), name)
      && std::env::current_exe().is_ok_and(|exe| {
        set_user_string(
          &format!(r"Software\Classes\CLSID\{activator}\LocalServer32"),
          None,
          &format!("\"{}\"", exe.display()),
        )
      });
    if !registered {
      return Err("could not register the application id".into());
    }
    Toaster::make(app_id, Some(class))
  }

  /// Makes the notifier for `app_id`, and registers the activator's
  /// class `activator`, if any, while this program runs.
  fn make(
    app_id: &str,
    activator: Option<Guid>,
  ) -> Result<Toaster, String> {
    let id = wide(app_id);
    // SAFETY: a wide string ending in a zero.
    unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    // SAFETY: WinRT on this thread, which OLE may already have set up as a
    // single-threaded apartment; either answer is fine. Each factory and
    // object is released by the Toaster.
    unsafe {
      OleInitialize(ptr::null_mut());
      RoInitialize(0);
      let class =
        HString::new("Windows.UI.Notifications.ToastNotificationManager")
          .map_err(|e| format!("a string: {e:#x}"))?;
      let mut statics = ptr::null_mut();
      let result = RoGetActivationFactory(
        class.0,
        &IID_TOAST_MANAGER_STATICS,
        &mut statics,
      );
      if result < 0 {
        return Err(format!("the toast manager: {result:#x}"));
      }
      let id = HString::new(app_id).map_err(|e| format!("a string: {e:#x}"))?;
      let mut notifier = ptr::null_mut();
      let create: unsafe extern "system" fn(
        *mut c_void,
        Handle,
        *mut *mut c_void,
      ) -> HResult = method(statics, 7);
      let result = create(statics, id.0, &mut notifier);
      release(statics);
      if result < 0 {
        return Err(format!("CreateToastNotifierWithId: {result:#x}"));
      }
      let class = HString::new("Windows.UI.Notifications.ToastNotification")
        .map_err(|e| format!("a string: {e:#x}"))?;
      let mut factory = ptr::null_mut();
      let result =
        RoGetActivationFactory(class.0, &IID_TOAST_FACTORY, &mut factory);
      if result < 0 {
        release(notifier);
        return Err(format!("the toast factory: {result:#x}"));
      }
      // The activator, while this program runs. COM calls it on this
      // thread, through the messages winit's loop hands on.
      let mut cookie = 0;
      let result = match activator {
        None => -1,
        Some(class) => CoRegisterClassObject(
          &class,
          (&raw const FACTORY).cast_mut().cast(),
          CLSCTX_LOCAL_SERVER,
          REGCLS_MULTIPLEUSE,
          &mut cookie,
        ),
      };
      let cookie = (result >= 0).then_some(cookie);
      Ok(Toaster {
        notifier,
        factory,
        cookie,
        shown: Vec::new(),
      })
    }
  }

  #[cfg(feature = "prototypes")]
  /// Whether COM took the activator, which Windows calls when a toast is
  /// clicked.
  pub(crate) fn has_activator(&self) -> bool {
    self.cookie.is_some()
  }

  #[cfg(feature = "prototypes")]
  /// Whether the system shows this application's toasts: 0 when it does,
  /// and otherwise why not, as `NotificationSetting` says.
  pub(crate) fn setting(&self) -> Result<i32, i32> {
    let mut setting = 0;
    // SAFETY: get_Setting is IToastNotifier's third own method.
    let result = unsafe {
      let get: unsafe extern "system" fn(*mut c_void, *mut i32) -> HResult =
        method(self.notifier, 8);
      get(self.notifier, &mut setting)
    };
    if result < 0 { Err(result) } else { Ok(setting) }
  }

  #[cfg(feature = "prototypes")]
  /// Shows a toast made from `xml`. `on_activated` is called, on a thread
  /// of the system's, with the arguments of what was clicked.
  pub(crate) fn show(
    &mut self,
    xml: &str,
    on_activated: Arc<dyn Fn(String) + Send + Sync>,
  ) -> Result<(), String> {
    let by_activator = Arc::clone(&on_activated);
    set_on_activate(Some(Arc::new(move |arguments: String| {
      by_activator(format!("{arguments} (activator)"));
    })));
    let toast = self.create(xml)?;
    // SAFETY: add_Activated is IToastNotification's method 11, given a
    // handler that it holds a reference to.
    unsafe {
      let handler = Box::into_raw(Box::new(Activated {
        methods: &ACTIVATED_METHODS,
        references: AtomicU32::new(1),
        on_activated,
      }));
      let mut token = 0i64;
      let add: unsafe extern "system" fn(
        *mut c_void,
        *mut Activated,
        *mut i64,
      ) -> HResult = method(toast, 11);
      let result = add(toast, handler, &mut token);
      activated_release(handler);
      if result < 0 {
        release(toast);
        return Err(format!("add_Activated: {result:#x}"));
      }
    }
    self.show_toast(0, toast)
  }

  /// Shows a toast made from `xml`, known by `key`. Its clicks come back
  /// through the activator only (D0033), set with [`set_on_activate`].
  pub(crate) fn show_keyed(
    &mut self,
    key: u64,
    xml: &str,
  ) -> Result<(), String> {
    let toast = self.create(xml)?;
    self.show_toast(key, toast)
  }

  /// Hides the toast known by `key`, if it is still shown.
  pub(crate) fn hide(
    &mut self,
    key: u64,
  ) {
    let Some(at) = self.shown.iter().position(|(k, _)| *k == key) else {
      return;
    };
    let (_, toast) = self.shown.remove(at);
    // SAFETY: Hide is IToastNotifier's method 7, given a toast it showed,
    // which is ours and released once.
    unsafe {
      let hide: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HResult =
        method(self.notifier, 7);
      hide(self.notifier, toast);
      release(toast);
    }
  }

  fn show_toast(
    &mut self,
    key: u64,
    toast: *mut c_void,
  ) -> Result<(), String> {
    // SAFETY: Show is IToastNotifier's method 6; the toast is kept until
    // the Toaster goes, or released here if it was refused.
    unsafe {
      let show: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HResult =
        method(self.notifier, 6);
      let result = show(self.notifier, toast);
      if result < 0 {
        release(toast);
        return Err(format!("Show: {result:#x}"));
      }
    }
    self.shown.push((key, toast));
    Ok(())
  }

  /// A toast made from `xml`, ours to release.
  fn create(
    &self,
    xml: &str,
  ) -> Result<*mut c_void, String> {
    // SAFETY: each object is made by WinRT, used through its own methods at
    // the indexes its interface declares, and released here, except the
    // toast, which is given to the caller.
    unsafe {
      let class = HString::new("Windows.Data.Xml.Dom.XmlDocument")
        .map_err(|e| format!("a string: {e:#x}"))?;
      let mut document = ptr::null_mut();
      let result = RoActivateInstance(class.0, &mut document);
      if result < 0 {
        return Err(format!("an XML document: {result:#x}"));
      }
      let io = query(document, &IID_XML_DOCUMENT_IO);
      let typed = query(document, &IID_XML_DOCUMENT);
      release(document);
      let (io, typed) = match (io, typed) {
        (Ok(io), Ok(typed)) => (io, typed),
        (io, typed) => {
          for o in [io, typed].into_iter().flatten() {
            release(o);
          }
          return Err("the XML document's interfaces".into());
        },
      };
      let text = HString::new(xml).map_err(|e| format!("a string: {e:#x}"))?;
      let load: unsafe extern "system" fn(*mut c_void, Handle) -> HResult =
        method(io, 6);
      let result = load(io, text.0);
      release(io);
      if result < 0 {
        release(typed);
        return Err(format!("LoadXml: {result:#x}"));
      }
      let mut toast = ptr::null_mut();
      let create: unsafe extern "system" fn(
        *mut c_void,
        *mut c_void,
        *mut *mut c_void,
      ) -> HResult = method(self.factory, 6);
      let result = create(self.factory, typed, &mut toast);
      release(typed);
      if result < 0 {
        return Err(format!("CreateToastNotification: {result:#x}"));
      }
      Ok(toast)
    }
  }
}

/// Sets what a clicked toast's arguments are given to, on a thread of the
/// system's, or nothing.
pub(crate) fn set_on_activate(on_activate: Option<OnActivate>) {
  if let Ok(mut a) = ON_ACTIVATE.lock() {
    *a = on_activate;
  }
}

/// Makes the Start menu shortcut named `name` to this program, carrying
/// `app_id` and the activator's class `activator`, unless one is there:
/// what `dovetail dev` needs for toasts' clicks to come back (D0033).
pub(crate) fn ensure_shortcut(
  app_id: &str,
  name: &str,
  activator: &str,
) -> Result<(), String> {
  let path = shortcut_path(name).ok_or("no APPDATA folder")?;
  if path.exists() {
    return Ok(());
  }
  let class = parse_guid(activator).ok_or("the activator is not a GUID")?;
  let exe = std::env::current_exe().map_err(|e| e.to_string())?;
  shortcut_to(&path, &exe, app_id, class)
}

impl Drop for Toaster {
  fn drop(&mut self) {
    // SAFETY: each is ours, released once.
    unsafe {
      for (_, toast) in self.shown.drain(..) {
        release(toast);
      }
      release(self.factory);
      release(self.notifier);
      if let Some(cookie) = self.cookie {
        CoRevokeClassObject(cookie);
      }
    }
  }
}

// ---------------------------------------------------------------------------
// The taskbar button.

/// `ITaskbarList3`, released when dropped.
pub(crate) struct Taskbar(*mut c_void);

impl Taskbar {
  pub(crate) fn new() -> Result<Taskbar, i32> {
    let mut list = ptr::null_mut();
    // SAFETY: COM on this thread, as OLE sets it up; the object is made,
    // set up with HrInit (its fourth method), and released on drop.
    unsafe {
      OleInitialize(ptr::null_mut());
      let result = CoCreateInstance(
        &CLSID_TASKBAR_LIST,
        ptr::null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_TASKBAR_LIST3,
        &mut list,
      );
      if result < 0 {
        return Err(result);
      }
      let init: unsafe extern "system" fn(*mut c_void) -> HResult =
        method(list, 3);
      let result = init(list);
      if result < 0 {
        release(list);
        return Err(result);
      }
    }
    Ok(Taskbar(list))
  }

  /// Shows `progress` on `window`'s taskbar button. The error is the
  /// HRESULT.
  pub(crate) fn progress(
    &self,
    window: isize,
    progress: TaskbarProgress,
  ) -> Result<(), i32> {
    const TOTAL: u64 = 10_000;
    let (state, done) = match progress {
      TaskbarProgress::None => (0, None),
      TaskbarProgress::Unknown => (1, None),
      TaskbarProgress::Normal(f) => (2, Some(f)),
      TaskbarProgress::Failed(f) => (4, Some(f)),
      TaskbarProgress::Paused(f) => (8, Some(f)),
    };
    // SAFETY: SetProgressValue and SetProgressState are ITaskbarList3's
    // methods 9 and 10, on a live window.
    unsafe {
      if let Some(f) = done {
        let set: unsafe extern "system" fn(
          *mut c_void,
          Handle,
          u64,
          u64,
        ) -> HResult = method(self.0, 9);
        let done = (f64::from(f.clamp(0.0, 1.0)) * TOTAL as f64) as u64;
        let result = set(self.0, window as Handle, done, TOTAL);
        if result < 0 {
          return Err(result);
        }
      }
      let set: unsafe extern "system" fn(*mut c_void, Handle, u32) -> HResult =
        method(self.0, 10);
      let result = set(self.0, window as Handle, state);
      if result < 0 { Err(result) } else { Ok(()) }
    }
  }

  /// Puts `icon` over `window`'s taskbar button, or takes it away, with a
  /// description for assistive tools.
  pub(crate) fn overlay(
    &self,
    window: isize,
    icon: Option<&Icon>,
    description: &str,
  ) -> Result<(), i32> {
    let text = wide(description);
    // SAFETY: SetOverlayIcon is ITaskbarList3's method 18; the icon may be
    // null, and the system copies it.
    let result = unsafe {
      let set: unsafe extern "system" fn(
        *mut c_void,
        Handle,
        Handle,
        *const u16,
      ) -> HResult = method(self.0, 18);
      set(
        self.0,
        window as Handle,
        icon.map_or(ptr::null_mut(), |i| i.0),
        text.as_ptr(),
      )
    };
    if result < 0 { Err(result) } else { Ok(()) }
  }
}

impl Drop for Taskbar {
  fn drop(&mut self) {
    // SAFETY: ours, released once.
    unsafe { release(self.0) };
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  #[cfg(target_pointer_width = "64")]
  fn the_structures_are_the_size_windows_expects() {
    assert_eq!(size_of::<NotifyIconData>(), 976);
    assert_eq!(size_of::<WndClass>(), 80);
    #[cfg(feature = "prototypes")]
    assert_eq!(size_of::<NotifyIconId>(), 40);
  }
}
