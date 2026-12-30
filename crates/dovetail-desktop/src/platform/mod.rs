//! Platform code that winit, wgpu and AccessKit do not provide. The only
//! place in Dovetail where `unsafe` is allowed (D0013): each module below
//! wraps one operating system's interface and offers a safe one.

use std::rc::Rc;

use dovetail_core::host::Clipboard;

mod end;
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) mod linux_fd;
#[cfg(all(unix, not(target_os = "macos")))]
mod linux_print;
#[cfg(unix)]
mod local_time;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) mod macos_files;
#[cfg(target_os = "macos")]
pub(crate) mod macos_print;
#[cfg(target_os = "macos")]
pub(crate) mod macos_printer;
#[cfg(target_os = "macos")]
mod macos_quit;
#[cfg(target_os = "macos")]
mod macos_sheets;
#[cfg(target_os = "macos")]
pub(crate) mod macos_shell;
#[cfg(target_os = "macos")]
mod macos_windows;
#[cfg(feature = "prototypes")]
pub(crate) mod print_items;
mod thread_priority;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) mod windows_files;
#[cfg(windows)]
mod windows_folder;
#[cfg(windows)]
pub(crate) mod windows_install;
#[cfg(all(windows, feature = "prototypes"))]
pub(crate) mod windows_print;
#[cfg(windows)]
pub(crate) mod windows_printer;
#[cfg(windows)]
pub(crate) mod windows_shell;
#[cfg(all(unix, not(target_os = "macos")))]
mod x11;
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) mod x11_windows;

/// The language the user reads the system in, as a tag such as `ja-JP` or
/// `zh_TW.UTF-8`: from Windows or macOS, and elsewhere from `LC_ALL`,
/// `LC_MESSAGES` or `LANG`.
pub(crate) fn language() -> Option<String> {
  #[cfg(windows)]
  {
    windows::language()
  }
  #[cfg(target_os = "macos")]
  {
    macos::language()
  }
  #[cfg(not(any(windows, target_os = "macos")))]
  {
    linux_locale(&["LC_ALL", "LC_MESSAGES", "LANG"])
  }
}

/// The first of the environment variables `names` that names a locale,
/// as Linux sets them. `C` and `POSIX` name none.
#[cfg(not(any(windows, target_os = "macos")))]
fn linux_locale(names: &[&str]) -> Option<String> {
  names
    .iter()
    .filter_map(|name| std::env::var(name).ok())
    .find(|v| !v.is_empty() && v != "C" && v != "POSIX")
}

/// The locale whose formats the user chose for numbers and dates: from
/// Windows' or macOS's region settings, and elsewhere from `LC_ALL`,
/// `LC_TIME`, `LC_NUMERIC` or `LANG` (M22).
pub(crate) fn format_language() -> Option<String> {
  #[cfg(windows)]
  {
    windows::format_language()
  }
  #[cfg(target_os = "macos")]
  {
    macos::format_language()
  }
  #[cfg(not(any(windows, target_os = "macos")))]
  {
    linux_locale(&[
      "LC_ALL",
      "LC_TIME",
      "LC_NUMERIC",
      "LANG",
    ])
  }
}

/// The user's locales, for messages and for formats (M22). A system that
/// names none, or names one that is not a tag, gives English; formats
/// follow the language when the system has none of their own.
///
/// `DOVETAIL_LOCALE`, such as `DOVETAIL_LOCALE=ar-EG`, takes the place of
/// both, so a developer can try an application in another language
/// without changing the system's.
pub(crate) fn locales() -> (dovetail_core::Locale, dovetail_core::Locale) {
  let parse = |tag: Option<String>| {
    tag.and_then(|t| dovetail_core::Locale::parse(&t).ok())
  };
  if let Some(chosen) = parse(std::env::var("DOVETAIL_LOCALE").ok()) {
    return (chosen, chosen);
  }
  let language = parse(language()).unwrap_or_default();
  let formats = parse(format_language()).unwrap_or(language);
  (language, formats)
}

/// Shows a folder in the file manager (M29): Explorer through
/// `ShellExecuteW` on Windows, the Finder through `open` on macOS, and
/// the one `xdg-open` chooses elsewhere.
pub(crate) fn open_folder(folder: &std::path::Path) -> bool {
  #[cfg(windows)]
  {
    // Explorer opens a folder given in place of a web address.
    folder.to_str().is_some_and(windows::open_url)
  }
  #[cfg(not(windows))]
  {
    let program = if cfg!(target_os = "macos") {
      "open"
    } else {
      "xdg-open"
    };
    std::process::Command::new(program)
      .arg(folder)
      .stdin(std::process::Stdio::null())
      .stdout(std::process::Stdio::null())
      .stderr(std::process::Stdio::null())
      .spawn()
      .is_ok()
  }
}

/// Opens a web address in the user's browser (M26, D0031): with
/// `ShellExecuteW` on Windows, `NSWorkspace` on macOS, and `xdg-open`
/// elsewhere.
pub(crate) fn open_url(url: &str) -> bool {
  #[cfg(windows)]
  {
    windows::open_url(url)
  }
  #[cfg(target_os = "macos")]
  {
    macos::open_url(url)
  }
  #[cfg(not(any(windows, target_os = "macos")))]
  {
    std::process::Command::new("xdg-open")
      .arg(url)
      .stdin(std::process::Stdio::null())
      .stdout(std::process::Stdio::null())
      .stderr(std::process::Stdio::null())
      .spawn()
      .is_ok()
  }
}

pub(crate) use end::end_now;
pub(crate) use thread_priority::set_thread_priority;

/// Today's date in the user's time zone (M25, D0030): `GetLocalTime` on
/// Windows, and the C library's `localtime_r` elsewhere.
pub(crate) fn local_date() -> Option<dovetail_core::Date> {
  #[cfg(windows)]
  {
    windows::local_date()
  }
  #[cfg(unix)]
  {
    local_time::local_date()
  }
  #[cfg(not(any(windows, unix)))]
  {
    None
  }
}

/// The system menu bar, where the system has one Dovetail uses: macOS.
/// Elsewhere menus are drawn in the window.
pub(crate) fn native_menus() -> Option<Rc<dyn dovetail_core::host::NativeMenus>>
{
  #[cfg(target_os = "macos")]
  {
    Some(Rc::new(macos::MacMenus))
  }
  #[cfg(not(target_os = "macos"))]
  {
    None
  }
}

/// The system's file dialogs (M11, D0017): its own on Windows and macOS,
/// and `zenity` or `kdialog` elsewhere, when one is installed. `owner`
/// holds the window in front, which owns the dialog on Windows.
pub(crate) fn file_dialogs(
  owner: Rc<std::cell::Cell<isize>>
) -> Option<Rc<dyn dovetail_core::host::FileDialogs>> {
  #[cfg(windows)]
  {
    Some(Rc::new(windows::WindowsFileDialogs { owner }))
  }
  #[cfg(target_os = "macos")]
  {
    let _ = owner;
    Some(Rc::new(macos::MacFileDialogs))
  }
  #[cfg(not(any(windows, target_os = "macos")))]
  {
    let _ = owner;
    crate::dialogs::find_program().map(|p| {
      Rc::new(crate::dialogs::ProgramDialogs(p))
        as Rc<dyn dovetail_core::host::FileDialogs>
    })
  }
}

/// Tells the system the application's identity (M27, D0035): on Windows,
/// its id as the process's application id, which its Start menu shortcut
/// carries, so the taskbar and notifications match it.
pub(crate) fn use_identity(identity: &dovetail_core::Identity) {
  #[cfg(windows)]
  if !identity.id.is_empty() {
    windows_shell::set_app_id(&identity.id);
  }
  #[cfg(not(windows))]
  let _ = identity;
}

/// The system's print dialog and page setup (M24, D0034): GDI on Windows,
/// PDFKit on macOS, and the printing portal elsewhere, owned by the window
/// in front, whose handle `owner` holds on Windows.
pub(crate) fn printer(
  owner: Rc<std::cell::Cell<isize>>
) -> Option<Rc<dyn dovetail_print::Printer>> {
  #[cfg(windows)]
  {
    Some(Rc::new(windows_printer::WindowsPrinter::new(owner)))
  }
  #[cfg(target_os = "macos")]
  {
    let _ = owner;
    Some(Rc::new(macos_printer::MacPrinter))
  }
  #[cfg(not(any(windows, target_os = "macos")))]
  {
    let _ = owner;
    linux_print::printer()
  }
}

/// The system's light or dark mode, accent colour and high contrast (M14):
/// from the registry and `SystemParametersInfo` on Windows, AppKit on
/// macOS, and GNOME's settings through `gsettings` elsewhere.
///
/// `DOVETAIL_APPEARANCE`, set to `light`, `dark` or `high-contrast`, takes
/// the place of the system's light or dark mode and high contrast, so a
/// developer can see an application in each without changing the
/// system's. The accent colour is still the system's.
pub(crate) fn appearance() -> dovetail_core::SystemAppearance {
  let system = system_appearance();
  chosen_appearance(
    std::env::var("DOVETAIL_APPEARANCE")
      .ok()
      .as_deref(),
  )
  .map_or(system, |(dark, high_contrast)| {
    dovetail_core::SystemAppearance { dark, high_contrast, ..system }
  })
}

/// Dark mode and high contrast, as `DOVETAIL_APPEARANCE` chooses them, or
/// `None` when it is not set or not known.
fn chosen_appearance(chosen: Option<&str>) -> Option<(bool, bool)> {
  match chosen?.trim() {
    "light" => Some((false, false)),
    "dark" => Some((true, false)),
    "high-contrast" => Some((false, true)),
    _ => None,
  }
}

fn system_appearance() -> dovetail_core::SystemAppearance {
  #[cfg(windows)]
  {
    windows::appearance()
  }
  #[cfg(target_os = "macos")]
  {
    macos::appearance()
  }
  #[cfg(not(any(windows, target_os = "macos")))]
  {
    crate::appearance::from_gsettings()
  }
}

/// Less motion, the text scale, the caret blink, double-clicks and the
/// scroll bar style (M18, D0028): from `SystemParametersInfo`, the
/// registry and user32 on Windows, AppKit on macOS, and GNOME's settings
/// through `gsettings` elsewhere; and the user's locales (M22).
pub(crate) fn settings() -> dovetail_core::SystemSettings {
  #[cfg(windows)]
  let settings = windows::settings();
  #[cfg(target_os = "macos")]
  let settings = macos::settings();
  #[cfg(not(any(windows, target_os = "macos")))]
  let settings = crate::system_settings::from_gsettings();
  let (locale, format_locale) = locales();
  dovetail_core::SystemSettings { locale, format_locale, ..settings }
}

/// The system clipboard, or `None` when this system has none Dovetail can
/// use. Then the clipboard stays inside the application.
pub(crate) fn clipboard() -> Option<Rc<dyn Clipboard>> {
  #[cfg(windows)]
  {
    Some(Rc::new(windows::WindowsClipboard))
  }
  #[cfg(target_os = "macos")]
  {
    Some(Rc::new(macos::MacClipboard))
  }
  #[cfg(all(unix, not(target_os = "macos")))]
  {
    x11::X11Clipboard::new().map(|c| Rc::new(c) as Rc<dyn Clipboard>)
  }
  #[cfg(not(any(windows, unix)))]
  {
    None
  }
}

/// The work area of a monitor (M19): the monitor without the taskbar, the
/// menu bar or the Dock, in physical pixels, from `GetMonitorInfoW` on
/// Windows, `NSScreen` on macOS and the window manager on X11. `None`
/// where the system does not say, as on Wayland.
pub(crate) fn work_area(
  monitor: &winit::monitor::MonitorHandle
) -> Option<dovetail_core::ScreenRect> {
  #[cfg(windows)]
  {
    use winit::platform::windows::MonitorHandleExtWindows;
    windows::work_area(monitor.hmonitor())
  }
  #[cfg(target_os = "macos")]
  {
    use winit::platform::macos::MonitorHandleExtMacOS;
    let [left, top, right, bottom] =
      macos_windows::work_area_insets(monitor.ns_screen()?)?;
    let scale = monitor.scale_factor();
    let (p, s) = (monitor.position(), monitor.size());
    Some(dovetail_core::ScreenRect::new(
      (f64::from(p.x) + left * scale) as f32,
      (f64::from(p.y) + top * scale) as f32,
      (f64::from(s.width) - (left + right) * scale) as f32,
      (f64::from(s.height) - (top + bottom) * scale) as f32,
    ))
  }
  #[cfg(all(unix, not(target_os = "macos")))]
  {
    let (p, s) = (monitor.position(), monitor.size());
    x11_windows::work_area(dovetail_core::ScreenRect::new(
      p.x as f32,
      p.y as f32,
      s.width as f32,
      s.height as f32,
    ))
  }
  #[cfg(not(any(windows, unix)))]
  {
    let _ = monitor;
    None
  }
}

/// Tells the system that `child` belongs to `owner`, so it stays in front
/// of it (M19): a child window on macOS, `WM_TRANSIENT_FOR` on X11. On
/// Windows the owner is given when the window is made, and on Wayland
/// nothing is done.
pub(crate) fn make_owned(
  child: &winit::window::Window,
  owner: &winit::window::Window,
) {
  use winit::raw_window_handle::HasWindowHandle;
  #[cfg(unix)]
  use winit::raw_window_handle::RawWindowHandle;
  let raw =
    |w: &winit::window::Window| w.window_handle().ok().map(|h| h.as_raw());
  match (raw(child), raw(owner)) {
    #[cfg(target_os = "macos")]
    (Some(RawWindowHandle::AppKit(c)), Some(RawWindowHandle::AppKit(o))) => {
      macos_windows::add_child_window(o.ns_view.as_ptr(), c.ns_view.as_ptr());
    },
    #[cfg(all(unix, not(target_os = "macos")))]
    (Some(RawWindowHandle::Xlib(c)), Some(RawWindowHandle::Xlib(o))) => {
      x11_windows::set_transient_for(c.window, o.window);
    },
    #[cfg(all(unix, not(target_os = "macos")))]
    (Some(RawWindowHandle::Xcb(c)), Some(RawWindowHandle::Xcb(o))) => {
      x11_windows::set_transient_for(
        std::ffi::c_ulong::from(c.window.get()),
        std::ffi::c_ulong::from(o.window.get()),
      );
    },
    _ => {},
  }
}

/// Puts `window` in front of the program's others, without giving it the
/// keyboard. Only Windows does so. For tests.
#[cfg(feature = "testing")]
pub(crate) fn raise(window: &winit::window::Window) {
  #[cfg(windows)]
  {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(RawWindowHandle::Win32(h)) =
      window.window_handle().map(|h| h.as_raw())
    {
      windows::raise(h.hwnd.get());
    }
  }
  #[cfg(not(windows))]
  {
    let _ = window;
  }
}

/// Whether window `a` is in front of window `b`, or `None` where the
/// system is not asked: everywhere but Windows. For tests.
#[cfg(feature = "testing")]
pub(crate) fn is_in_front_of(
  a: &winit::window::Window,
  b: &winit::window::Window,
) -> Option<bool> {
  #[cfg(windows)]
  {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match (
      a.window_handle().ok()?.as_raw(),
      b.window_handle().ok()?.as_raw(),
    ) {
      (RawWindowHandle::Win32(a), RawWindowHandle::Win32(b)) => {
        Some(windows::is_in_front_of(a.hwnd.get(), b.hwnd.get()))
      },
      _ => None,
    }
  }
  #[cfg(not(windows))]
  {
    let _ = (a, b);
    None
  }
}

/// Makes `window` see-through, from 0 (not seen) to 1 (solid), as a
/// window that follows a drag is (M32): a layered window on Windows, the
/// window's alpha on macOS, and `_NET_WM_WINDOW_OPACITY` on X11, which
/// only a compositing window manager shows. Wayland has no way to ask, so
/// nothing is done there.
pub(crate) fn set_opacity(
  window: &winit::window::Window,
  opacity: f32,
) {
  use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
  let Ok(handle) = window.window_handle() else {
    return;
  };
  match handle.as_raw() {
    #[cfg(windows)]
    RawWindowHandle::Win32(h) => windows::set_opacity(h.hwnd.get(), opacity),
    #[cfg(target_os = "macos")]
    RawWindowHandle::AppKit(h) => {
      macos_windows::set_opacity(h.ns_view.as_ptr(), opacity);
    },
    #[cfg(all(unix, not(target_os = "macos")))]
    RawWindowHandle::Xlib(h) => x11_windows::set_opacity(h.window, opacity),
    #[cfg(all(unix, not(target_os = "macos")))]
    RawWindowHandle::Xcb(h) => {
      x11_windows::set_opacity(std::ffi::c_ulong::from(h.window.get()), opacity)
    },
    _ => {
      let _ = opacity;
    },
  }
}

/// Whether the window really is full screen, where winit can be wrong:
/// on macOS it counts a change that AppKit refused as done (M19). `None`
/// where winit is trusted.
pub(crate) fn really_full_screen(
  window: &winit::window::Window
) -> Option<bool> {
  #[cfg(target_os = "macos")]
  {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match window.window_handle().ok()?.as_raw() {
      RawWindowHandle::AppKit(h) => {
        Some(macos_windows::is_full_screen(h.ns_view.as_ptr()))
      },
      _ => None,
    }
  }
  #[cfg(not(target_os = "macos"))]
  {
    let _ = window;
    None
  }
}

/// Takes a window out of full screen behind winit's back, when winit
/// already thinks it is out (M19). Only macOS needs it.
pub(crate) fn leave_full_screen(window: &winit::window::Window) {
  #[cfg(target_os = "macos")]
  {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(handle) = window.window_handle()
      && let RawWindowHandle::AppKit(h) = handle.as_raw()
      && macos_windows::is_full_screen(h.ns_view.as_ptr())
    {
      macos_windows::toggle_full_screen(h.ns_view.as_ptr());
    }
  }
  #[cfg(not(target_os = "macos"))]
  {
    let _ = window;
  }
}

/// Starts noting which windows are changing to or from full screen, for
/// [`changing_full_screen`]. Only macOS needs it.
pub(crate) fn watch_full_screen() {
  #[cfg(target_os = "macos")]
  macos_windows::watch_full_screen();
}

/// Whether the window is part-way through changing to or from full screen,
/// where closing it then goes wrong (M19). Always false but on macOS.
pub(crate) fn changing_full_screen(window: &winit::window::Window) -> bool {
  #[cfg(target_os = "macos")]
  {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    window
      .window_handle()
      .is_ok_and(|h| match h.as_raw() {
        RawWindowHandle::AppKit(h) => macos_windows::changing_full_screen(
          h.ns_view.as_ptr(),
          window.fullscreen().is_some(),
        ),
        _ => false,
      })
  }
  #[cfg(not(target_os = "macos"))]
  {
    let _ = window;
    false
  }
}

/// Gives a shortcut of the system menu bar to `hook` before its command
/// runs, with the command's id; [`choose_menu_item`] runs it. Only macOS
/// has a menu bar whose shortcuts come before the window's keys.
pub(crate) fn on_menu_shortcut(
  hook: Option<Box<dyn Fn(String, dovetail_core::MenuKey)>>
) {
  #[cfg(target_os = "macos")]
  {
    macos::on_menu_shortcut(hook);
  }
  #[cfg(not(target_os = "macos"))]
  {
    let _ = hook;
  }
}

/// Runs the command of the system menu bar's item with this id.
pub(crate) fn choose_menu_item(id: &str) {
  #[cfg(target_os = "macos")]
  {
    macos::choose(id);
  }
  #[cfg(not(target_os = "macos"))]
  {
    let _ = id;
  }
}

/// Calls `reopen` when the user clicks the application's Dock icon while
/// no window is open (M19). Only macOS has one.
pub(crate) fn on_reopen(reopen: Box<dyn Fn()>) {
  #[cfg(target_os = "macos")]
  {
    macos_windows::on_reopen(reopen);
  }
  #[cfg(not(target_os = "macos"))]
  {
    let _ = reopen;
  }
}

/// What the system is told when it asks the application to quit (D0055).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) enum QuitAnswer {
  /// Quit at once.
  Now,
  /// Do not quit: the application does it itself.
  Cancel,
  /// Wait for [`answer_quit`].
  Wait,
}

/// Decides how a request to quit is answered. It is given true when the
/// user is logging out, restarting or shutting down.
pub(crate) type OnQuit = Box<dyn Fn(bool) -> QuitAnswer>;

/// Calls `quit` when the system asks the application to quit, and `None`
/// stops that (D0055). Only macOS asks: Quit in the application's menu or
/// its Dock menu, and logging out. Call it after the event loop is made.
pub(crate) fn on_quit(quit: Option<OnQuit>) {
  #[cfg(target_os = "macos")]
  {
    macos_quit::on_quit(quit);
  }
  #[cfg(not(target_os = "macos"))]
  {
    let _ = quit;
  }
}

/// Answers a request to quit that was told to wait. With `true` the system
/// ends the process soon after, and the event loop does not return.
pub(crate) fn answer_quit(quit: bool) {
  #[cfg(target_os = "macos")]
  {
    macos_quit::answer_quit(quit);
  }
  #[cfg(not(target_os = "macos"))]
  {
    let _ = quit;
  }
}

/// Asks this program to quit as the system does: as the Dock's Quit, or as
/// logging out. For tests.
#[cfg(all(feature = "testing", target_os = "macos"))]
pub(crate) fn quit_from_system(logging_out: bool) {
  macos_quit::quit_from_system(logging_out);
}

/// Adds `path` to the system's list of recent files (M21): the jump list
/// on Windows, the recent documents on macOS, and the freedesktop list on
/// Linux.
pub(crate) fn add_to_recent(path: &std::path::Path) {
  #[cfg(windows)]
  {
    windows_files::add_to_recent(path);
  }
  #[cfg(target_os = "macos")]
  {
    macos::add_to_recent(path);
  }
  #[cfg(all(unix, not(target_os = "macos")))]
  {
    if let Err(e) = crate::xbel::add(path) {
      dovetail_core::warning!(
        "files",
        "the file could not be added to recent files: {e}"
      );
    }
  }
}

/// Listens for files the system asks the application to open, and hands
/// them in (M21, D0032). Only macOS sends them as events, starting with
/// the files the application was opened with, before the loop's first
/// events: call it after the event loop is made and before it runs.
/// Elsewhere files come on the command line.
pub(crate) fn listen_for_open_files() {
  #[cfg(target_os = "macos")]
  {
    if macos_files::listen_for_open_files() {
      macos_files::on_open_files(Box::new(|files| {
        crate::files::hand_in(files, false);
      }));
    }
  }
}

#[cfg(test)]
mod tests {
  #[test]
  fn dovetail_appearance_chooses_light_dark_or_high_contrast() {
    use super::chosen_appearance;
    assert_eq!(chosen_appearance(Some("light")), Some((false, false)));
    assert_eq!(chosen_appearance(Some("dark")), Some((true, false)));
    assert_eq!(
      chosen_appearance(Some("high-contrast")),
      Some((false, true))
    );
    assert_eq!(chosen_appearance(Some("purple")), None);
    assert_eq!(chosen_appearance(None), None);
  }

  /// Reading the system's language and settings changes nothing, so it
  /// runs every time.
  #[test]
  fn the_system_language_and_settings_read() {
    let tag = super::language();
    println!("language: {tag:?}");
    println!("settings: {:?}", super::settings());
    println!("locales: {:?}", super::locales());
    #[cfg(windows)]
    {
      let tag = tag.expect("Windows has a display language");
      assert!(tag.len() >= 2 && tag.is_ascii(), "{tag}");
      let formats = super::format_language().expect("Windows has formats");
      dovetail_core::Locale::parse(&formats).expect("a locale's tag");
    }
  }

  /// The tests that use the real clipboard take turns.
  static CLIPBOARD_TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

  /// Puts text on the real system clipboard and reads it back, then puts
  /// back what was there. Ignored by default, because it changes the
  /// clipboard of the person running the tests:
  /// `cargo test -p dovetail-desktop -- --ignored clipboard`.
  #[test]
  #[ignore = "changes the system clipboard"]
  fn the_system_clipboard_round_trips_text() {
    let _turn = CLIPBOARD_TURN
      .lock()
      .unwrap_or_else(std::sync::PoisonError::into_inner);
    let clipboard = super::clipboard().expect("a system clipboard");
    let before = clipboard.text();
    let text = "Dovetail \u{2713} 中文\nsecond line";
    clipboard.set_text(text).expect("written");
    let back = clipboard.text().map(|t| t.replace("\r\n", "\n"));
    if let Some(before) = before {
      let _ = clipboard.set_text(&before);
    }
    assert_eq!(back.as_deref(), Some(text));
  }

  /// Puts plain text, HTML and RTF on the real system clipboard together
  /// and reads each back (M26). Ignored by default, as above. X11 offers
  /// no RTF.
  #[test]
  #[ignore = "changes the system clipboard"]
  fn the_system_clipboard_round_trips_styled_text() {
    use dovetail_core::ClipFormat;
    let _turn = CLIPBOARD_TURN
      .lock()
      .unwrap_or_else(std::sync::PoisonError::into_inner);
    let clipboard = super::clipboard().expect("a system clipboard");
    let before = clipboard.text();
    let html = "<p>caf\u{e9} <b>bold</b></p>";
    let rtf = r"{\rtf1\ansi {\b bold}\par}";
    clipboard
      .set_formats(&[
        (ClipFormat::Text, "café bold".into()),
        (ClipFormat::Html, html.into()),
        (ClipFormat::Rtf, rtf.into()),
      ])
      .expect("written");
    let text = clipboard.text();
    let back_html = clipboard.format(ClipFormat::Html);
    let back_rtf = clipboard.format(ClipFormat::Rtf);
    if let Some(before) = before {
      let _ = clipboard.set_text(&before);
    }
    assert_eq!(text.as_deref(), Some("café bold"));
    assert_eq!(back_html.as_deref(), Some(html));
    if cfg!(any(windows, target_os = "macos")) {
      assert_eq!(back_rtf.as_deref(), Some(rtf));
    }
  }
}
