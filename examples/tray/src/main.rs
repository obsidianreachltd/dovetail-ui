//! M23 example: a timer that runs from its tray icon.
//!
//! - `cargo run -p example-tray` opens a window and puts an icon in the
//!   system tray (Windows and Linux) or the menu bar (macOS). The icon's
//!   menu starts and stops the timer, shows the window and quits.
//! - While the timer runs, its progress shows on the taskbar button or the
//!   dock icon. When it ends, a notification says so, and the number of
//!   timers that ended unseen shows on the taskbar button or dock icon. A
//!   click on the notification opens the window; its button starts the
//!   timer again.
//! - Closing the window does not end the application: it runs on from its
//!   tray icon until Quit is chosen.
//! - On Windows, toasts need the application's Start menu shortcut, which
//!   the installer makes, or `dovetail dev` (D0033). Without it, a click on
//!   a toast may do nothing. On macOS, notifications need an application
//!   bundle; without one they are only logged. The bundle must be signed,
//!   at least ad hoc, as `dovetail build --package` does unless given
//!   `--no-sign`. macOS refuses notifications from an unsigned bundle, and
//!   nothing says so but the system log.
//! - `cargo run -p example-tray -- --self-test` checks all of this in real
//!   windows, with what reaches the system recorded instead.

mod self_test;

use std::process::ExitCode;
use std::time::Duration;

use dovetail::commands::{CommandButton, Commands, Menu, MenuItem, TrayIcon};
use dovetail::documents::{Badge, TaskbarTask};
use dovetail::image::Icon;
use dovetail::prelude::*;
use dovetail::{
  Callback, Edges, Element, ElementKind, Notification, Progress, Style, Task,
  notify,
};

/// The window's title.
pub(crate) const TITLE: &str = "Tray timer";
/// The notification's title.
pub(crate) const DONE: &str = "Timer done";
/// The notification's button.
pub(crate) const AGAIN: &str = "Start again";

/// The tray icon: a clock, in one colour, so the system colours it.
const CLOCK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="13" r="8"/><path d="M12 9v4l3 2M9 2h6"/></svg>"#;

/// The timer's state. Every part is a signal, so it can be copied into
/// callbacks.
#[derive(Clone, Copy)]
struct Timer {
  /// Its length, in ticks.
  length: u32,
  /// How long a tick is: a second, or less in the self-test.
  tick: Duration,
  /// The ticks left while it runs.
  left: Signal<u32>,
  /// The next tick, while it runs.
  task: Signal<Option<Task>>,
  /// How many times it ended since the window was last shown.
  unseen: Signal<u32>,
  /// Whether the window is open.
  window: Signal<bool>,
}

impl Timer {
  fn running(self) -> bool {
    self.task.get().is_some()
  }

  fn start(self) {
    self.stop();
    self.left.set(self.length);
    self.next();
  }

  fn stop(self) {
    if let Some(task) = self.task.get() {
      task.cancel();
    }
    self.task.set(None);
  }

  fn next(self) {
    let task = Task::after(self.tick, Callback::new(move |()| self.ticked()));
    self.task.set(Some(task));
  }

  fn ticked(self) {
    let left = self.left.get().saturating_sub(1);
    self.left.set(left);
    if left > 0 {
      self.next();
      return;
    }
    self.task.set(None);
    self.unseen.update(|n| *n += 1);
    // Where the system shows no notification, the tray's count still says
    // the timer is done.
    let _ = notify(
      Notification::new(DONE, format!("{} seconds have passed.", self.length))
        .on_click(move || self.show())
        .button(AGAIN, move || self.start()),
    );
  }

  /// Opens the window, and counts every ended timer as seen.
  fn show(self) {
    self.window.set(true);
    self.unseen.set(0);
  }

  /// What the taskbar shows: none while it waits.
  fn progress(self) -> Option<Progress> {
    self.running().then(|| {
      let done = self.length - self.left.get();
      Progress {
        fraction: Some(done as f32 / self.length as f32),
        message: seconds_left(self.left.get()),
      }
    })
  }
}

fn seconds_left(n: u32) -> String {
  if n == 1 {
    "1 second left".into()
  } else {
    format!("{n} seconds left")
  }
}

/// The whole application: its tray icon, its taskbar state and its
/// window. A tick is `tick` long, and the timer runs for `length` ticks.
#[component]
pub(crate) fn App(
  length: u32,
  tick: Duration,
) -> View {
  let quit = use_state(|| false);
  let left = use_state(|| 0u32);
  let task = use_state(|| None::<Task>);
  let unseen = use_state(|| 0u32);
  let window = use_state(|| true);
  let timer = Timer { length, tick, left, task, unseen, window };
  let commands = use_state(|| {
    Commands::new()
      .define("start", "Start timer", None, move || timer.start())
      .define("stop", "Stop timer", None, move || timer.stop())
      .define("show", "Show timer", None, move || timer.show())
      .define("quit", "Quit", None, move || {
        timer.stop();
        quit.set(true);
      })
      .enabled_when("start", move || !timer.running())
      .enabled_when("stop", move || timer.running())
  })
  .get();
  let icon = use_state(|| {
    Icon::from_svg(CLOCK)
      .expect("the clock is valid")
      .system_icon()
  })
  .get();
  if quit.get() {
    // The tray icon goes with everything else, so the application ends.
    return View::Empty;
  }
  let menu = Menu {
    title: TITLE.into(),
    items: vec![
      MenuItem::Command("start".into()),
      MenuItem::Command("stop".into()),
      MenuItem::Separator,
      MenuItem::Command("show".into()),
      MenuItem::Command("quit".into()),
    ],
  };
  let tooltip = if timer.running() {
    format!("{TITLE}: {}", seconds_left(left.get()))
  } else {
    TITLE.to_string()
  };
  let unseen_count = unseen.get();
  let shown = if window.get() {
    ui! {
      Window {
        title: TITLE,
        size: (360.0, 200.0),
        on_close: move |()| window.set(false),
        Main { commands: commands, timer_left: left, running: task }
      }
    }
  } else {
    View::Empty
  };
  ui! {
    TrayIcon {
      commands: commands,
      icon: icon,
      tooltip: tooltip,
      menu: menu,
      on_click: Some(Callback::new(move |()| timer.show())),
    }
    TaskbarTask { progress: timer.progress() }
    Badge { count: (unseen_count > 0).then_some(unseen_count) }
    { shown }
  }
}

/// The window's content.
#[component]
fn Main(
  commands: Commands,
  timer_left: Signal<u32>,
  running: Signal<Option<Task>>,
) -> View {
  let status = if running.get().is_some() {
    seconds_left(timer_left.get())
  } else {
    "The timer is stopped.".to_string()
  };
  Element::new(ElementKind::Box)
    .style(Style {
      padding: Edges::all(16.0),
      ..Style::default()
    })
    .children([ui! {
      Column {
        gap: 10.0,
        Text { value: status }
        Row {
          gap: 8.0,
          CommandButton { commands: commands, id: "start" }
          CommandButton { commands: commands, id: "stop" }
          CommandButton { commands: commands, id: "quit" }
        }
        Text { value: "Close this window and the timer runs on from its tray icon." }
      }
    }])
    .into()
}

fn main() -> ExitCode {
  if std::env::args().any(|a| a == "--self-test") {
    return self_test::run();
  }
  let app = ui! { App { length: 10, tick: Duration::from_secs(1) } };
  match dovetail::run_windows(app) {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("tray: {e}");
      ExitCode::FAILURE
    },
  }
}
