//! Notifications, the tray icon and the taskbar in tests (M23). Nothing
//! reaches the system: the desktop's memory shell records what the
//! application asked for, and clicks are queued as the system would send
//! them.

use dovetail_core::host::{
  NotificationSpec, SystemShell, memory_shell, queue_shell_event,
};
use dovetail_core::{
  MenuItemSpec, NotificationHandle, ShellEvent, TaskbarState, TraySpec,
};

use crate::TestUi;

/// The notifications shown and not withdrawn, oldest first, each with its
/// id.
pub(crate) fn notifications() -> Vec<(NotificationHandle, NotificationSpec)> {
  memory_shell().map_or_else(Vec::new, |m| m.notifications())
}

/// Queues a click on the newest notification titled `title`: on itself,
/// or on the button labelled `button`. The notification goes, as the
/// system takes a clicked one away.
#[track_caller]
pub(crate) fn queue_notification_click(
  title: &str,
  button: Option<&str>,
) {
  let list = notifications();
  let Some((id, n)) = list.iter().rev().find(|(_, n)| n.title == title) else {
    panic!(
      "no notification titled {title:?} is shown; there are {:?}",
      list
        .iter()
        .map(|(_, n)| &n.title)
        .collect::<Vec<_>>()
    );
  };
  let button = button.map(|b| {
    n.buttons
      .iter()
      .position(|l| l == b)
      .unwrap_or_else(|| {
        panic!(
          "the notification {title:?} has no button {b:?}: {:?}",
          n.buttons
        )
      })
  });
  queue_shell_event(ShellEvent::NotificationClicked { id: *id, button });
  if let Some(m) = memory_shell() {
    m.withdraw(*id);
  }
}

/// The tray icon, while one shows.
pub(crate) fn tray() -> Option<TraySpec> {
  memory_shell().and_then(|m| m.tray())
}

/// The id of the item labelled `label` in a tray menu or the menus inside
/// it, and whether it can be chosen.
fn tray_item(
  menu: &[MenuItemSpec],
  label: &str,
) -> Option<(String, bool)> {
  menu.iter().find_map(|item| match item {
    MenuItemSpec::Command { id, label: l, enabled, .. } => {
      (l == label).then(|| (id.clone(), *enabled))
    },
    MenuItemSpec::Submenu(menu) => tray_item(&menu.items, label),
    MenuItemSpec::Separator => None,
  })
}

/// Queues a choice of the tray menu's item labelled `label`.
#[track_caller]
pub(crate) fn queue_tray_choice(label: &str) {
  let Some(tray) = tray() else {
    panic!("no tray icon is shown");
  };
  let found = tray_item(&tray.menu, label);
  match found {
    Some((id, true)) => queue_shell_event(ShellEvent::TrayChosen(id)),
    Some((_, false)) => panic!("the tray menu's {label:?} is disabled"),
    None => panic!("the tray menu has no {label:?}"),
  }
}

/// Queues a click on the tray icon.
#[track_caller]
pub(crate) fn queue_tray_click() {
  assert!(tray().is_some(), "no tray icon is shown");
  queue_shell_event(ShellEvent::TrayClicked);
}

impl TestUi {
  /// The notifications the application showed and has not withdrawn,
  /// oldest first (M23).
  pub fn notifications(&self) -> Vec<NotificationSpec> {
    notifications()
      .into_iter()
      .map(|(_, n)| n)
      .collect()
  }

  /// Clicks the newest notification titled `title`, or with `button`,
  /// the button labelled so, as the user would in the system's
  /// notification centre (M23).
  ///
  /// # Panics
  ///
  /// When no such notification or button is shown.
  #[track_caller]
  pub fn click_notification(
    &mut self,
    title: &str,
    button: Option<&str>,
  ) {
    queue_notification_click(title, button);
    dovetail_core::host::deliver_shell_events(|| {});
    self.update();
  }

  /// The tray icon the application shows, if any (M23).
  pub fn tray(&self) -> Option<TraySpec> {
    tray()
  }

  /// Clicks the tray icon (M23).
  ///
  /// # Panics
  ///
  /// When none is shown.
  #[track_caller]
  pub fn click_tray(&mut self) {
    queue_tray_click();
    dovetail_core::host::deliver_shell_events(|| {});
    self.update();
  }

  /// Chooses the item labelled `label` from the tray icon's menu (M23).
  ///
  /// # Panics
  ///
  /// When there is no tray icon, or no such item, or it is disabled.
  #[track_caller]
  pub fn choose_from_tray(
    &mut self,
    label: &str,
  ) {
    queue_tray_choice(label);
    dovetail_core::host::deliver_shell_events(|| {});
    self.update();
  }

  /// What the application's taskbar buttons or dock icon show (M23).
  pub fn taskbar(&self) -> TaskbarState {
    dovetail_core::taskbar().0
  }
}
