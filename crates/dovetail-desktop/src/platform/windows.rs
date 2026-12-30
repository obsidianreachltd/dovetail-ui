//! The Windows clipboard, through the Win32 clipboard functions in
//! `user32.dll` and the global memory functions in `kernel32.dll`, and the
//! caret blink time and display language the user chose (D0013). Text is exchanged as `CF_UNICODETEXT`: UTF-16 ending in a zero.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr;
use std::thread;
use std::time::Duration;

use dovetail_core::ClipFormat;
use dovetail_core::host::Clipboard;

/// `SW_SHOWNORMAL`.
const SW_SHOWNORMAL: i32 = 1;

#[link(name = "shell32")]
unsafe extern "system" {
  fn ShellExecuteW(
    window: Handle,
    verb: *const u16,
    file: *const u16,
    parameters: *const u16,
    folder: *const u16,
    show: i32,
  ) -> Handle;
}

type Handle = *mut c_void;

const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;

#[link(name = "user32")]
unsafe extern "system" {
  fn OpenClipboard(owner: Handle) -> i32;
  fn CloseClipboard() -> i32;
  fn EmptyClipboard() -> i32;
  fn GetClipboardData(format: u32) -> Handle;
  fn SetClipboardData(
    format: u32,
    memory: Handle,
  ) -> Handle;
  fn GetCaretBlinkTime() -> u32;
  fn RegisterClipboardFormatW(name: *const u16) -> u32;
  fn GetDoubleClickTime() -> u32;
  fn GetSystemMetrics(index: i32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
  fn GlobalAlloc(
    flags: u32,
    bytes: usize,
  ) -> Handle;
  fn GlobalFree(memory: Handle) -> Handle;
  fn GlobalLock(memory: Handle) -> *mut c_void;
  fn GlobalUnlock(memory: Handle) -> i32;
  fn GlobalSize(memory: Handle) -> usize;
  fn GetUserDefaultUILanguage() -> u16;
  fn GetUserDefaultLocaleName(
    name: *mut u16,
    length: i32,
  ) -> i32;
  fn LCIDToLocaleName(
    locale: u32,
    name: *mut u16,
    length: i32,
    flags: u32,
  ) -> i32;
}

/// The clipboard while it is open. Closing it when dropped means every
/// way out of a function closes it.
///
/// It also holds a lock for the whole process (M26): Windows lets a second
/// thread of the same process use the clipboard another has open, which
/// corrupted the heap when two tests used it at once.
struct Open(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>);

/// Held while this process has the clipboard open.
static OPEN: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl Open {
  /// Opens the clipboard. Another program may have it open for a moment,
  /// so this tries a few times.
  fn new() -> Option<Open> {
    let guard = OPEN
      .lock()
      .unwrap_or_else(std::sync::PoisonError::into_inner);
    for _ in 0..10 {
      // SAFETY: OpenClipboard takes an optional window handle; null means
      // the clipboard is opened for this task. It has no other inputs.
      if unsafe { OpenClipboard(ptr::null_mut()) } != 0 {
        return Some(Open(guard));
      }
      thread::sleep(Duration::from_millis(5));
    }
    None
  }
}

impl Drop for Open {
  fn drop(&mut self) {
    // SAFETY: an `Open` exists only while this thread has the clipboard
    // open, and it is dropped once. The lock is let go after this.
    unsafe {
      CloseClipboard();
    }
  }
}

/// A clipboard format registered by name, such as `HTML Format` (M26).
fn registered(name: &str) -> u32 {
  let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
  // SAFETY: the name is a live string ending in a zero. The call returns
  // the format's number, or 0 when it fails.
  unsafe { RegisterClipboardFormatW(wide.as_ptr()) }
}

/// The bytes of `format` on the clipboard, which must be open.
fn read_format(
  _open: &Open,
  format: u32,
) -> Option<Vec<u8>> {
  // SAFETY: the clipboard is open (`_open`). The handle is owned by the
  // clipboard and stays valid until it is closed; it is only read.
  let memory = unsafe { GetClipboardData(format) };
  if memory.is_null() {
    return None;
  }
  // SAFETY: `memory` is a global memory handle from the clipboard.
  // GlobalSize reads its size, and GlobalLock gives a pointer to that
  // many bytes, valid until GlobalUnlock.
  unsafe {
    let bytes = GlobalSize(memory);
    let data = GlobalLock(memory) as *const u8;
    if data.is_null() {
      return None;
    }
    let out = std::slice::from_raw_parts(data, bytes).to_vec();
    GlobalUnlock(memory);
    Some(out)
  }
}

/// Puts `bytes` on the clipboard, which must be open and emptied, in
/// `format`. True when it worked.
fn write_format(
  _open: &Open,
  format: u32,
  bytes: &[u8],
) -> bool {
  // SAFETY: the clipboard is open (`_open`). The memory is allocated with
  // room for every byte, filled while locked, and unlocked before it is
  // handed over. When SetClipboardData succeeds the system owns the
  // memory; when anything fails it is freed here, once.
  unsafe {
    let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
    if memory.is_null() {
      return false;
    }
    let data = GlobalLock(memory) as *mut u8;
    if data.is_null() {
      GlobalFree(memory);
      return false;
    }
    ptr::copy_nonoverlapping(bytes.as_ptr(), data, bytes.len());
    GlobalUnlock(memory);
    if SetClipboardData(format, memory).is_null() {
      GlobalFree(memory);
      return false;
    }
  }
  true
}

/// Text as `CF_UNICODETEXT`: UTF-16 with Windows' line breaks, ending in
/// a zero.
fn unicode_bytes(text: &str) -> Vec<u8> {
  text
    .replace('\n', "\r\n")
    .encode_utf16()
    .chain([0])
    .flat_map(u16::to_le_bytes)
    .collect()
}

/// Bytes up to the first zero, as UTF-8.
fn until_zero(bytes: &[u8]) -> String {
  let end = bytes
    .iter()
    .position(|&b| b == 0)
    .unwrap_or(bytes.len());
  String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// The system clipboard on Windows: plain text as `CF_UNICODETEXT`, and
/// styled text as `HTML Format` and `Rich Text Format` (M26).
pub struct WindowsClipboard;

impl Clipboard for WindowsClipboard {
  fn text(&self) -> Option<String> {
    let open = Open::new()?;
    let bytes = read_format(&open, CF_UNICODETEXT)?;
    let units: Vec<u16> = bytes
      .as_chunks::<2>()
      .0
      .iter()
      .map(|b| u16::from_le_bytes(*b))
      .collect();
    let end = units
      .iter()
      .position(|&u| u == 0)
      .unwrap_or(units.len());
    Some(String::from_utf16_lossy(&units[..end]))
  }

  fn set_text(
    &self,
    text: &str,
  ) -> Result<(), dovetail_core::ClipboardError> {
    self.set_formats(&[(ClipFormat::Text, text.to_owned())])
  }

  fn format(
    &self,
    format: ClipFormat,
  ) -> Option<String> {
    match format {
      ClipFormat::Text => self.text(),
      ClipFormat::Html => {
        let open = Open::new()?;
        let bytes = read_format(&open, registered("HTML Format"))?;
        crate::cf_html::unwrap(&until_zero(&bytes))
      },
      ClipFormat::Rtf => {
        let open = Open::new()?;
        let bytes = read_format(&open, registered("Rich Text Format"))?;
        Some(until_zero(&bytes))
      },
    }
  }

  fn set_formats(
    &self,
    items: &[(ClipFormat, String)],
  ) -> Result<(), dovetail_core::ClipboardError> {
    let Some(open) = Open::new() else {
      return Err(dovetail_core::ClipboardError::new());
    };
    // SAFETY: the clipboard is open (`open`); emptying it makes this task
    // its owner.
    if unsafe { EmptyClipboard() } == 0 {
      return Err(dovetail_core::ClipboardError::new());
    }
    let mut all = true;
    for (format, text) in items {
      let ok = match format {
        ClipFormat::Text => {
          write_format(&open, CF_UNICODETEXT, &unicode_bytes(text))
        },
        ClipFormat::Html => {
          let mut data = crate::cf_html::wrap(text).into_bytes();
          data.push(0);
          write_format(&open, registered("HTML Format"), &data)
        },
        ClipFormat::Rtf => {
          let mut data = text.clone().into_bytes();
          data.push(0);
          write_format(&open, registered("Rich Text Format"), &data)
        },
      };
      all &= ok;
    }
    if all {
      Ok(())
    } else {
      Err(dovetail_core::ClipboardError::new())
    }
  }
}

/// Opens a web address in the user's browser (M26), with `ShellExecuteW`.
pub fn open_url(url: &str) -> bool {
  let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain([0]).collect() };
  let (verb, target) = (wide("open"), wide(url));
  // SAFETY: the verb and target are live strings ending in zeros; the
  // window, parameters and folder may be null. The call returns a value
  // greater than 32 when it worked.
  let result = unsafe {
    ShellExecuteW(
      ptr::null_mut(),
      verb.as_ptr(),
      target.as_ptr(),
      ptr::null(),
      ptr::null(),
      SW_SHOWNORMAL,
    )
  };
  result as usize > 32
}

/// The language Windows shows its own text in, as a tag such as `ja-JP`.
pub fn language() -> Option<String> {
  // LOCALE_NAME_MAX_LENGTH.
  let mut name = [0u16; 85];
  // SAFETY: GetUserDefaultUILanguage takes nothing. LCIDToLocaleName
  // writes at most `name.len()` units, ending in a zero, and returns how
  // many it wrote (with the zero), or 0 on failure.
  let written = unsafe {
    let id = GetUserDefaultUILanguage();
    LCIDToLocaleName(u32::from(id), name.as_mut_ptr(), name.len() as i32, 0)
  };
  let len = usize::try_from(written).ok()?.checked_sub(1)?;
  Some(String::from_utf16_lossy(name.get(..len)?))
}

/// The locale whose formats the user chose in Windows' region settings,
/// as a tag such as `de-DE` (M22).
pub fn format_language() -> Option<String> {
  // LOCALE_NAME_MAX_LENGTH.
  let mut name = [0u16; 85];
  // SAFETY: GetUserDefaultLocaleName writes at most `name.len()` units,
  // ending in a zero, and returns how many it wrote (with the zero), or 0
  // on failure.
  let written =
    unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
  let len = usize::try_from(written).ok()?.checked_sub(1)?;
  Some(String::from_utf16_lossy(name.get(..len)?))
}

/// `OPENFILENAMEW` from `commdlg.h`.
#[repr(C)]
struct OpenFileName {
  struct_size: u32,
  owner: Handle,
  instance: Handle,
  filter: *const u16,
  custom_filter: *mut u16,
  max_custom_filter: u32,
  filter_index: u32,
  file: *mut u16,
  max_file: u32,
  file_title: *mut u16,
  max_file_title: u32,
  initial_dir: *const u16,
  title: *const u16,
  flags: u32,
  file_offset: u16,
  file_extension: u16,
  default_ext: *const u16,
  cust_data: isize,
  hook: *const c_void,
  template_name: *const u16,
  reserved_ptr: *mut c_void,
  reserved: u32,
  flags_ex: u32,
}

const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
const OFN_HIDEREADONLY: u32 = 0x0000_0004;
const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
const OFN_EXPLORER: u32 = 0x0008_0000;

#[link(name = "comdlg32")]
unsafe extern "system" {
  fn GetOpenFileNameW(dialog: *mut OpenFileName) -> i32;
  fn GetSaveFileNameW(dialog: *mut OpenFileName) -> i32;
}

/// UTF-16 ending in a zero.
fn wide(text: &str) -> Vec<u16> {
  text.encode_utf16().chain([0]).collect()
}

/// The filter list the dialog wants: pairs of a name and patterns, each
/// ending in a zero, and a zero after the last pair.
fn filter_list(filters: &[dovetail_core::FileFilter]) -> Vec<u16> {
  let mut list = Vec::new();
  for f in filters {
    let patterns = if f.extensions.is_empty() {
      "*.*".to_owned()
    } else {
      f.extensions
        .iter()
        .map(|e| format!("*.{e}"))
        .collect::<Vec<_>>()
        .join(";")
    };
    list.extend(wide(&format!("{} ({patterns})", f.name)));
    list.extend(wide(&patterns));
  }
  list.push(0);
  list
}

/// The system's open and save dialogs (M11, D0017), and its dialog for
/// choosing a folder (D0063), owned by the window in front, whose handle
/// `owner` holds.
pub struct WindowsFileDialogs {
  pub owner: std::rc::Rc<std::cell::Cell<isize>>,
}

impl dovetail_core::host::FileDialogs for WindowsFileDialogs {
  fn show(
    &self,
    dialog: dovetail_core::FileDialog,
    done: dovetail_core::Callback<Option<std::path::PathBuf>>,
  ) -> Result<(), dovetail_core::NoDialog> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    if dialog.kind == dovetail_core::FileDialogKind::Folder {
      let chosen = super::windows_folder::choose(&dialog, self.owner.get())?;
      done.call(chosen);
      return Ok(());
    }
    let open = dialog.kind == dovetail_core::FileDialogKind::Open;
    // Long paths fit: 32,767 characters and the zero.
    let mut file = vec![0u16; 32_768];
    if let Some(name) = &dialog.name {
      let name: Vec<u16> = name.encode_utf16().take(file.len() - 1).collect();
      file[..name.len()].copy_from_slice(&name);
    }
    let filter =
      (!dialog.filters.is_empty()).then(|| filter_list(&dialog.filters));
    let title = wide(&dialog.title);
    let folder: Option<Vec<u16>> = dialog
      .folder
      .as_ref()
      .map(|f| f.as_os_str().encode_wide().chain([0]).collect());
    let default_ext = dialog.default_extension().map(wide);
    let mut flags =
      OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_HIDEREADONLY | OFN_PATHMUSTEXIST;
    flags |= if open {
      OFN_FILEMUSTEXIST
    } else {
      OFN_OVERWRITEPROMPT
    };
    let mut info = OpenFileName {
      struct_size: std::mem::size_of::<OpenFileName>() as u32,
      owner: self.owner.get() as Handle,
      instance: ptr::null_mut(),
      filter: filter
        .as_ref()
        .map_or(ptr::null(), |f| f.as_ptr()),
      custom_filter: ptr::null_mut(),
      max_custom_filter: 0,
      filter_index: 1,
      file: file.as_mut_ptr(),
      max_file: file.len() as u32,
      file_title: ptr::null_mut(),
      max_file_title: 0,
      initial_dir: folder
        .as_ref()
        .map_or(ptr::null(), |f| f.as_ptr()),
      title: title.as_ptr(),
      flags,
      file_offset: 0,
      file_extension: 0,
      default_ext: default_ext
        .as_ref()
        .map_or(ptr::null(), |e| e.as_ptr()),
      cust_data: 0,
      hook: ptr::null(),
      template_name: ptr::null(),
      reserved_ptr: ptr::null_mut(),
      reserved: 0,
      flags_ex: 0,
    };
    // SAFETY: `info` is a correctly sized OPENFILENAMEW. Every pointer in
    // it points into a buffer owned by this function (`file`, `filter`,
    // `title`, `folder`, `default_ext`), each ending in the zeros the
    // dialog needs, and all outlive the call. `max_file` is `file`'s
    // length, so the dialog writes inside it. The owner is a window
    // handle, or null; a stale handle only makes the dialog unowned.
    let chosen = unsafe {
      if open {
        GetOpenFileNameW(&mut info)
      } else {
        GetSaveFileNameW(&mut info)
      }
    } != 0;
    let path = chosen.then(|| {
      let end = file
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(file.len());
      std::path::PathBuf::from(std::ffi::OsString::from_wide(&file[..end]))
    });
    done.call(path.filter(|p| !p.as_os_str().is_empty()));
    Ok(())
  }
}

/// `HKEY_CURRENT_USER`.
const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
/// `RRF_RT_REG_DWORD`: only a 32-bit value.
const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
/// `SPI_GETCLIENTAREAANIMATION`.
const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
/// `SM_CXDOUBLECLK` and `SM_CYDOUBLECLK`.
const SM_CXDOUBLECLK: i32 = 36;
const SM_CYDOUBLECLK: i32 = 37;
/// `SPI_GETHIGHCONTRAST`.
const SPI_GETHIGHCONTRAST: u32 = 0x0042;
/// `HCF_HIGHCONTRASTON`.
const HCF_HIGHCONTRASTON: u32 = 0x0000_0001;

/// `HIGHCONTRASTW`.
#[repr(C)]
struct HighContrast {
  size: u32,
  flags: u32,
  scheme: *mut u16,
}

#[link(name = "advapi32")]
unsafe extern "system" {
  fn RegGetValueW(
    key: isize,
    subkey: *const u16,
    value: *const u16,
    flags: u32,
    kind: *mut u32,
    data: *mut c_void,
    size: *mut u32,
  ) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
  fn SystemParametersInfoW(
    action: u32,
    param: u32,
    data: *mut c_void,
    win_ini: u32,
  ) -> i32;
}

/// A 32-bit value under `HKEY_CURRENT_USER`, if it is there.
fn user_dword(
  subkey: &str,
  value: &str,
) -> Option<u32> {
  let subkey = wide(subkey);
  let value = wide(value);
  let mut data: u32 = 0;
  let mut size = std::mem::size_of::<u32>() as u32;
  // SAFETY: both names end in a zero and live through the call; `data`
  // is a u32 and `size` says so, and the flag limits the value to a
  // 32-bit one, so the call writes at most four bytes into it.
  let status = unsafe {
    RegGetValueW(
      HKEY_CURRENT_USER,
      subkey.as_ptr(),
      value.as_ptr(),
      RRF_RT_REG_DWORD,
      ptr::null_mut(),
      (&mut data as *mut u32).cast(),
      &mut size,
    )
  };
  (status == 0).then_some(data)
}

/// Light or dark from the user's app mode, the accent colour from the
/// window manager's setting, and high contrast (M14).
pub fn appearance() -> dovetail_core::SystemAppearance {
  let personalize =
    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
  let dark = user_dword(personalize, "AppsUseLightTheme") == Some(0);
  // 0xAABBGGRR.
  let accent = user_dword(r"Software\Microsoft\Windows\DWM", "AccentColor")
    .map(|abgr| {
      let channel =
        |shift: u32| f32::from(((abgr >> shift) & 0xff) as u8) / 255.0;
      dovetail_core::Color::rgb(channel(0), channel(8), channel(16))
    });
  let mut contrast = HighContrast {
    size: std::mem::size_of::<HighContrast>() as u32,
    flags: 0,
    scheme: ptr::null_mut(),
  };
  // SAFETY: `contrast` is a HIGHCONTRASTW with its size set, as
  // SPI_GETHIGHCONTRAST needs, and lives through the call. The scheme name
  // it points to belongs to the system and is not read.
  let read = unsafe {
    SystemParametersInfoW(
      SPI_GETHIGHCONTRAST,
      contrast.size,
      (&mut contrast as *mut HighContrast).cast(),
      0,
    )
  } != 0;
  dovetail_core::SystemAppearance {
    dark,
    accent,
    high_contrast: read && contrast.flags & HCF_HIGHCONTRASTON != 0,
  }
}

/// Less motion, the text scale, the caret blink, double-clicks and whether
/// scroll bars hide, as set in Windows (M18, D0044).
pub fn settings() -> dovetail_core::SystemSettings {
  let mut animation: i32 = 0;
  // SAFETY: SPI_GETCLIENTAREAANIMATION writes a BOOL (i32) to the
  // pointer it is given, which is `animation`, alive through the call.
  let read = unsafe {
    SystemParametersInfoW(
      SPI_GETCLIENTAREAANIMATION,
      0,
      (&mut animation as *mut i32).cast(),
      0,
    )
  } != 0;
  // SAFETY: these take nothing, or a metric's index, and return a number.
  let (caret_blink_ms, double_click_ms, width, height) = unsafe {
    (
      GetCaretBlinkTime(),
      GetDoubleClickTime(),
      GetSystemMetrics(SM_CXDOUBLECLK),
      GetSystemMetrics(SM_CYDOUBLECLK),
    )
  };
  crate::system_settings::from_windows(&crate::system_settings::WindowsValues {
    animation: read.then_some(animation != 0),
    text_scale_percent: user_dword(
      r"Software\Microsoft\Accessibility",
      "TextScaleFactor",
    ),
    caret_blink_ms,
    double_click_ms,
    double_click_rect: (width, height),
    dynamic_scrollbars: user_dword(
      r"Control Panel\Accessibility",
      "DynamicScrollbars",
    ),
  })
}

/// `SYSTEMTIME`: a date and time, as `GetLocalTime` fills it.
#[repr(C)]
#[derive(Default)]
struct SystemTime {
  year: u16,
  month: u16,
  day_of_week: u16,
  day: u16,
  hour: u16,
  minute: u16,
  second: u16,
  milliseconds: u16,
}

#[link(name = "kernel32")]
unsafe extern "system" {
  fn GetLocalTime(time: *mut SystemTime);
}

/// Today's date in the user's time zone (M25, D0030).
pub fn local_date() -> Option<dovetail_core::Date> {
  let mut time = SystemTime::default();
  // SAFETY: `GetLocalTime` writes one `SYSTEMTIME` to the pointer, which
  // points at a live value of that layout.
  unsafe { GetLocalTime(&mut time) };
  dovetail_core::Date::new(
    i32::from(time.year),
    u32::from(time.month),
    u32::from(time.day),
  )
}

/// `RECT` from `windef.h`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
  left: i32,
  top: i32,
  right: i32,
  bottom: i32,
}

/// `MONITORINFO` from `winuser.h`.
#[repr(C)]
#[derive(Default)]
struct MonitorInfo {
  size: u32,
  monitor: Rect,
  work: Rect,
  flags: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
  fn GetMonitorInfoW(
    monitor: isize,
    info: *mut MonitorInfo,
  ) -> i32;
}

/// The work area of a monitor (M19): the monitor without the taskbar, in
/// physical pixels. `monitor` is its `HMONITOR`.
pub fn work_area(monitor: isize) -> Option<dovetail_core::ScreenRect> {
  let mut info = MonitorInfo {
    size: std::mem::size_of::<MonitorInfo>() as u32,
    ..MonitorInfo::default()
  };
  // SAFETY: `info` is a MONITORINFO with its size set, as the call
  // requires; a handle that is not a monitor makes it return 0.
  let ok = unsafe { GetMonitorInfoW(monitor, &mut info) };
  let w = info.work;
  (ok != 0 && w.right > w.left && w.bottom > w.top).then(|| {
    dovetail_core::ScreenRect::new(
      w.left as f32,
      w.top as f32,
      (w.right - w.left) as f32,
      (w.bottom - w.top) as f32,
    )
  })
}

#[link(name = "user32")]
unsafe extern "system" {
  fn GetWindowLongPtrW(
    window: Handle,
    index: i32,
  ) -> isize;
  fn SetWindowLongPtrW(
    window: Handle,
    index: i32,
    value: isize,
  ) -> isize;
  fn SetLayeredWindowAttributes(
    window: Handle,
    key: u32,
    alpha: u8,
    flags: u32,
  ) -> i32;
}

/// `GWL_EXSTYLE`.
const GWL_EXSTYLE: i32 = -20;
/// `WS_EX_LAYERED`.
const WS_EX_LAYERED: isize = 0x0008_0000;
/// `LWA_ALPHA`.
const LWA_ALPHA: u32 = 0x2;

/// Makes the window `hwnd` see-through, from 0 (not seen) to 1 (solid)
/// (M32), as a layered window. At 1 it is no longer layered.
pub fn set_opacity(
  hwnd: isize,
  opacity: f32,
) {
  let window = hwnd as Handle;
  // SAFETY: `hwnd` is a window winit made and still has open: the caller
  // holds it. Reading and writing its extended style, and its layered
  // attributes, take only the handle and plain numbers.
  unsafe {
    let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
    if opacity >= 1.0 {
      if style & WS_EX_LAYERED != 0 {
        SetWindowLongPtrW(window, GWL_EXSTYLE, style & !WS_EX_LAYERED);
      }
      return;
    }
    if style & WS_EX_LAYERED == 0 {
      SetWindowLongPtrW(window, GWL_EXSTYLE, style | WS_EX_LAYERED);
    }
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    SetLayeredWindowAttributes(window, 0, alpha, LWA_ALPHA);
  }
}

#[cfg(feature = "testing")]
#[link(name = "user32")]
unsafe extern "system" {
  fn SetWindowPos(
    window: Handle,
    after: Handle,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    flags: u32,
  ) -> i32;
  fn GetWindow(
    window: Handle,
    which: u32,
  ) -> Handle;
}

/// Puts a window at the top of the program's others, and the windows it
/// owns with it, without giving it the keyboard. For tests.
#[cfg(feature = "testing")]
pub fn raise(hwnd: isize) {
  /// `HWND_TOP`.
  const TOP: Handle = ptr::null_mut();
  /// `SWP_NOSIZE`, `SWP_NOMOVE` and `SWP_NOACTIVATE`.
  const ORDER_ONLY: u32 = 0x0001 | 0x0002 | 0x0010;
  // SAFETY: `hwnd` is a window winit made and still has open: the caller
  // holds it. The other arguments are plain numbers.
  unsafe {
    SetWindowPos(hwnd as Handle, TOP, 0, 0, 0, 0, ORDER_ONLY);
  }
}

/// Whether window `a` is above window `b` in the system's order of
/// windows. For tests.
#[cfg(feature = "testing")]
pub fn is_in_front_of(
  a: isize,
  b: isize,
) -> bool {
  /// `GW_HWNDNEXT`: the window below.
  const NEXT: u32 = 2;
  let mut at = a as Handle;
  // The order may change while it is read, so this stops in the end.
  for _ in 0..10_000 {
    // SAFETY: GetWindow takes a window's handle, and gives null for one
    // that has closed, or that is the lowest.
    at = unsafe { GetWindow(at, NEXT) };
    if at.is_null() {
      return false;
    }
    if at == b as Handle {
      return true;
    }
  }
  false
}
