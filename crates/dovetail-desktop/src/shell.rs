//! The system's notifications, tray icon and taskbar (M23, D0033), as
//! `dovetail_core::host::SystemShell`:
//!
//! - Windows: toasts through WinRT, with clicks through the toast
//!   activator only, and balloons from the tray icon when toasts cannot
//!   be shown; the tray icon with `Shell_NotifyIconW` and the system's
//!   menu; progress and an overlay icon with `ITaskbarList3`;
//! - macOS: `UNUserNotificationCenter`, from a bundle only; an
//!   `NSStatusItem` with an `NSMenu`; the dock tile's badge and a progress
//!   bar drawn in it;
//! - Linux and other Unix systems: D-Bus, in `linux_shell`.
//!
//! The machinery starts the first time it is needed, once the event loop
//! runs. What the user does comes back through
//! `dovetail_core::host::queue_shell_event`.

use std::cell::RefCell;
use std::rc::Rc;

use dovetail_core::host::{NotificationSpec, SystemShell};
use dovetail_core::{IconPixels, NotificationHandle, TaskbarState, TraySpec};
use winit::window::Window;

#[cfg(any(windows, target_os = "macos", feature = "prototypes"))]
/// What the tray machinery reports, on the UI thread.
#[derive(Clone, Debug, PartialEq, Eq)]
// Some events come only from Windows' tray.
#[cfg_attr(not(any(windows, feature = "prototypes")), allow(dead_code))]
pub enum PlatformEvent {
  /// The tray icon was clicked, or chosen with the keyboard.
  TrayClicked,
  /// The tray icon's menu opened.
  MenuOpened,
  /// An item of the tray icon's menu was chosen, by its number.
  MenuChosen(u32),
  /// A balloon notification was clicked (Windows).
  BalloonClicked,
  /// The taskbar was made again, as when Explorer restarts (Windows): the
  /// tray icon must be added again.
  TaskbarRestarted,
}

#[cfg(any(windows, target_os = "macos", test, feature = "prototypes"))]
/// One line of the tray icon's menu, as the system's menus take it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuEntry {
  /// An item with a number, its text, and whether it can be chosen.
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
  /// A menu inside this one (D0061).
  Submenu {
    /// What the item that opens it says.
    text: String,
    /// Its lines. It cannot be opened when there are none.
    entries: Vec<MenuEntry>,
  },
}

#[cfg(feature = "prototypes")]
/// How Windows is told where to send a clicked toast (the M23
/// prototype's choices).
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

/// The toast activator's COM class for the application id `id` on
/// Windows, such as `{6D1A1F0B-5C2E-5E8B-9F3A-2B7C1D0E4A51}`: a GUID made
/// from the id, so every version of the application keeps it (M27, M23).
/// Packaging names it on the Start menu shortcut, and the application
/// registers it while it runs.
pub fn toast_activator(id: &str) -> String {
  let hash = |seed: u64| {
    id.bytes().fold(seed, |h, b| {
      (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3)
    })
  };
  let (a, b) = (hash(0xCBF2_9CE4_8422_2325), hash(0x6C62_272E_07BB_0142));
  // A version 5 (named) GUID's variant and version bits.
  let b = (b & !0xC000_0000_0000_0000) | 0x8000_0000_0000_0000;
  let a = (a & !0xF000) | 0x5000;
  format!(
    "{{{:08X}-{:04X}-{:04X}-{:04X}-{:012X}}}",
    a >> 32,
    (a >> 16) & 0xFFFF,
    a & 0xFFFF,
    b >> 48,
    b & 0xFFFF_FFFF_FFFF
  )
}

/// The tray menu as the system's menus take it, numbered from 1, and the
/// ids its numbers stand for.
#[cfg(any(windows, target_os = "macos", test))]
pub(crate) fn menu_entries(
  menu: &[dovetail_core::MenuItemSpec]
) -> (Vec<MenuEntry>, Vec<String>) {
  let mut ids = Vec::new();
  let entries = entries_of(menu, &mut ids);
  (entries, ids)
}

/// One menu's lines, and those of the menus inside it. Each item adds its
/// id to `ids`, and has its place there as its number.
#[cfg(any(windows, target_os = "macos", test))]
fn entries_of(
  menu: &[dovetail_core::MenuItemSpec],
  ids: &mut Vec<String>,
) -> Vec<MenuEntry> {
  menu
    .iter()
    .map(|item| match item {
      dovetail_core::MenuItemSpec::Separator => MenuEntry::Separator,
      dovetail_core::MenuItemSpec::Submenu(menu) => MenuEntry::Submenu {
        text: menu.title.clone(),
        entries: entries_of(&menu.items, ids),
      },
      dovetail_core::MenuItemSpec::Command {
        id,
        label,
        enabled,
        checked,
        ..
      } => {
        ids.push(id.clone());
        let text = match checked {
          Some(true) => format!("✓ {label}"),
          _ => label.clone(),
        };
        MenuEntry::Item {
          id: ids.len() as u32,
          text,
          enabled: *enabled,
        }
      },
    })
    .collect()
}

/// The id a menu number stands for.
#[cfg(any(windows, target_os = "macos"))]
fn chosen(
  ids: &[String],
  number: u32,
) -> Option<String> {
  ids
    .get((number as usize).checked_sub(1)?)
    .cloned()
}

/// An icon's pixels for a system that does not colour template icons
/// itself: white on a dark taskbar or panel, black on a light one.
#[cfg(not(target_os = "macos"))]
fn inked(
  pixels: &IconPixels,
  template: bool,
) -> Vec<u8> {
  if !template {
    return pixels.rgba.to_vec();
  }
  let ink = if dovetail_core::system_appearance().dark {
    255
  } else {
    0
  };
  pixels
    .rgba
    .as_chunks::<4>()
    .0
    .iter()
    .flat_map(|p| [ink, ink, ink, p[3]])
    .collect()
}

/// Straight RGBA, premultiplied, as AppKit's images take it.
#[cfg(target_os = "macos")]
fn premultiplied(pixels: &IconPixels) -> Vec<u8> {
  pixels
    .rgba
    .as_chunks::<4>()
    .0
    .iter()
    .flat_map(|p| {
      let a = u16::from(p[3]);
      let pre = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
      [pre(p[0]), pre(p[1]), pre(p[2]), p[3]]
    })
    .collect()
}

/// A dot for a badge, `side` pixels across, in the system's accent colour
/// or a red where it has none: what Windows shows over the taskbar button,
/// whose description gives the count.
#[cfg(any(windows, test))]
fn badge_dot(side: u32) -> Vec<u8> {
  let accent = dovetail_core::system_appearance().accent;
  let [r, g, b] = accent.map_or([0xC4, 0x2B, 0x1C], |c| {
    [c.r, c.g, c.b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
  });
  let centre = side as f32 / 2.0;
  let mut out = Vec::with_capacity((side * side * 4) as usize);
  for y in 0..side {
    for x in 0..side {
      let (dx, dy) = (x as f32 + 0.5 - centre, y as f32 + 0.5 - centre);
      let edge = centre - (dx * dx + dy * dy).sqrt();
      let a = (edge + 0.5).clamp(0.0, 1.0);
      out.extend([r, g, b, (a * 255.0).round() as u8]);
    }
  }
  out
}

/// True when the program runs under `dovetail dev`, which sets these.
#[cfg(windows)]
fn under_dev() -> bool {
  [
    "DOVETAIL_DEV_STATE",
    "DOVETAIL_DEV_READY",
  ]
  .iter()
  .any(|v| std::env::var_os(v).is_some_and(|v| !v.is_empty()))
}

/// The application's name and id: its identity's, or the program's file
/// name.
#[cfg(any(windows, all(unix, not(target_os = "macos"))))]
fn names() -> (String, String) {
  let program = std::env::current_exe()
    .ok()
    .and_then(|p| {
      p.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
    })
    .unwrap_or_else(|| "dovetail".into());
  match dovetail_core::identity() {
    Some(i) if !i.id.is_empty() => (i.name, i.id),
    Some(i) => (i.name, program),
    None => (program.clone(), program),
  }
}

/// Says once why something could not be shown.
fn tell_once(
  told: &mut bool,
  what: &str,
  why: &str,
) {
  if !*told {
    *told = true;
    dovetail_core::warning!("shell", "{what}: {why}");
  }
}

/// The system's notifications, tray icon and taskbar.
pub(crate) struct DesktopShell {
  inner: Rc<RefCell<system::Inner>>,
}

impl DesktopShell {
  pub(crate) fn new() -> DesktopShell {
    DesktopShell { inner: Rc::default() }
  }

  /// Shows `state` on the taskbar buttons of `windows`, or the dock icon.
  pub(crate) fn show_taskbar(
    &self,
    windows: &[&Window],
    state: &TaskbarState,
  ) {
    system::show_taskbar(&self.inner, windows, state);
  }
}

impl SystemShell for DesktopShell {
  fn notify(
    &self,
    id: NotificationHandle,
    notification: &NotificationSpec,
  ) -> Result<(), dovetail_core::NotifyError> {
    if system::notify(&self.inner, id.number(), notification) {
      Ok(())
    } else {
      Err(dovetail_core::NotifyError::new())
    }
  }

  fn withdraw(
    &self,
    id: NotificationHandle,
  ) {
    system::withdraw(&self.inner, id.number());
  }

  fn set_tray(
    &self,
    tray: Option<&TraySpec>,
  ) -> bool {
    system::set_tray(&self.inner, tray)
  }
}

impl Drop for DesktopShell {
  fn drop(&mut self) {
    system::stop(&self.inner);
  }
}

/// A notification icon drawn for a file, as Windows' toasts take it.
#[cfg(windows)]
fn icon_file(
  id: u64,
  icon: &dovetail_core::SystemIcon,
) -> Option<std::path::PathBuf> {
  let pixels = icon.draw(96);
  let rgba = dovetail_image::Rgba::new(
    pixels.width,
    pixels.height,
    inked(&pixels, icon.is_template()),
  )
  .expect("four bytes for each pixel");
  let path = std::env::temp_dir().join(format!(
    "dovetail-notification-{}-{id}.png",
    std::process::id()
  ));
  std::fs::write(&path, dovetail_image::encode_png(&rgba)).ok()?;
  Some(path)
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

/// A toast's XML: its title, text, picture and buttons. A click on the
/// toast gives `n<id>`, and on a button `n<id>b<place>`.
#[cfg(any(windows, test))]
fn toast_xml(
  id: u64,
  n: &NotificationSpec,
  picture: Option<&std::path::Path>,
) -> String {
  let mut xml = format!(
    "<toast launch=\"n{id}\"><visual><binding template=\"ToastGeneric\">\
     <text>{}</text><text>{}</text>",
    escape(&n.title),
    escape(&n.text)
  );
  if let Some(path) = picture {
    xml.push_str(&format!(
      "<image placement=\"appLogoOverride\" src=\"{}\"/>",
      escape(&path.display().to_string())
    ));
  }
  xml.push_str("</binding></visual>");
  if !n.buttons.is_empty() {
    xml.push_str("<actions>");
    for (i, label) in n.buttons.iter().take(2).enumerate() {
      xml.push_str(&format!(
        "<action content=\"{}\" arguments=\"n{id}b{i}\"/>",
        escape(label)
      ));
    }
    xml.push_str("</actions>");
  }
  xml.push_str("</toast>");
  xml
}

/// What a clicked toast's arguments say: the notification, and the button
/// if one was clicked. A balloon's click comes with none.
#[cfg(any(windows, test))]
fn toast_clicked(arguments: &str) -> Option<(u64, Option<usize>)> {
  let rest = arguments.trim().strip_prefix('n')?;
  match rest.split_once('b') {
    Some((id, button)) => Some((id.parse().ok()?, Some(button.parse().ok()?))),
    None => Some((rest.parse().ok()?, None)),
  }
}

#[cfg(windows)]
mod system {
  use std::cell::RefCell;
  use std::rc::{Rc, Weak};
  use std::sync::Arc;

  use dovetail_core::host::{NotificationSpec, queue_shell_event};
  use dovetail_core::{ShellEvent, TaskbarState, TraySpec};
  use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
  use winit::window::Window;

  use super::{
    PlatformEvent, badge_dot, chosen, icon_file, inked, menu_entries, names,
    tell_once, toast_activator, toast_clicked, toast_xml, under_dev,
  };
  use crate::platform::windows_shell as win;

  #[derive(Default)]
  pub(super) struct Inner {
    started: bool,
    /// The tray icon's picture, kept while it shows, and its tooltip.
    tray: Option<(win::Icon, String)>,
    menu_ids: Vec<String>,
    toaster: Option<Result<win::Toaster, String>>,
    /// The notification a balloon shows, whose click is a balloon's.
    balloon: Option<u64>,
    taskbar: Option<Result<win::Taskbar, i32>>,
    told: bool,
  }

  fn start(inner: &Rc<RefCell<Inner>>) -> bool {
    if inner.borrow().started {
      return true;
    }
    let weak: Weak<RefCell<Inner>> = Rc::downgrade(inner);
    let started = win::start(Rc::new(move |event| {
      let Some(inner) = weak.upgrade() else {
        return;
      };
      // The menu's own loop may call this while the shell is busy; what
      // it needs then is only read.
      let Ok(inner) = inner.try_borrow() else {
        return;
      };
      match event {
        PlatformEvent::TrayClicked => {
          queue_shell_event(ShellEvent::TrayClicked)
        },
        PlatformEvent::MenuChosen(n) => {
          if let Some(id) = chosen(&inner.menu_ids, n) {
            queue_shell_event(ShellEvent::TrayChosen(id));
          }
        },
        PlatformEvent::BalloonClicked => {
          if let Some(id) = inner.balloon {
            queue_shell_event(ShellEvent::NotificationClicked {
              id: dovetail_core::NotificationHandle::from_number(id),
              button: None,
            });
          }
        },
        PlatformEvent::TaskbarRestarted => {
          if let Some((icon, tip)) = &inner.tray {
            win::set_tray(icon, tip, true);
          }
        },
        PlatformEvent::MenuOpened => {},
      }
    }));
    let mut i = inner.borrow_mut();
    match started {
      Ok(()) => i.started = true,
      Err(e) => tell_once(&mut i.told, "the tray", &e),
    }
    i.started
  }

  /// Sets up toasts for the application's id, once.
  fn toaster(inner: &mut Inner) -> Option<&mut win::Toaster> {
    if inner.toaster.is_none() {
      let (name, id) = names();
      let activator = toast_activator(&id);
      if under_dev()
        && let Err(e) = win::ensure_shortcut(&id, &name, &activator)
      {
        dovetail_core::warning!(
          "shell",
          "the Start menu shortcut for toasts: {e}"
        );
      }
      win::set_on_activate(Some(Arc::new(|arguments: String| {
        if let Some((id, button)) = toast_clicked(&arguments) {
          queue_shell_event(ShellEvent::NotificationClicked {
            id: dovetail_core::NotificationHandle::from_number(id),
            button,
          });
        }
      })));
      inner.toaster = Some(win::Toaster::for_app(&id, &name, &activator));
    }
    inner.toaster.as_mut()?.as_mut().ok()
  }

  pub(super) fn notify(
    inner: &Rc<RefCell<Inner>>,
    id: u64,
    n: &NotificationSpec,
  ) -> bool {
    let mut i = inner.borrow_mut();
    let picture = n
      .icon
      .as_ref()
      .and_then(|icon| icon_file(id, icon));
    let shown = toaster(&mut i)
      .map(|t| t.show_keyed(id, &toast_xml(id, n, picture.as_deref())));
    match shown {
      Some(Ok(())) => true,
      // Balloons when toasts cannot be shown, if there is a tray icon.
      other => {
        let why = match other {
          Some(Err(e)) => e,
          _ => match &i.toaster {
            Some(Err(e)) => e.clone(),
            _ => "no toasts".into(),
          },
        };
        if i.tray.is_some() && win::balloon(&n.title, &n.text) {
          i.balloon = Some(id);
          return true;
        }
        tell_once(&mut i.told, "notifications", &why);
        false
      },
    }
  }

  pub(super) fn withdraw(
    inner: &Rc<RefCell<Inner>>,
    id: u64,
  ) {
    let mut i = inner.borrow_mut();
    if let Some(Ok(t)) = i.toaster.as_mut() {
      t.hide(id);
    }
    if i.balloon == Some(id) {
      i.balloon = None;
    }
  }

  /// The tray icon's side in pixels: the small icon's, at the main
  /// monitor's scale.
  fn tray_side() -> u32 {
    let scale = dovetail_core::monitors()
      .iter()
      .find(|m| m.primary)
      .map_or(1.0, |m| m.scale);
    (16.0 * scale).round() as u32
  }

  pub(super) fn set_tray(
    inner: &Rc<RefCell<Inner>>,
    tray: Option<&TraySpec>,
  ) -> bool {
    let Some(tray) = tray else {
      let mut i = inner.borrow_mut();
      if i.tray.take().is_some() {
        win::remove_tray();
      }
      return false;
    };
    if !start(inner) {
      return false;
    }
    let pixels = tray.icon.draw(tray_side());
    let rgba = inked(&pixels, tray.icon.is_template());
    let Some(icon) = win::Icon::new(pixels.width, pixels.height, &rgba) else {
      return false;
    };
    let (entries, ids) = menu_entries(&tray.menu);
    let mut i = inner.borrow_mut();
    let adding = i.tray.is_none();
    if !win::set_tray(&icon, &tray.tooltip, adding) {
      return false;
    }
    win::set_menu(entries);
    i.menu_ids = ids;
    i.tray = Some((icon, tray.tooltip.clone()));
    true
  }

  fn hwnd(window: &Window) -> Option<isize> {
    match window.window_handle().ok()?.as_raw() {
      RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
      _ => None,
    }
  }

  pub(super) fn show_taskbar(
    inner: &Rc<RefCell<Inner>>,
    windows: &[&Window],
    state: &TaskbarState,
  ) {
    let mut i = inner.borrow_mut();
    if i.taskbar.is_none() {
      i.taskbar = Some(win::Taskbar::new());
    }
    let Some(Ok(list)) = &i.taskbar else {
      return;
    };
    let badge = state.badge.and_then(|_| {
      let side = (16.0 * windows.first().map_or(1.0, |w| w.scale_factor()))
        .round() as u32;
      win::Icon::new(side, side, &badge_dot(side))
    });
    let text = state
      .badge
      .map_or(String::new(), |n| format!("{n} new"));
    for window in windows {
      if let Some(h) = hwnd(window) {
        let _ = list.progress(h, state.progress);
        let _ = list.overlay(h, badge.as_ref(), &text);
      }
    }
  }

  pub(super) fn stop(inner: &Rc<RefCell<Inner>>) {
    let mut i = inner.borrow_mut();
    win::set_on_activate(None);
    i.toaster = None;
    i.tray = None;
    if i.started {
      win::stop();
      i.started = false;
    }
  }
}

#[cfg(target_os = "macos")]
mod system {
  use std::cell::RefCell;
  use std::collections::HashMap;
  use std::rc::{Rc, Weak};
  use std::sync::Arc;

  use dovetail_core::host::{NotificationSpec, queue_shell_event};
  use dovetail_core::{ShellEvent, TaskbarState, TraySpec};
  use winit::window::Window;

  use super::{PlatformEvent, chosen, menu_entries, premultiplied, tell_once};
  use crate::platform::macos_shell as mac;

  #[derive(Default)]
  pub(super) struct Inner {
    started: bool,
    menu_ids: Vec<String>,
    tray: bool,
    notifier: Option<Result<mac::Notifier, String>>,
    /// The notification centre's ids, by ours.
    shown: HashMap<u64, String>,
    told: bool,
  }

  fn start(inner: &Rc<RefCell<Inner>>) -> bool {
    if inner.borrow().started {
      return true;
    }
    let weak: Weak<RefCell<Inner>> = Rc::downgrade(inner);
    let started = mac::start(Rc::new(move |event| {
      if let PlatformEvent::MenuChosen(n) = event
        && let Some(inner) = weak.upgrade()
        && let Ok(inner) = inner.try_borrow()
        && let Some(id) = chosen(&inner.menu_ids, n)
      {
        queue_shell_event(ShellEvent::TrayChosen(id));
      }
    }));
    let mut i = inner.borrow_mut();
    match started {
      Ok(()) => i.started = true,
      Err(e) => tell_once(&mut i.told, "the menu bar", &e),
    }
    i.started
  }

  pub(super) fn notify(
    inner: &Rc<RefCell<Inner>>,
    id: u64,
    n: &NotificationSpec,
  ) -> bool {
    let mut i = inner.borrow_mut();
    if i.notifier.is_none() {
      i.notifier = Some(mac::Notifier::new());
    }
    let buttons: Vec<(String, &str)> = n
      .buttons
      .iter()
      .enumerate()
      .map(|(b, label)| (format!("b{b}"), label.as_str()))
      .collect();
    let buttons: Vec<(&str, &str)> = buttons
      .iter()
      .map(|(b, l)| (b.as_str(), *l))
      .collect();
    let on_click = Arc::new(move |action: String| {
      let button = action
        .strip_prefix('b')
        .and_then(|b| b.parse::<usize>().ok());
      // The default action is the notification itself; dismissing it is
      // neither.
      if button.is_some()
        || action == "com.apple.UNNotificationDefaultActionIdentifier"
      {
        queue_shell_event(ShellEvent::NotificationClicked {
          id: dovetail_core::NotificationHandle::from_number(id),
          button,
        });
      }
    });
    let result = match i.notifier.as_mut() {
      Some(Ok(notifier)) => {
        notifier.show(&n.title, &n.text, &buttons, on_click)
      },
      Some(Err(e)) => Err(e.clone()),
      None => Err("no notifier".into()),
    };
    match result {
      Ok(centre_id) => {
        i.shown.insert(id, centre_id);
        true
      },
      Err(e) => {
        // Without a bundle, as with `cargo run`, notifications are logged.
        dovetail_core::info!(
          "shell",
          "notification not shown ({e}): {}: {}",
          n.title,
          n.text
        );
        tell_once(&mut i.told, "notifications", &e);
        false
      },
    }
  }

  pub(super) fn withdraw(
    inner: &Rc<RefCell<Inner>>,
    id: u64,
  ) {
    let mut i = inner.borrow_mut();
    if let Some(centre_id) = i.shown.remove(&id)
      && let Some(Ok(notifier)) = &i.notifier
    {
      notifier.withdraw(&centre_id);
    }
  }

  pub(super) fn set_tray(
    inner: &Rc<RefCell<Inner>>,
    tray: Option<&TraySpec>,
  ) -> bool {
    let Some(tray) = tray else {
      let mut i = inner.borrow_mut();
      if i.tray {
        mac::remove_tray();
        i.tray = false;
      }
      return false;
    };
    if !start(inner) {
      return false;
    }
    // Menu bar pictures are 18 points high: 36 pixels for sharp displays.
    let pixels = tray.icon.draw(36);
    let shown = mac::set_tray(
      pixels.width,
      pixels.height,
      &premultiplied(&pixels),
      &tray.tooltip,
      tray.icon.is_template(),
    );
    if !shown {
      return false;
    }
    let (entries, ids) = menu_entries(&tray.menu);
    mac::set_menu(entries);
    let mut i = inner.borrow_mut();
    i.menu_ids = ids;
    i.tray = true;
    true
  }

  pub(super) fn show_taskbar(
    _: &Rc<RefCell<Inner>>,
    _: &[&Window],
    state: &TaskbarState,
  ) {
    mac::badge(state.badge);
    mac::dock_progress(state.progress);
  }

  pub(super) fn stop(inner: &Rc<RefCell<Inner>>) {
    let mut i = inner.borrow_mut();
    if i.started {
      mac::stop();
      i.started = false;
    }
  }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod system {
  use std::cell::RefCell;
  use std::rc::Rc;

  use dovetail_core::host::NotificationSpec;
  use dovetail_core::{MenuItemSpec, TaskbarState, TraySpec};
  use winit::window::Window;

  use super::{inked, names, tell_once};
  use crate::linux_shell::{Bus, MenuLine, TrayData};

  #[derive(Default)]
  pub(super) struct Inner {
    bus: Option<Result<Bus, String>>,
    told: bool,
  }

  fn bus(inner: &mut Inner) -> Option<&mut Bus> {
    if inner.bus.is_none() {
      let (name, id) = names();
      inner.bus = Some(Bus::start(&name, &id, &id).map_err(|e| e.to_string()));
    }
    match inner.bus.as_mut()? {
      Ok(bus) => Some(bus),
      Err(e) => {
        let e = e.clone();
        tell_once(&mut inner.told, "the session bus", &e);
        None
      },
    }
  }

  pub(super) fn notify(
    inner: &Rc<RefCell<Inner>>,
    id: u64,
    n: &NotificationSpec,
  ) -> bool {
    let picture = n.icon.as_ref().map(|icon| {
      let pixels = icon.draw(64);
      (pixels.width, inked(&pixels, icon.is_template()))
    });
    let mut i = inner.borrow_mut();
    bus(&mut i)
      .is_some_and(|b| b.notify(id, &n.title, &n.text, &n.buttons, picture))
  }

  pub(super) fn withdraw(
    inner: &Rc<RefCell<Inner>>,
    id: u64,
  ) {
    if let Some(b) = bus(&mut inner.borrow_mut()) {
      b.withdraw(id);
    }
  }

  /// A menu's lines, and those of the menus inside it.
  fn lines(menu: &[MenuItemSpec]) -> Vec<MenuLine> {
    menu
      .iter()
      .map(|item| match item {
        MenuItemSpec::Separator => MenuLine::Separator,
        MenuItemSpec::Command { id, label, enabled, .. } => MenuLine::Item {
          label: label.clone(),
          enabled: *enabled,
          id: id.clone(),
        },
        MenuItemSpec::Submenu(menu) => MenuLine::Submenu {
          label: menu.title.clone(),
          lines: lines(&menu.items),
        },
      })
      .collect()
  }

  pub(super) fn set_tray(
    inner: &Rc<RefCell<Inner>>,
    tray: Option<&TraySpec>,
  ) -> bool {
    let data = tray.map(|tray| TrayData {
      tooltip: tray.tooltip.clone(),
      // The sizes panels ask for most, so each picks one to scale.
      pictures: [22, 32, 48]
        .into_iter()
        .map(|side| {
          let pixels = tray.icon.draw(side);
          (pixels.width, inked(&pixels, tray.icon.is_template()))
        })
        .collect(),
      menu: lines(&tray.menu),
    });
    let mut i = inner.borrow_mut();
    let shown = bus(&mut i).is_some_and(|b| b.set_tray(data.clone()));
    if data.is_some() && !shown {
      tell_once(
        &mut i.told,
        "the tray",
        "the desktop shows no tray icons (GNOME needs the AppIndicator extension)",
      );
    }
    shown
  }

  pub(super) fn show_taskbar(
    inner: &Rc<RefCell<Inner>>,
    _: &[&Window],
    state: &TaskbarState,
  ) {
    if let Some(b) = bus(&mut inner.borrow_mut()) {
      b.launcher(state);
    }
  }

  pub(super) fn stop(inner: &Rc<RefCell<Inner>>) {
    let mut i = inner.borrow_mut();
    if let Some(Ok(b)) = i.bus.as_mut() {
      b.set_tray(None);
    }
  }
}

#[cfg(not(any(windows, unix)))]
mod system {
  use std::cell::RefCell;
  use std::rc::Rc;

  use dovetail_core::host::NotificationSpec;
  use dovetail_core::{TaskbarState, TraySpec};
  use winit::window::Window;

  #[derive(Default)]
  pub(super) struct Inner;

  pub(super) fn notify(
    _: &Rc<RefCell<Inner>>,
    _: u64,
    _: &NotificationSpec,
  ) -> bool {
    false
  }

  pub(super) fn withdraw(
    _: &Rc<RefCell<Inner>>,
    _: u64,
  ) {
  }

  pub(super) fn set_tray(
    _: &Rc<RefCell<Inner>>,
    _: Option<&TraySpec>,
  ) -> bool {
    false
  }

  pub(super) fn show_taskbar(
    _: &Rc<RefCell<Inner>>,
    _: &[&Window],
    _: &TaskbarState,
  ) {
  }

  pub(super) fn stop(_: &Rc<RefCell<Inner>>) {}
}

#[cfg(test)]
mod tests {
  use dovetail_core::{MenuItemSpec, MenuSpec};

  use super::*;

  #[test]
  fn the_activator_is_a_named_guid_kept_for_the_id() {
    let a = toast_activator("com.example.board");
    assert_eq!(a, toast_activator("com.example.board"));
    assert_ne!(a, toast_activator("com.example.other"));
    assert_eq!(a.len(), 38);
    assert_eq!(&a[15..16], "5", "version 5");
  }

  #[test]
  fn a_toast_names_its_notification_and_buttons() {
    let n = NotificationSpec {
      title: "Done & dusted".into(),
      text: "<3".into(),
      icon: None,
      buttons: vec!["Snooze".into(), "Open".into()],
    };
    let xml = toast_xml(7, &n, None);
    assert!(xml.starts_with("<toast launch=\"n7\">"));
    assert!(xml.contains("<text>Done &amp; dusted</text><text>&lt;3</text>"));
    assert!(xml.contains("<action content=\"Open\" arguments=\"n7b1\"/>"));
    assert_eq!(toast_clicked("n7"), Some((7, None)));
    assert_eq!(toast_clicked("n7b1"), Some((7, Some(1))));
    assert_eq!(toast_clicked(""), None, "a balloon's click");
  }

  #[test]
  fn the_menu_is_numbered_from_one() {
    let menu = vec![
      MenuItemSpec::Command {
        id: "app.show".into(),
        label: "Show".into(),
        enabled: true,
        key: None,
        icon: None,
        checked: None,
      },
      MenuItemSpec::Separator,
      MenuItemSpec::Command {
        id: "app.quit".into(),
        label: "Quit".into(),
        enabled: false,
        key: None,
        icon: None,
        checked: Some(true),
      },
    ];
    let (entries, ids) = menu_entries(&menu);
    assert_eq!(ids, ["app.show", "app.quit"]);
    assert_eq!(
      entries[2],
      MenuEntry::Item {
        id: 2,
        text: "✓ Quit".into(),
        enabled: false
      }
    );
  }

  #[test]
  fn items_in_submenus_are_numbered_with_the_rest() {
    let command = |id: &str| MenuItemSpec::Command {
      id: id.into(),
      label: id.into(),
      enabled: true,
      key: None,
      icon: None,
      checked: None,
    };
    let item =
      |id, text: &str| MenuEntry::Item { id, text: text.into(), enabled: true };
    let menu = vec![
      command("a"),
      MenuItemSpec::Submenu(MenuSpec {
        title: "More".into(),
        items: vec![command("b")],
      }),
      command("c"),
    ];
    let (entries, ids) = menu_entries(&menu);
    assert_eq!(ids, ["a", "b", "c"]);
    assert_eq!(
      entries,
      [
        item(1, "a"),
        MenuEntry::Submenu {
          text: "More".into(),
          entries: vec![item(2, "b")]
        },
        item(3, "c"),
      ]
    );
  }

  #[test]
  fn a_badge_is_a_round_dot() {
    let dot = badge_dot(16);
    assert_eq!(dot.len(), 16 * 16 * 4);
    assert_eq!(dot[3], 0, "the corner is clear");
    assert_eq!(dot[(8 * 16 + 8) * 4 + 3], 255, "the middle is solid");
  }
}
