//! Reaching the user outside the application's windows (M23, D0033):
//! notifications, an icon in the tray or menu bar, and progress, a badge
//! or a request for attention on the taskbar or dock icon.
//!
//! - [`notify`] shows a [`Notification`], and gives a handle that can take
//!   it away again.
//! - [`set_tray`] shows a [`Tray`] icon with a menu, or takes it away.
//!   While one shows, the desktop keeps the application running with no
//!   window open.
//! - [`set_taskbar_progress`], [`set_badge`] and [`set_attention`] change
//!   the [`TaskbarState`], which the desktop shows on the application's
//!   taskbar buttons or dock icon.
//!
//! The desktop crate installs the system's [`SystemShell`] with
//! [`set_system_shell`]. Until it does, as in tests, a [`MemoryShell`]
//! records what was asked for, and [`memory_shell`] gives it to test
//! tools.
//!
//! Clicks and menu choices come back from the system, sometimes on other
//! threads, through [`queue_shell_event`]. The desktop hands them to the
//! application's callbacks on the UI thread with [`deliver_shell_events`].

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Mutex;

use crate::menu::MenuItemSpec;
use crate::view::Callback;

/// A picture drawn for the system at the size it asks for (M23).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconPixels {
  /// Pixels across.
  pub width: u32,
  /// Pixels down.
  pub height: u32,
  /// Red, green, blue and alpha for each pixel, row by row, in sRGB, not
  /// premultiplied.
  pub rgba: Rc<[u8]>,
}

/// An icon for the tray, a notification or a badge, which can be drawn at
/// any size: each system asks for its own (M23). This crate knows no
/// image types, so `dovetail-image` makes them from icons and bitmaps.
#[derive(Clone)]
pub struct SystemIcon {
  draw: Rc<dyn Fn(u32) -> IconPixels>,
  template: bool,
}

impl SystemIcon {
  /// An icon drawn by `draw` to fit a square of the pixels it is given.
  pub fn new(draw: impl Fn(u32) -> IconPixels + 'static) -> SystemIcon {
    SystemIcon { draw: Rc::new(draw), template: false }
  }

  /// This icon as a template: one colour, drawn in black, which the
  /// system may colour as it colours its own, as macOS's menu bar does.
  pub fn template(mut self) -> SystemIcon {
    self.template = true;
    self
  }

  /// True for a template icon (see [`SystemIcon::template`]).
  pub fn is_template(&self) -> bool {
    self.template
  }

  /// The icon drawn to fit a square `side` pixels across.
  pub fn draw(
    &self,
    side: u32,
  ) -> IconPixels {
    (self.draw)(side.max(1))
  }
}

impl PartialEq for SystemIcon {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    Rc::ptr_eq(&self.draw, &other.draw) && self.template == other.template
  }
}

impl std::fmt::Debug for SystemIcon {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("SystemIcon")
      .field("template", &self.template)
      .finish_non_exhaustive()
  }
}

/// A notification the system shows (M23).
///
/// ```
/// use dovetail_core::{Notification, notify};
///
/// if let Ok(shown) = notify(
///   Notification::new("Backup done", "128 files were copied.")
///     .on_click(|| println!("opened"))
///     .button("Show files", || println!("show")),
/// ) {
///   shown.withdraw();
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Notification {
  /// Its title.
  pub title: String,
  /// Its text.
  pub text: String,
  /// A picture shown with it, where the system shows one. Without it, the
  /// application's own icon.
  pub icon: Option<SystemIcon>,
  /// Called when the notification itself is clicked, after the
  /// application's front window is brought forward.
  pub on_click: Option<Callback<()>>,
  /// Up to two buttons, each a label and what it does.
  pub buttons: Vec<(String, Callback<()>)>,
}

impl Notification {
  /// A notification with a title and text.
  pub fn new(
    title: impl Into<String>,
    text: impl Into<String>,
  ) -> Notification {
    Notification {
      title: title.into(),
      text: text.into(),
      ..Notification::default()
    }
  }

  /// Shows `icon` with it.
  pub fn icon(
    mut self,
    icon: SystemIcon,
  ) -> Notification {
    self.icon = Some(icon);
    self
  }

  /// Runs `f` when it is clicked.
  pub fn on_click(
    mut self,
    f: impl Fn() + 'static,
  ) -> Notification {
    self.on_click = Some(Callback::new(move |()| f()));
    self
  }

  /// Adds a button. Systems show at most two; later ones are left out.
  pub fn button(
    mut self,
    label: impl Into<String>,
    f: impl Fn() + 'static,
  ) -> Notification {
    if self.buttons.len() < 2 {
      self
        .buttons
        .push((label.into(), Callback::new(move |()| f())));
    }
    self
  }

  /// What the system is given: everything but the callbacks.
  fn spec(&self) -> NotificationSpec {
    NotificationSpec {
      title: self.title.clone(),
      text: self.text.clone(),
      icon: self.icon.clone(),
      buttons: self
        .buttons
        .iter()
        .map(|(l, _)| l.clone())
        .collect(),
    }
  }
}

/// A notification as the system is given it (M23).
#[derive(Clone, Debug, PartialEq)]
pub struct NotificationSpec {
  /// Its title.
  pub title: String,
  /// Its text.
  pub text: String,
  /// Its picture, if any.
  pub icon: Option<SystemIcon>,
  /// The buttons' labels, in order.
  pub buttons: Vec<String>,
}

/// A notification shown with [`notify`]. It stays until the user closes
/// it, or [`withdraw`](Self::withdraw) takes it away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NotificationHandle(u64);

impl NotificationHandle {
  /// The number that names it, for a host to give the system.
  pub const fn number(self) -> u64 {
    self.0
  }

  /// The handle the system names as `number`, when it tells of a click.
  /// For hosts only: an application gets its handles from [`notify`].
  pub fn from_number(number: u64) -> NotificationHandle {
    NotificationHandle(number)
  }

  /// Takes the notification away, where the system allows it. Its
  /// callbacks are not called after this.
  pub fn withdraw(self) {
    let removed = NOTIFICATIONS.with_borrow_mut(|n| n.remove(&self.0));
    if removed.is_some() {
      system_shell().withdraw(self);
    }
  }
}

/// A tray icon: an icon in the system tray (Windows and Linux) or the
/// menu bar (macOS), with a tooltip and a menu (M23).
#[derive(Debug, Clone)]
pub struct Tray {
  /// Its picture.
  pub icon: SystemIcon,
  /// Its tooltip, which is also its name for assistive tools.
  pub tooltip: String,
  /// Its menu. A command's id is given to `on_choose` when it is chosen.
  pub menu: Vec<MenuItemSpec>,
  /// Called with an item's id when one is chosen.
  pub on_choose: Callback<String>,
  /// Called when the icon is clicked, where the system tells: Windows and
  /// Linux. macOS opens the menu instead.
  pub on_click: Option<Callback<()>>,
}

/// A tray icon as the system is given it (M23).
#[derive(Clone, Debug, PartialEq)]
pub struct TraySpec {
  /// Its picture.
  pub icon: SystemIcon,
  /// Its tooltip.
  pub tooltip: String,
  /// Its menu.
  pub menu: Vec<MenuItemSpec>,
}

/// Progress on the taskbar button or dock icon (M23).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum TaskbarProgress {
  /// None shown.
  #[default]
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

/// What the application's taskbar buttons or dock icon show (M23). It
/// belongs to the application, not to one window: macOS and Linux show
/// one icon for it, and on Windows each of its windows' buttons shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TaskbarState {
  /// Progress.
  pub progress: TaskbarProgress,
  /// A count, such as of new messages, or none.
  pub badge: Option<u32>,
  /// Whether the application asks for the user's attention: the button
  /// flashes, or the dock icon bounces.
  pub attention: bool,
}

/// What came back from the system (M23).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ShellEvent {
  /// A notification was clicked: itself, or one of its buttons by its
  /// place.
  NotificationClicked {
    /// The notification.
    id: NotificationHandle,
    /// The button, or `None` for the notification itself.
    button: Option<usize>,
  },
  /// A notification was closed, and its callbacks are no longer needed.
  NotificationClosed(NotificationHandle),
  /// The tray icon was clicked.
  TrayClicked,
  /// An item of the tray icon's menu was chosen, by its id.
  TrayChosen(String),
}

/// The system's notifications and tray (M23). The taskbar is read from
/// [`taskbar`] by the desktop, which knows the windows.
pub trait SystemShell {
  /// Shows a notification. `id` comes back in [`ShellEvent`]s.
  ///
  /// # Errors
  ///
  /// [`NotifyError`] when the system refused it.
  fn notify(
    &self,
    id: NotificationHandle,
    notification: &NotificationSpec,
  ) -> Result<(), NotifyError>;

  /// Takes a notification away, where the system allows it.
  fn withdraw(
    &self,
    id: NotificationHandle,
  );

  /// Shows the tray icon, changes it, or takes it away with `None`. False
  /// when the system does not show it, as on GNOME without the
  /// AppIndicator extension.
  fn set_tray(
    &self,
    tray: Option<&TraySpec>,
  ) -> bool;
}

/// A shell that shows nothing and records what it was asked for: the
/// default until the desktop installs the system's, as in tests (M23).
#[derive(Debug, Default)]
pub struct MemoryShell {
  shown: RefCell<Vec<(NotificationHandle, NotificationSpec)>>,
  tray: RefCell<Option<TraySpec>>,
  refuse_tray: Cell<bool>,
}

impl MemoryShell {
  /// The notifications shown and not withdrawn, oldest first.
  pub fn notifications(&self) -> Vec<(NotificationHandle, NotificationSpec)> {
    self.shown.borrow().clone()
  }

  /// The tray icon, while one shows.
  pub fn tray(&self) -> Option<TraySpec> {
    self.tray.borrow().clone()
  }

  /// Makes the tray refused from now on, as on a desktop that shows none.
  pub fn refuse_tray(
    &self,
    refuse: bool,
  ) {
    self.refuse_tray.set(refuse);
  }
}

impl SystemShell for MemoryShell {
  fn notify(
    &self,
    id: NotificationHandle,
    notification: &NotificationSpec,
  ) -> Result<(), NotifyError> {
    self
      .shown
      .borrow_mut()
      .push((id, notification.clone()));
    Ok(())
  }

  fn withdraw(
    &self,
    id: NotificationHandle,
  ) {
    self.shown.borrow_mut().retain(|(i, _)| *i != id);
  }

  fn set_tray(
    &self,
    tray: Option<&TraySpec>,
  ) -> bool {
    if self.refuse_tray.get() {
      *self.tray.borrow_mut() = None;
      return tray.is_none();
    }
    *self.tray.borrow_mut() = tray.cloned();
    true
  }
}

/// The tray's callbacks and whether the system shows it.
struct TrayState {
  on_choose: Callback<String>,
  on_click: Option<Callback<()>>,
  shown: bool,
}

/// What a desktop that waits for events is woken with.
pub type ShellWaker = std::sync::Arc<dyn Fn() + Send + Sync>;

thread_local! {
  static MEMORY: RefCell<Rc<MemoryShell>> = RefCell::new(Rc::default());
  static SHELL: RefCell<Option<Rc<dyn SystemShell>>> = const { RefCell::new(None) };
  static NOTIFICATIONS: RefCell<BTreeMap<u64, Notification>> =
    const { RefCell::new(BTreeMap::new()) };
  static NEXT: Cell<u64> = const { Cell::new(1) };
  static TRAY: RefCell<Option<TrayState>> = const { RefCell::new(None) };
  static TASKBAR: Cell<(TaskbarState, u64)> =
    Cell::new((TaskbarState::default(), 0));
  /// Whether this thread shows notifications or a tray icon: events
  /// queued on it stay on it, so tests on other threads never take them.
  static UI_THREAD: Cell<bool> = const { Cell::new(false) };
  /// Events queued on this thread.
  static LOCAL: RefCell<Vec<ShellEvent>> = const { RefCell::new(Vec::new()) };
}

static EVENTS: Mutex<Vec<ShellEvent>> = Mutex::new(Vec::new());
static WAKER: Mutex<Option<ShellWaker>> = Mutex::new(None);

/// Installs the system's shell for this thread, or a fresh
/// [`MemoryShell`] with `None`. What was shown through the old one is
/// forgotten.
pub fn set_system_shell(shell: Option<Rc<dyn SystemShell>>) {
  UI_THREAD.set(true);
  LOCAL.with_borrow_mut(Vec::clear);
  if shell.is_none() {
    MEMORY.with_borrow_mut(|m| *m = Rc::default());
  }
  SHELL.with_borrow_mut(|s| *s = shell);
  NOTIFICATIONS.with_borrow_mut(BTreeMap::clear);
  TRAY.with_borrow_mut(|t| *t = None);
  TASKBAR.set((TaskbarState::default(), 0));
  if let Ok(mut events) = EVENTS.lock() {
    events.clear();
  }
}

/// The shell in use.
pub fn system_shell() -> Rc<dyn SystemShell> {
  SHELL
    .with_borrow(Clone::clone)
    .unwrap_or_else(|| {
      MEMORY.with_borrow(|m| Rc::clone(m) as Rc<dyn SystemShell>)
    })
}

/// The shell that records, while no system shell is installed.
pub fn memory_shell() -> Option<Rc<MemoryShell>> {
  SHELL
    .with_borrow(Option::is_none)
    .then(|| MEMORY.with_borrow(Rc::clone))
}

/// Shows `notification`. Its callbacks are called on this thread, from
/// [`deliver_shell_events`].
///
/// # Errors
///
/// [`NotifyError`] when the system refused it. Its callbacks are dropped.
pub fn notify(
  notification: Notification
) -> Result<NotificationHandle, NotifyError> {
  UI_THREAD.set(true);
  let id = NEXT.get();
  NEXT.set(id + 1);
  let spec = notification.spec();
  NOTIFICATIONS.with_borrow_mut(|n| n.insert(id, notification));
  if let Err(e) = system_shell().notify(NotificationHandle(id), &spec) {
    NOTIFICATIONS.with_borrow_mut(|n| n.remove(&id));
    return Err(e);
  }
  Ok(NotificationHandle(id))
}

/// The system refused to show a notification.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct NotifyError(());

impl NotifyError {
  /// The error, for a [`SystemShell`] to return.
  pub fn new() -> NotifyError {
    NotifyError(())
  }
}

impl std::fmt::Display for NotifyError {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.write_str("the system did not show the notification")
  }
}

impl std::error::Error for NotifyError {}

/// Shows `tray`, changes it, or takes it away with `None`. True when the
/// system shows it.
pub fn set_tray(tray: Option<Tray>) -> bool {
  UI_THREAD.set(true);
  let shell = system_shell();
  match tray {
    Some(tray) => {
      let spec = TraySpec {
        icon: tray.icon,
        tooltip: tray.tooltip,
        menu: tray.menu,
      };
      let shown = shell.set_tray(Some(&spec));
      TRAY.with_borrow_mut(|t| {
        *t = Some(TrayState {
          on_choose: tray.on_choose,
          on_click: tray.on_click,
          shown,
        });
      });
      shown
    },
    None => {
      if TRAY.with_borrow_mut(Option::take).is_some() {
        shell.set_tray(None);
      }
      false
    },
  }
}

/// True while a tray icon is set and the system shows it. The desktop
/// keeps the application running then, with no window open.
pub fn tray_shown() -> bool {
  TRAY.with_borrow(|t| t.as_ref().is_some_and(|t| t.shown))
}

fn change_taskbar(change: impl FnOnce(&mut TaskbarState)) {
  let (mut state, generation) = TASKBAR.get();
  let old = state;
  change(&mut state);
  if state != old {
    TASKBAR.set((state, generation + 1));
  }
}

/// Shows `progress` on the taskbar buttons or dock icon.
pub fn set_taskbar_progress(progress: TaskbarProgress) {
  change_taskbar(|s| s.progress = progress);
}

/// Shows a count on the taskbar buttons or dock icon, or takes it away
/// with `None`.
pub fn set_badge(count: Option<u32>) {
  change_taskbar(|s| s.badge = count);
}

/// Asks for the user's attention, or stops asking.
pub fn set_attention(attention: bool) {
  change_taskbar(|s| s.attention = attention);
}

/// What the taskbar buttons or dock icon should show, and a number that
/// changes whenever it does.
pub fn taskbar() -> (TaskbarState, u64) {
  TASKBAR.get()
}

/// Queues an event from the system, from any thread, and wakes the
/// desktop. Queued on the UI thread, as the tray's events and tests' are,
/// it stays there.
pub fn queue_shell_event(event: ShellEvent) {
  if UI_THREAD.get() {
    LOCAL.with_borrow_mut(|l| l.push(event));
  } else if let Ok(mut events) = EVENTS.lock() {
    events.push(event);
  }
  if let Ok(waker) = WAKER.lock()
    && let Some(wake) = waker.as_ref()
  {
    wake();
  }
}

/// True while events are queued and not yet delivered.
pub fn shell_events_waiting() -> bool {
  LOCAL.with_borrow(|l| !l.is_empty())
    || EVENTS.lock().is_ok_and(|e| !e.is_empty())
}

/// Sets what wakes the desktop when an event is queued, or nothing.
pub fn set_shell_waker(waker: Option<ShellWaker>) {
  if let Ok(mut w) = WAKER.lock() {
    *w = waker;
  }
}

/// Calls the callbacks for the events queued, on this thread. When a
/// notification was clicked, `bring_forward` is called first, so the
/// desktop brings its front window forward before the callbacks run.
pub fn deliver_shell_events(bring_forward: impl FnOnce()) {
  UI_THREAD.set(true);
  let mut events = LOCAL.with_borrow_mut(std::mem::take);
  if let Ok(mut e) = EVENTS.lock() {
    events.append(&mut e);
  }
  if events.is_empty() {
    return;
  }
  if events
    .iter()
    .any(|e| matches!(e, ShellEvent::NotificationClicked { .. }))
  {
    bring_forward();
  }
  for event in events {
    match event {
      ShellEvent::NotificationClicked { id, button } => {
        // A notification is done with once clicked.
        let n = NOTIFICATIONS.with_borrow_mut(|n| n.remove(&id.0));
        let call = n.and_then(|n| match button {
          None => n.on_click,
          Some(b) => n.buttons.into_iter().nth(b).map(|(_, c)| c),
        });
        if let Some(call) = call {
          call.call(());
        }
      },
      ShellEvent::NotificationClosed(id) => {
        NOTIFICATIONS.with_borrow_mut(|n| n.remove(&id.0));
      },
      ShellEvent::TrayClicked => {
        let call =
          TRAY.with_borrow(|t| t.as_ref().and_then(|t| t.on_click.clone()));
        if let Some(call) = call {
          call.call(());
        }
      },
      ShellEvent::TrayChosen(item) => {
        let call =
          TRAY.with_borrow(|t| t.as_ref().map(|t| t.on_choose.clone()));
        if let Some(call) = call {
          call.call(item);
        }
      },
    }
  }
}

/// The notifications still waiting for a click, oldest first: their ids
/// and titles.
pub fn notifications_waiting() -> Vec<(NotificationHandle, String)> {
  NOTIFICATIONS.with_borrow(|n| {
    n.iter()
      .map(|(id, n)| (NotificationHandle(*id), n.title.clone()))
      .collect()
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  fn icon() -> SystemIcon {
    SystemIcon::new(|side| IconPixels {
      width: side,
      height: side,
      rgba: vec![0; (side * side * 4) as usize].into(),
    })
  }

  #[test]
  fn a_notification_is_recorded_and_its_clicks_reach_it() {
    set_system_shell(None);
    let clicks = Rc::new(RefCell::new(Vec::<&str>::new()));
    let (a, b, c) =
      (Rc::clone(&clicks), Rc::clone(&clicks), Rc::clone(&clicks));
    let shown = notify(
      Notification::new("Done", "All copied")
        .on_click(move || a.borrow_mut().push("body"))
        .button("Show", move || b.borrow_mut().push("show"))
        .button("Later", move || c.borrow_mut().push("later"))
        .button("Never", || {}),
    )
    .unwrap();
    let memory = memory_shell().expect("the memory shell");
    let list = memory.notifications();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].1.buttons, ["Show", "Later"], "two at most");
    queue_shell_event(ShellEvent::NotificationClicked {
      id: shown,
      button: Some(1),
    });
    let brought = Cell::new(false);
    deliver_shell_events(|| brought.set(true));
    assert!(brought.get(), "the window comes forward");
    assert_eq!(*clicks.borrow(), ["later"]);
    // Once clicked, it is done with.
    queue_shell_event(ShellEvent::NotificationClicked {
      id: shown,
      button: None,
    });
    deliver_shell_events(|| {});
    assert_eq!(*clicks.borrow(), ["later"]);
    let other = notify(Notification::new("Second", "")).unwrap();
    other.withdraw();
    assert_eq!(memory.notifications().len(), 1, "withdrawn");
    assert!(notifications_waiting().is_empty());
  }

  #[test]
  fn the_tray_keeps_its_callbacks_and_says_whether_it_shows() {
    set_system_shell(None);
    let chosen = Rc::new(RefCell::new(String::new()));
    let into = Rc::clone(&chosen);
    let tray = Tray {
      icon: icon(),
      tooltip: "Timer".into(),
      menu: Vec::new(),
      on_choose: Callback::new(move |id: String| *into.borrow_mut() = id),
      on_click: None,
    };
    assert!(set_tray(Some(tray.clone())));
    assert!(tray_shown());
    queue_shell_event(ShellEvent::TrayChosen("app.quit".into()));
    deliver_shell_events(|| {});
    assert_eq!(*chosen.borrow(), "app.quit");
    let memory = memory_shell().expect("the memory shell");
    assert_eq!(memory.tray().map(|t| t.tooltip), Some("Timer".into()));
    set_tray(None);
    assert!(!tray_shown());
    assert!(memory.tray().is_none());
    memory.refuse_tray(true);
    assert!(!set_tray(Some(tray)), "a desktop with no tray");
    assert!(!tray_shown());
  }

  #[test]
  fn the_taskbar_changes_its_number_only_when_it_changes() {
    set_system_shell(None);
    let (_, start) = taskbar();
    set_taskbar_progress(TaskbarProgress::Normal(0.5));
    set_badge(Some(3));
    let (state, n) = taskbar();
    assert_eq!(state.progress, TaskbarProgress::Normal(0.5));
    assert_eq!(state.badge, Some(3));
    assert_eq!(n, start + 2);
    set_badge(Some(3));
    assert_eq!(taskbar().1, n, "the same again changes nothing");
  }
}
