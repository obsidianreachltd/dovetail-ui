//! The self-test, in real windows (M23, `TestWindows`). Nothing reaches
//! the system: what the application asks of it is recorded, and clicks on
//! notifications and the tray icon are sent as the system would send them.
//!
//! - The tray icon shows, with its menu, which follows the commands.
//! - The timer, started from the window, shows its progress on the
//!   taskbar, and when it ends a notification and a count.
//! - The timer is started and stopped from the tray icon's menu.
//! - With its window closed, the application runs on from its tray icon.
//!   A click on the notification opens the window, as does the tray menu's
//!   Show timer, and the notification's button starts the timer again.
//! - Quit takes the tray icon away, and the application ends.
//!
//! A tick is 50 milliseconds here, so the timer runs for a quarter of a
//! second. Each check has a time limit.

use std::process::ExitCode;
use std::time::Duration;

use dovetail::prelude::*;
use dovetail::{ExitPolicy, MenuItemSpec, Role, TaskbarProgress, View};
use dovetail_testing::text;
use dovetail_testing::windows::{TestWindow, TestWindows};

use crate::{AGAIN, DONE, TITLE};

fn button(label: &str) -> dovetail_testing::Find {
  role(Role::Button).label(label)
}

fn role(r: Role) -> dovetail_testing::Find {
  dovetail_testing::role(r)
}

/// Whether the tray menu's item `label` can be chosen.
fn tray_enabled(
  t: &TestWindows,
  label: &str,
) -> bool {
  let tray = t.tray().expect("the tray icon shows");
  tray
    .menu
    .iter()
    .find_map(|item| match item {
      MenuItemSpec::Command { label: l, enabled, .. } if l == label => {
        Some(*enabled)
      },
      _ => None,
    })
    .unwrap_or_else(|| panic!("the tray menu has {label:?}"))
}

fn running(t: &mut TestWindows) -> bool {
  matches!(t.taskbar().progress, TaskbarProgress::Normal(_))
}

fn window(t: &mut TestWindows) -> TestWindow {
  t.window_titled(TITLE)
}

pub fn run() -> ExitCode {
  let mut t = TestWindows::new();
  t.with(|cx| cx.set_exit_policy(ExitPolicy::AfterLastWindow));
  t.set_root(ui! { crate::App { length: 5, tick: Duration::from_millis(50) } });
  let w = window(&mut t);

  // The tray icon, its menu and its tooltip.
  let tray = t.tray().expect("the tray icon shows");
  assert_eq!(tray.tooltip, TITLE);
  assert!(tray.icon.is_template(), "a one-colour icon is a template");
  let labels: Vec<&str> = tray
    .menu
    .iter()
    .filter_map(|item| match item {
      MenuItemSpec::Command { label, .. } => Some(label.as_str()),
      _ => None,
    })
    .collect();
  assert_eq!(
    labels,
    [
      "Start timer",
      "Stop timer",
      "Show timer",
      "Quit"
    ]
  );
  assert!(tray_enabled(&t, "Start timer"));
  assert!(!tray_enabled(&t, "Stop timer"));
  let pixels = tray.icon.draw(32);
  assert_eq!((pixels.width, pixels.height), (32, 32));
  assert!(pixels.rgba.chunks(4).any(|p| p[3] > 0), "the icon is drawn");
  println!("PASS  the tray icon shows, with a menu that follows the commands");

  // Started from the window: progress, then a notification and a count.
  t.click(w, button("Start timer"));
  t.wait_until("progress on the taskbar", running);
  assert_eq!(t.taskbar().badge, None);
  assert!(tray_enabled(&t, "Stop timer"));
  assert!(!tray_enabled(&t, "Start timer"));
  t.wait_until("the timer's notification", |t| {
    t.notifications().iter().any(|n| n.title == DONE)
  });
  let shown = t.notifications();
  let done = shown.iter().find(|n| n.title == DONE).unwrap();
  assert_eq!(done.text, "5 seconds have passed.");
  assert_eq!(done.buttons, [AGAIN]);
  // The taskbar follows on the next rebuild, which may come a frame after
  // the notification (it did on macOS CI).
  t.wait_until("no progress and a count of one", |t| {
    t.taskbar().progress == TaskbarProgress::None
      && t.taskbar().badge == Some(1)
  });
  t.wait_until("the window to say so", move |t| {
    t.has(w, text("The timer is stopped."))
  });
  println!(
    "PASS  the timer showed its progress, then a notification and a count"
  );

  // Started and stopped from the tray icon's menu.
  t.choose_from_tray("Start timer");
  t.wait_until("progress on the taskbar", running);
  assert!(tray_enabled(&t, "Stop timer"));
  t.choose_from_tray("Stop timer");
  t.wait_until("no progress", |t| {
    t.taskbar().progress == TaskbarProgress::None
  });
  assert!(tray_enabled(&t, "Start timer"));
  assert_eq!(t.taskbar().badge, Some(1), "a stopped timer is not counted");
  println!("PASS  the tray icon's menu started and stopped the timer");

  // With its window closed, it runs on from its tray icon.
  t.request_close(w);
  t.wait_until("the window to close", move |t| !t.is_open(w));
  assert!(
    !t.would_end(),
    "the tray icon keeps the application running"
  );
  assert!(t.tray().is_some());
  t.click_notification(DONE, None);
  let w = window(&mut t);
  assert!(t.notifications().is_empty(), "a clicked notification goes");
  assert_eq!(t.taskbar().badge, None, "the count is seen");
  t.request_close(w);
  t.wait_until("the window to close", move |t| !t.is_open(w));
  t.choose_from_tray("Show timer");
  let w = window(&mut t);
  t.request_close(w);
  t.wait_until("the window to close", move |t| !t.is_open(w));
  // With no window, the timer runs, ends and is started again from its
  // notification's button.
  t.choose_from_tray("Start timer");
  t.wait_until("the timer's notification", |t| {
    !t.notifications().is_empty()
  });
  t.click_notification(DONE, Some(AGAIN));
  t.wait_until("progress on the taskbar", running);
  assert!(t.windows().is_empty(), "the button opens no window");
  t.wait_until("the next notification", |t| !t.notifications().is_empty());
  t.wait_until("a count of two", |t| t.taskbar().badge == Some(2));
  println!(
    "PASS  with no window it ran on, the notification and tray menu \
     opened its window, and the notification's button started the timer"
  );

  // Quit takes the tray icon away, and the application ends.
  t.choose_from_tray("Quit");
  t.wait_until("the tray icon to go", |t| t.tray().is_none());
  assert_eq!(t.taskbar().badge, None);
  assert!(t.would_end(), "with no tray icon and no window, it ends");
  t.set_root(View::Empty);
  println!("PASS  Quit took the tray icon away and the application ends");

  println!(
    "PASS  the tray icon, notifications and the taskbar work from a timer"
  );
  ExitCode::SUCCESS
}
