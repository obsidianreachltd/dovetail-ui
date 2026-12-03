//! M23: the tray icon, notifications and the taskbar, with no window. What
//! reaches the system is read from the memory shell.

use dovetail::commands::{Commands, Menu, MenuItem, TrayIcon};
use dovetail::documents::{Badge, TaskState, TaskbarTask};
use dovetail::prelude::*;
use dovetail::{
  Callback, IconPixels, MenuItemSpec, Notification, Progress, SystemIcon,
  TaskbarProgress, notify,
};
use dovetail_core::Role;
use dovetail_testing::{TestUi, label, role, text};

fn dot() -> SystemIcon {
  SystemIcon::new(|side| IconPixels {
    width: side,
    height: side,
    rgba: vec![0; (side * side * 4) as usize].into(),
  })
  .template()
}

/// The tray menu's items: their labels, and whether each is enabled.
fn tray_items(ui: &TestUi) -> Vec<(String, bool)> {
  ui.tray()
    .expect("the tray icon shows")
    .menu
    .into_iter()
    .filter_map(|item| match item {
      MenuItemSpec::Command { label, enabled, .. } => Some((label, enabled)),
      _ => None,
    })
    .collect()
}

#[component]
fn Tray() -> View {
  let count = use_state(|| 0u32);
  let clicks = use_state(|| 0u32);
  let shown = use_state(|| true);
  let commands = use_state(|| {
    Commands::new()
      .define("add", "Add one", Some("Mod+A"), move || {
        count.update(|n| *n += 1)
      })
      .define("reset", "Reset", None, move || count.set(0))
      .enabled_when("reset", move || count.get() > 0)
  })
  .get();
  let icon = use_state(dot).get();
  let menu = Menu {
    title: "Tray".into(),
    items: vec![
      MenuItem::Command("add".into()),
      MenuItem::Separator,
      MenuItem::Command("reset".into()),
    ],
  };
  let tray = if shown.get() {
    ui! {
      TrayIcon {
        commands: commands,
        icon: icon,
        tooltip: format!("Count {}", count.get()),
        menu: menu,
        on_click: Some(Callback::new(move |()| clicks.update(|n| *n += 1))),
      }
    }
  } else {
    View::Empty
  };
  ui! {
    Column {
      Text { value: count.map(|n| format!("Count: {n}")) }
      Text { value: clicks.map(|n| format!("Clicks: {n}")) }
      Button { text: "Hide", on_click: move |_| shown.set(false) }
      { tray }
    }
  }
}

#[test]
fn a_tray_icon_follows_its_commands_and_runs_them() {
  let mut ui = TestUi::new(ui! { Tray {} });
  let tray = ui.tray().expect("the tray icon shows");
  assert_eq!(tray.tooltip, "Count 0");
  assert!(tray.icon.is_template());
  assert!(
    tray
      .menu
      .iter()
      .any(|i| matches!(i, MenuItemSpec::Separator)),
    "{:?}",
    tray.menu
  );
  assert!(
    tray
      .menu
      .iter()
      .all(|i| !matches!(i, MenuItemSpec::Command { key: Some(_), .. })),
    "the system's tray menus show no shortcuts"
  );
  assert_eq!(
    tray_items(&ui),
    [
      ("Add one".to_string(), true),
      ("Reset".to_string(), false)
    ]
  );

  ui.choose_from_tray("Add one");
  ui.find(text("Count: 1"));
  assert_eq!(ui.tray().unwrap().tooltip, "Count 1");
  assert_eq!(
    tray_items(&ui),
    [
      ("Add one".to_string(), true),
      ("Reset".to_string(), true)
    ],
    "the menu follows the command's state"
  );
  ui.choose_from_tray("Reset");
  ui.find(text("Count: 0"));

  ui.click_tray();
  ui.find(text("Clicks: 1"));

  ui.click(role(Role::Button).label("Hide"));
  assert!(ui.tray().is_none(), "the icon goes with its component");
}

#[test]
#[should_panic(expected = "is disabled")]
fn a_disabled_tray_item_cannot_be_chosen() {
  let mut ui = TestUi::new(ui! { Tray {} });
  ui.choose_from_tray("Reset");
}

#[component]
fn Task() -> View {
  let fraction = use_state(|| Some(0.25f32));
  let state = use_state(TaskState::default);
  let count = use_state(|| Some(3u32));
  let shown = use_state(|| true);
  let progress = fraction.get().map(|f| Progress {
    fraction: Some(f),
    message: String::new(),
  });
  let parts = if shown.get() {
    ui! {
      TaskbarTask { progress: progress, state: state.get() }
      Badge { count: count.get() }
    }
  } else {
    View::Empty
  };
  ui! {
    Column {
      Button { text: "Pause", on_click: move |_| state.set(TaskState::Paused) }
      Button { text: "Clear", on_click: move |_| count.set(None) }
      Button { text: "Hide", on_click: move |_| shown.set(false) }
      { parts }
    }
  }
}

#[test]
fn taskbar_progress_and_a_badge_follow_their_components() {
  let mut ui = TestUi::new(ui! { Task {} });
  assert_eq!(ui.taskbar().progress, TaskbarProgress::Normal(0.25));
  assert_eq!(ui.taskbar().badge, Some(3));
  ui.click(label("Pause"));
  assert_eq!(ui.taskbar().progress, TaskbarProgress::Paused(0.25));
  ui.click(label("Clear"));
  assert_eq!(ui.taskbar().badge, None);
  ui.click(label("Hide"));
  assert_eq!(ui.taskbar().progress, TaskbarProgress::None);
}

#[component]
fn Notifier() -> View {
  let said = use_state(String::new);
  let send = move |_| {
    notify(
      Notification::new("Copied", "3 files were copied.")
        .on_click(move || said.set("opened".into()))
        .button("Undo", move || said.set("undone".into())),
    )
    .expect("the memory shell shows it");
  };
  ui! {
    Column {
      Button { text: "Send", on_click: send }
      Text { value: said.map(|s| format!("Said: {s}")) }
    }
  }
}

#[test]
fn a_notification_and_its_buttons_run_their_callbacks() {
  let mut ui = TestUi::new(ui! { Notifier {} });
  ui.click(label("Send"));
  let shown = ui.notifications();
  assert_eq!(shown.len(), 1);
  assert_eq!(shown[0].title, "Copied");
  assert_eq!(shown[0].buttons, ["Undo"]);
  ui.click_notification("Copied", Some("Undo"));
  ui.find(text("Said: undone"));
  assert!(ui.notifications().is_empty(), "a clicked notification goes");

  ui.click(label("Send"));
  ui.click_notification("Copied", None);
  ui.find(text("Said: opened"));
}
