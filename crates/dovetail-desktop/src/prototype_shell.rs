//! Platform pieces for `prototypes/notify-tray` (M23), whose report
//! answers the open questions in the M23 plan: a tray icon with a menu,
//! notifications, and the taskbar or dock icon. The `unsafe` code they
//! need lives in `platform/` (D0013); this is its safe face. Linux's
//! parts go through D-Bus, which the prototype does itself.
//!
//! Not a lasting interface: M23's real one replaces it once D0033 is
//! decided.

use std::rc::Rc;
use std::sync::Arc;

use winit::window::Window;

#[cfg(target_os = "macos")]
use crate::platform::macos_shell as system;
#[cfg(windows)]
use crate::platform::windows_shell as system;

/// What happened to the tray icon or a notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellEvent {
  /// The tray icon was clicked, or chosen with the keyboard.
  TrayClicked,
  /// The tray icon's menu opened.
  MenuOpened,
  /// An item of the tray icon's menu was chosen, by its id.
  MenuChosen(u32),
  /// A balloon notification was clicked (Windows).
  BalloonClicked,
  /// The taskbar was made again, as when Explorer restarts (Windows): the
  /// tray icon must be added again.
  TaskbarRestarted,
}

/// One line of the tray icon's menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuEntry {
  /// An item with an id, its text, and whether it can be chosen.
  Item {
    /// Given back when it is chosen. Not 0.
    id: u32,
    /// What it says.
    text: String,
    /// Whether it can be chosen.
    enabled: bool,
  },
  /// A line between items.
  Separator,
}

/// Progress on the taskbar button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TaskbarProgress {
  /// None shown.
  None,
  /// Going on, but how far is not known.
  Unknown,
  /// This far, from 0 to 1.
  Normal(f32),
  /// Paused this far.
  Paused(f32),
  /// Failed this far.
  Failed(f32),
}

/// A picture: its width and height in pixels, and straight RGBA.
#[derive(Clone, Copy, Debug)]
pub struct Picture<'a> {
  /// Pixels across.
  pub width: u32,
  /// Pixels down.
  pub height: u32,
  /// Four bytes a pixel, red first, not premultiplied.
  pub rgba: &'a [u8],
}

/// Starts the tray icon's machinery: a hidden window on Windows, and a
/// menu target on macOS. Call it on the UI thread once the event loop
/// runs. `on_event` is called on this thread.
///
/// # Errors
///
/// When the system refuses, and on other systems.
pub fn start(on_event: impl Fn(ShellEvent) + 'static) -> Result<(), String> {
  let on_event: Rc<dyn Fn(ShellEvent)> = Rc::new(on_event);
  #[cfg(any(windows, target_os = "macos"))]
  {
    system::start(on_event)
  }
  #[cfg(not(any(windows, target_os = "macos")))]
  {
    let _ = on_event;
    Err("through D-Bus on this system".into())
  }
}

/// Takes the tray icon away and stops.
pub fn stop() {
  #[cfg(any(windows, target_os = "macos"))]
  system::stop();
}

/// A tray icon's picture, kept while it shows.
pub struct TrayIcon {
  #[cfg(windows)]
  _icon: system::Icon,
}

/// Shows the tray icon, or changes it. `adding` is true the first time.
///
/// # Errors
///
/// When the system refuses, and on other systems.
pub fn set_tray(
  picture: Picture<'_>,
  tooltip: &str,
  adding: bool,
) -> Result<TrayIcon, String> {
  #[cfg(windows)]
  {
    let icon = system::Icon::new(picture.width, picture.height, picture.rgba)
      .ok_or("could not make the icon")?;
    if system::set_tray(&icon, tooltip, adding) {
      Ok(TrayIcon { _icon: icon })
    } else {
      Err("Shell_NotifyIconW refused".into())
    }
  }
  #[cfg(target_os = "macos")]
  {
    let _ = adding;
    if system::set_tray(picture.width, picture.height, picture.rgba, tooltip) {
      Ok(TrayIcon {})
    } else {
      Err("no status item".into())
    }
  }
  #[cfg(not(any(windows, target_os = "macos")))]
  {
    let _ = (picture, tooltip, adding);
    Err("through D-Bus on this system".into())
  }
}

/// Sets the tray icon's menu.
pub fn set_menu(entries: Vec<MenuEntry>) {
  #[cfg(any(windows, target_os = "macos"))]
  system::set_menu(entries);
  #[cfg(not(any(windows, target_os = "macos")))]
  let _ = entries;
}

/// Where the tray icon is on the screen, in pixels: left, top, right and
/// bottom. Windows only.
pub fn tray_rect() -> Option<[i32; 4]> {
  #[cfg(windows)]
  {
    system::tray_rect()
  }
  #[cfg(not(windows))]
  {
    None
  }
}

/// Whether the user can be shown notifications now, as Windows says: 5
/// when they can, and otherwise a reason (see
/// `SHQueryUserNotificationState`). Windows only.
pub fn notification_state() -> Option<i32> {
  #[cfg(windows)]
  {
    system::notification_state()
  }
  #[cfg(not(windows))]
  {
    None
  }
}

/// Shows a balloon notification from the tray icon. Windows only.
pub fn balloon(
  title: &str,
  text: &str,
) -> bool {
  #[cfg(windows)]
  {
    system::balloon(title, text)
  }
  #[cfg(not(windows))]
  {
    let _ = (title, text);
    false
  }
}

/// How Windows is told where to send a clicked toast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
  /// Not at all: only the toast's `Activated` event.
  None,
  /// A class of our own, named as the application id's `CustomActivator`
  /// in the registry.
  Registry,
  /// The same class, named on a Start menu shortcut with the application
  /// id (`ToastActivatorCLSID`).
  Shortcut,
}

/// Shows the system's notifications: toasts on Windows, and the
/// notification centre on macOS.
pub struct Notifier {
  #[cfg(windows)]
  toaster: system::Toaster,
  #[cfg(target_os = "macos")]
  notifier: system::Notifier,
}

impl Notifier {
  /// Sets up notifications for the application `app_id`, named `name`.
  /// On Windows, `activation` says how a clicked toast reaches the
  /// application; registrations it does not ask for are taken away.
  ///
  /// # Errors
  ///
  /// When the system refuses: on macOS when the application does not run
  /// from a bundle. On Linux, notifications go through D-Bus.
  pub fn new(
    app_id: &str,
    name: &str,
    activation: Activation,
  ) -> Result<Notifier, String> {
    #[cfg(windows)]
    {
      Ok(Notifier {
        toaster: system::Toaster::new(app_id, name, activation)?,
      })
    }
    #[cfg(target_os = "macos")]
    {
      let _ = (app_id, name, activation);
      Ok(Notifier { notifier: system::Notifier::new()? })
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
      let _ = (app_id, name, activation);
      Err("through D-Bus on this system".into())
    }
  }

  /// Whether a class Windows calls for clicked toasts is registered.
  /// Windows only.
  pub fn has_activator(&self) -> Option<bool> {
    #[cfg(windows)]
    {
      Some(self.toaster.has_activator())
    }
    #[cfg(not(windows))]
    {
      None
    }
  }

  /// Whether the system shows the application's notifications, when it
  /// says.
  pub fn allowed(&self) -> Option<bool> {
    #[cfg(windows)]
    {
      self.toaster.setting().ok().map(|s| s == 0)
    }
    #[cfg(target_os = "macos")]
    {
      self.notifier.allowed()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
      None
    }
  }

  /// Shows a notification with up to two buttons, each an id and a label.
  /// `on_click` is called with the id of what was clicked: a button's,
  /// or `click` for the notification itself. On Windows it is called on a
  /// thread of the system's.
  ///
  /// # Errors
  ///
  /// When the system refuses.
  pub fn show(
    &mut self,
    title: &str,
    body: &str,
    buttons: &[(&str, &str)],
    on_click: Arc<dyn Fn(String) + Send + Sync>,
  ) -> Result<(), String> {
    #[cfg(windows)]
    {
      self
        .toaster
        .show(&toast_xml(title, body, buttons), on_click)
    }
    #[cfg(target_os = "macos")]
    {
      let on_click: Arc<dyn Fn(String) + Send + Sync> =
        Arc::new(move |action: String| {
          on_click(
            if action == "com.apple.UNNotificationDefaultActionIdentifier" {
              "click".into()
            } else {
              action
            },
          );
        });
      self.notifier.show(title, body, buttons, on_click)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
      let _ = (title, body, buttons, on_click);
      Err("through D-Bus on this system".into())
    }
  }
}

/// Escapes text for XML.
#[cfg(any(windows, test))]
fn escape(text: &str) -> String {
  text
    .replace('&', "&amp;")
    .replace('<', "&lt;")
    .replace('>', "&gt;")
    .replace('"', "&quot;")
}

/// A toast's XML: its title, text and buttons, with `click` as what a
/// click on the toast itself gives.
#[cfg(any(windows, test))]
fn toast_xml(
  title: &str,
  body: &str,
  buttons: &[(&str, &str)],
) -> String {
  let mut xml = format!(
    "<toast launch=\"click\"><visual><binding template=\"ToastGeneric\">\
     <text>{}</text><text>{}</text></binding></visual>",
    escape(title),
    escape(body)
  );
  if !buttons.is_empty() {
    xml.push_str("<actions>");
    for (id, label) in buttons.iter().take(2) {
      xml.push_str(&format!(
        "<action content=\"{}\" arguments=\"{}\"/>",
        escape(label),
        escape(id)
      ));
    }
    xml.push_str("</actions>");
  }
  xml.push_str("</toast>");
  xml
}

/// The taskbar button (Windows) or dock tile (macOS).
pub struct Taskbar {
  #[cfg(windows)]
  list: system::Taskbar,
}

impl Taskbar {
  /// Gets the taskbar.
  ///
  /// # Errors
  ///
  /// When the system refuses.
  pub fn new() -> Result<Taskbar, String> {
    #[cfg(windows)]
    {
      Ok(Taskbar {
        list: system::Taskbar::new()
          .map_err(|e| format!("ITaskbarList3: {e:#x}"))?,
      })
    }
    #[cfg(not(windows))]
    {
      Ok(Taskbar {})
    }
  }

  /// Shows `progress` on `window`'s taskbar button. Windows only for now.
  ///
  /// # Errors
  ///
  /// When the system refuses, and on other systems.
  pub fn progress(
    &self,
    window: &Window,
    progress: TaskbarProgress,
  ) -> Result<(), String> {
    #[cfg(windows)]
    {
      let hwnd = hwnd(window).ok_or("no Win32 window")?;
      self
        .list
        .progress(hwnd, progress)
        .map_err(|e| format!("{e:#x}"))
    }
    #[cfg(not(windows))]
    {
      let _ = (window, progress);
      Err("not on this system yet".into())
    }
  }

  /// Shows a count on the taskbar button or dock tile, or takes it away.
  /// On Windows the count is shown as `picture` over the button, and
  /// described for assistive tools.
  ///
  /// # Errors
  ///
  /// When the system refuses, and on other systems.
  pub fn badge(
    &self,
    window: &Window,
    count: Option<u32>,
    picture: Picture<'_>,
  ) -> Result<(), String> {
    #[cfg(windows)]
    {
      let hwnd = hwnd(window).ok_or("no Win32 window")?;
      let icon = match count {
        Some(_) => Some(
          system::Icon::new(picture.width, picture.height, picture.rgba)
            .ok_or("could not make the icon")?,
        ),
        None => None,
      };
      let text = count.map_or(String::new(), |n| format!("{n} new"));
      self
        .list
        .overlay(hwnd, icon.as_ref(), &text)
        .map_err(|e| format!("{e:#x}"))
    }
    #[cfg(target_os = "macos")]
    {
      let _ = (window, picture);
      if system::badge(count) {
        Ok(())
      } else {
        Err("no dock tile".into())
      }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
      let _ = (window, count, picture);
      Err("through D-Bus on this system".into())
    }
  }
}

#[cfg(windows)]
fn hwnd(window: &Window) -> Option<isize> {
  use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
  match window.window_handle().ok()?.as_raw() {
    RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
    _ => None,
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_toast_is_escaped_and_has_its_buttons() {
    let xml = toast_xml(
      "Done & dusted",
      "<3",
      &[("snooze", "Snooze"), ("open", "Open")],
    );
    assert!(xml.contains("<text>Done &amp; dusted</text><text>&lt;3</text>"));
    assert!(xml.contains("<action content=\"Snooze\" arguments=\"snooze\"/>"));
    assert!(xml.ends_with("</actions></toast>"));
  }
}
