//! M23 prototype: a tray icon with a menu, notifications, and progress and
//! a badge on the taskbar or dock icon, on each system (D0033).
//!
//! The application runs from its tray icon. Its menu:
//!
//! - **Show window** opens the window again, as a click on the icon does;
//! - **Notify** shows a notification with two buttons: a toast on
//!   Windows, the notification centre on macOS (from a bundle only), and
//!   `org.freedesktop.Notifications` on Linux;
//! - **Balloon** shows the tray icon's balloon (Windows);
//! - **Progress** moves the taskbar's progress on a step, through its
//!   states;
//! - **Badge** shows or hides a count;
//! - **Attention** asks for attention;
//! - **Quit** ends it.
//!
//! Closing the window leaves it running from the tray icon. Every event is
//! logged to stderr.
//!
//! `--check` runs without a person: it shows each in turn, checks what the
//! system answers, closes the window and opens it again from the menu's
//! command, and ends. `--slow` does the same with eight seconds between
//! the toast, the balloon and the rest, so each can be seen, and keeps
//! running from the tray icon until Quit. `--activator` registers a class
//! Windows calls when a toast is clicked, as the application id's
//! `CustomActivator`: with it, Windows showed no toasts at all, so it is
//! left out, and its name taken away, unless asked for. `--shortcut`
//! names the class on a Start menu shortcut to this program instead, as
//! Microsoft's documentation asks of unpackaged programs.
//!
//! The check cannot click a notification or the tray icon: those are
//! checks by hand.
//!
//! Throw-away code. Its `unsafe` lives in `dovetail-desktop`'s platform
//! modules (D0013), behind `dovetail_desktop::prototype_shell`. Linux's
//! parts use the D-Bus client in `dbus.rs`, which needs no `unsafe`.

mod dbus;
#[cfg(all(unix, not(target_os = "macos")))]
mod linux;

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dovetail_desktop::prototype_shell::{
  self as shell, Activation, MenuEntry, Notifier, Picture, ShellEvent, Taskbar,
  TaskbarProgress, TrayIcon,
};
use dovetail_render::{Color, FrameOutcome, Gpu, PhysicalSize, WindowSurface};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{
  ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy, OwnedDisplayHandle,
};
use winit::window::{UserAttentionType, Window, WindowAttributes, WindowId};

const BLUE: Color = Color::hex(0x1e66f5);

const SHOW: u32 = 1;
const NOTIFY: u32 = 2;
const BALLOON: u32 = 3;
const PROGRESS: u32 = 4;
const BADGE: u32 = 5;
const ATTENTION: u32 = 6;
const QUIT: u32 = 9;

/// Events from other threads.
#[derive(Debug)]
enum UserEvent {
  /// A notification, or one of its buttons, was clicked.
  Clicked(String),
  #[cfg(all(unix, not(target_os = "macos")))]
  Linux(linux::LinuxEvent),
}

/// A filled circle, `size` pixels across, in straight RGBA.
fn circle(
  size: u32,
  rgb: [u8; 3],
) -> Vec<u8> {
  let r = size as f32 / 2.0;
  let mut pixels = Vec::new();
  for y in 0..size {
    for x in 0..size {
      let d =
        ((x as f32 + 0.5 - r).powi(2) + (y as f32 + 0.5 - r).powi(2)).sqrt();
      let a = (r - d).clamp(0.0, 1.0);
      pixels.extend([
        rgb[0],
        rgb[1],
        rgb[2],
        (a * 255.0) as u8,
      ]);
    }
  }
  pixels
}

fn menu() -> Vec<MenuEntry> {
  let item =
    |id, text: &str| MenuEntry::Item { id, text: text.into(), enabled: true };
  vec![
    item(SHOW, "Show window"),
    MenuEntry::Separator,
    item(NOTIFY, "Notify"),
    MenuEntry::Item {
      id: BALLOON,
      text: "Balloon".into(),
      enabled: cfg!(windows),
    },
    item(PROGRESS, "Progress"),
    item(BADGE, "Badge"),
    item(ATTENTION, "Attention"),
    MenuEntry::Separator,
    item(QUIT, "Quit"),
  ]
}

/// One step of `--check`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
  Start,
  /// The toast is shown; the balloon comes next.
  Toasted,
  /// The balloon is shown; progress and the badge come next.
  Ballooned,
  Shown,
  Close,
  Reopen,
  Done,
}

struct App {
  start: Instant,
  check: bool,
  /// How a clicked toast reaches the application (Windows).
  activation: Activation,
  /// How long `--check` waits between the toast, the balloon and the
  /// rest: none, or eight seconds with `--slow`.
  pause: Duration,
  display: OwnedDisplayHandle,
  gpu: Option<Gpu>,
  window: Option<(Arc<Window>, WindowSurface)>,
  /// Shell events, queued by its callback and handled after.
  shell_events: Rc<RefCell<Vec<ShellEvent>>>,
  tray: Option<TrayIcon>,
  notifier: Option<Notifier>,
  taskbar: Option<Taskbar>,
  #[cfg(all(unix, not(target_os = "macos")))]
  bus: Option<linux::Bus>,
  proxy: Arc<Mutex<EventLoopProxy<UserEvent>>>,
  progress: usize,
  badge: bool,
  step: Step,
  step_at: Instant,
  failures: Vec<String>,
  findings: Vec<String>,
  started: bool,
  /// The ids the Linux notification server gave.
  #[cfg(all(unix, not(target_os = "macos")))]
  shown_ids: Vec<u32>,
}

/// The file the log is also written to.
fn log_file() -> std::path::PathBuf {
  std::env::temp_dir().join("dovetail-notify-tray.log")
}

impl App {
  fn log(
    &self,
    text: &str,
  ) {
    let line = format!("{:>8.3} {text}", self.start.elapsed().as_secs_f64());
    eprintln!("{line}");
    // Also kept in a file, for a copy started from its package, whose
    // standard error goes nowhere a person can see.
    use std::io::Write as _;
    if let Ok(mut f) = std::fs::OpenOptions::new()
      .create(true)
      .append(true)
      .open(log_file())
    {
      let _ = writeln!(f, "[{}] {line}", std::process::id());
    }
  }

  fn fail(
    &mut self,
    text: String,
  ) {
    self.log(&format!("FAILED: {text}"));
    self.failures.push(text);
  }

  /// Something the system did that the report should say, not a failure.
  fn finding(
    &mut self,
    text: String,
  ) {
    self.log(&format!("finding: {text}"));
    self.findings.push(text);
  }

  fn open_window(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    if let Some((w, _)) = &self.window {
      w.focus_window();
      return;
    }
    let attributes = WindowAttributes::default()
      .with_title("Tray prototype: close me, I keep running")
      .with_inner_size(LogicalSize::new(420.0, 240.0));
    let window = match event_loop.create_window(attributes) {
      Ok(w) => Arc::new(w),
      Err(e) => return self.fail(format!("could not open a window: {e}")),
    };
    let size = window.inner_size();
    let size = PhysicalSize { width: size.width, height: size.height };
    let surface = match &self.gpu {
      Some(gpu) => WindowSurface::new(gpu, Arc::clone(&window), size)
        .map_err(|e| format!("could not make a surface: {e:?}")),
      None => Gpu::with_window(
        Box::new(self.display.clone()),
        Arc::clone(&window),
        size,
      )
      .map(|(gpu, surface)| {
        self.gpu = Some(gpu);
        surface
      })
      .map_err(|e| format!("could not set up the GPU: {e:?}")),
    };
    match surface {
      Ok(surface) => {
        window.request_redraw();
        self.window = Some((window, surface));
        self.log("the window is open");
      },
      Err(e) => self.fail(e),
    }
  }

  fn add_tray(
    &mut self,
    adding: bool,
  ) {
    let pixels = circle(32, [0x1e, 0x66, 0xf5]);
    match shell::set_tray(
      Picture { width: 32, height: 32, rgba: &pixels },
      "Dovetail tray prototype",
      adding,
    ) {
      Ok(t) => {
        self.tray = Some(t);
        shell::set_menu(menu());
        self.log("the tray icon shows");
      },
      Err(e) if cfg!(any(windows, target_os = "macos")) => {
        self.fail(format!("the tray icon: {e}"))
      },
      Err(_) => {},
    }
  }

  fn notify(&mut self) {
    let proxy = Arc::clone(&self.proxy);
    let on_click: Arc<dyn Fn(String) + Send + Sync> =
      Arc::new(move |what: String| {
        if let Ok(p) = proxy.lock() {
          let _ = p.send_event(UserEvent::Clicked(what));
        }
      });
    let buttons = [("snooze", "Snooze"), ("stop", "Stop")];
    if let Some(n) = &mut self.notifier {
      match n.show(
        "Timer done",
        "The timer ended. What next?",
        &buttons,
        on_click,
      ) {
        Ok(()) => self.log("the notification was shown"),
        Err(e) => self.fail(format!("showing a notification: {e}")),
      }
      return;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(bus) = &self.bus {
      if let Err(e) =
        bus.notify("Timer done", "The timer ended. What next?", &buttons)
      {
        self.fail(format!("Notify: {e}"));
      }
      return;
    }
    let _ = on_click;
    self.finding("no notifications here".into());
  }

  fn set_progress(
    &mut self,
    progress: TaskbarProgress,
  ) {
    let Some((window, _)) = &self.window else {
      return;
    };
    let window = Arc::clone(window);
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(bus) = &self.bus {
      let p = match progress {
        TaskbarProgress::None | TaskbarProgress::Unknown => None,
        TaskbarProgress::Normal(f)
        | TaskbarProgress::Paused(f)
        | TaskbarProgress::Failed(f) => Some(f64::from(f)),
      };
      if let Err(e) = bus.launcher(p, self.badge.then_some(3), false) {
        self.fail(format!("LauncherEntry: {e}"));
      }
      return;
    }
    match self
      .taskbar
      .as_ref()
      .map(|t| t.progress(&window, progress))
    {
      Some(Ok(())) => self.log(&format!("progress {progress:?}")),
      Some(Err(e)) if cfg!(windows) => {
        self.fail(format!("progress {progress:?}: {e}"))
      },
      Some(Err(e)) => self.finding(format!("progress: {e}")),
      None => {},
    }
  }

  fn set_badge(
    &mut self,
    on: bool,
  ) {
    self.badge = on;
    let Some((window, _)) = &self.window else {
      return;
    };
    let window = Arc::clone(window);
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(bus) = &self.bus {
      if let Err(e) = bus.launcher(None, on.then_some(3), false) {
        self.fail(format!("LauncherEntry: {e}"));
      }
      return;
    }
    let dot = circle(16, [0xd2, 0x0f, 0x39]);
    let picture = Picture { width: 16, height: 16, rgba: &dot };
    match self
      .taskbar
      .as_ref()
      .map(|t| t.badge(&window, on.then_some(3), picture))
    {
      Some(Ok(())) => {
        self.log(&format!("badge {}", if on { "3" } else { "off" }))
      },
      Some(Err(e)) => self.fail(format!("badge: {e}")),
      None => {},
    }
  }

  fn choose(
    &mut self,
    id: u32,
    event_loop: &ActiveEventLoop,
  ) {
    self.log(&format!("menu: {id}"));
    match id {
      SHOW => self.open_window(event_loop),
      NOTIFY => self.notify(),
      BALLOON => {
        if !shell::balloon("Timer done", "The timer ended.") {
          self.fail("the balloon was refused".into());
        }
      },
      PROGRESS => {
        self.progress = (self.progress + 1) % 6;
        let p = [
          TaskbarProgress::Normal(0.3),
          TaskbarProgress::Normal(0.6),
          TaskbarProgress::Paused(0.6),
          TaskbarProgress::Failed(0.6),
          TaskbarProgress::Unknown,
          TaskbarProgress::None,
        ][self.progress];
        self.set_progress(p);
      },
      BADGE => {
        let on = !self.badge;
        self.set_badge(on);
      },
      ATTENTION => {
        if let Some((w, _)) = &self.window {
          w.request_user_attention(Some(UserAttentionType::Informational));
        }
      },
      QUIT => event_loop.exit(),
      _ => {},
    }
  }

  fn handle_shell_events(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    let events = std::mem::take(&mut *self.shell_events.borrow_mut());
    for e in events {
      self.log(&format!("shell: {e:?}"));
      match e {
        ShellEvent::TrayClicked | ShellEvent::BalloonClicked => {
          self.open_window(event_loop)
        },
        ShellEvent::MenuChosen(id) => self.choose(id, event_loop),
        ShellEvent::TaskbarRestarted => self.add_tray(true),
        ShellEvent::MenuOpened => {},
      }
    }
  }

  /// The automatic check, a step at a time.
  fn step_check(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    let since = self.step_at.elapsed();
    let next = |app: &mut App, step| {
      app.step = step;
      app.step_at = Instant::now();
    };
    match self.step {
      Step::Start if since >= Duration::from_millis(800) => {
        if cfg!(windows) {
          match shell::tray_rect() {
            Some(r) => self.log(&format!("the tray icon is at {r:?}")),
            None => self.finding(
              "the tray icon has no place: it is in the overflow".into(),
            ),
          }
          self.log(&format!(
            "notification state: {:?} (5: notifications are shown)",
            shell::notification_state()
          ));
        }
        if let Some(a) = self.notifier.as_ref().map(Notifier::allowed) {
          self.log(&format!("notifications allowed: {a:?}"));
        }
        if let Some(a) = self
          .notifier
          .as_ref()
          .and_then(Notifier::has_activator)
        {
          self.log(&format!("toast activator registered: {a}"));
        }
        self.notify();
        next(self, Step::Toasted);
      },
      Step::Toasted if since >= self.pause => {
        if cfg!(windows) {
          self.choose(BALLOON, event_loop);
        }
        next(self, Step::Ballooned);
      },
      Step::Ballooned if since >= self.pause => {
        for p in [
          TaskbarProgress::Normal(0.3),
          TaskbarProgress::Paused(0.5),
          TaskbarProgress::Failed(0.7),
          TaskbarProgress::Unknown,
          TaskbarProgress::Normal(0.9),
        ] {
          self.set_progress(p);
        }
        self.set_badge(true);
        self.choose(ATTENTION, event_loop);
        next(self, Step::Shown);
      },
      Step::Shown if since >= Duration::from_millis(1500).max(self.pause) => {
        #[cfg(all(unix, not(target_os = "macos")))]
        if self.bus.is_some() && self.shown_ids.is_empty() {
          self.fail("the notification server gave no id".into());
        }
        self.set_progress(TaskbarProgress::None);
        self.set_badge(false);
        // Closing the window leaves the application running.
        self.window = None;
        self.log("the window is closed");
        next(self, Step::Close);
      },
      Step::Close if since >= Duration::from_millis(500) => {
        if self.tray.is_none() && cfg!(any(windows, target_os = "macos")) {
          self.fail("no tray icon to keep running from".into());
        }
        // As the tray icon's menu would.
        self.choose(SHOW, event_loop);
        next(self, Step::Reopen);
      },
      Step::Reopen if since >= Duration::from_millis(500) => {
        if self.window.is_none() {
          self.fail("the window did not open again".into());
        }
        next(self, Step::Done);
      },
      Step::Done if self.pause.is_zero() => event_loop.exit(),
      // With --slow, it keeps running from the tray icon until Quit.
      Step::Done => {
        self.log("done: choose Quit from the tray icon's menu to end");
        self.check = false;
      },
      _ => {},
    }
  }
}

impl ApplicationHandler<UserEvent> for App {
  fn resumed(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    if self.started {
      return;
    }
    self.started = true;
    self.open_window(event_loop);
    let events = Rc::clone(&self.shell_events);
    match shell::start(move |e| events.borrow_mut().push(e)) {
      Ok(()) => self.add_tray(true),
      Err(e) if cfg!(any(windows, target_os = "macos")) => {
        self.fail(format!("the shell: {e}"))
      },
      Err(_) => {},
    }
    match Notifier::new(
      "Dovetail.Prototype.NotifyTray",
      "Dovetail tray prototype",
      self.activation,
    ) {
      Ok(n) => {
        self.log("notifications are set up");
        self.notifier = Some(n);
      },
      Err(e) if cfg!(windows) => self.fail(format!("notifications: {e}")),
      Err(e) => self.finding(format!("notifications: {e}")),
    }
    match Taskbar::new() {
      Ok(t) => self.taskbar = Some(t),
      Err(e) => self.fail(format!("the taskbar: {e}")),
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
      let proxy = Arc::clone(&self.proxy);
      let icon = circle(32, [0x1e, 0x66, 0xf5]);
      match linux::start("Dovetail tray prototype", (32, 32, icon), move |e| {
        if let Ok(p) = proxy.lock() {
          let _ = p.send_event(UserEvent::Linux(e));
        }
      }) {
        Ok(bus) => self.bus = Some(bus),
        Err(e) => self.fail(format!("the session bus: {e}")),
      }
    }
    self.step_at = Instant::now();
  }

  fn user_event(
    &mut self,
    event_loop: &ActiveEventLoop,
    event: UserEvent,
  ) {
    self.log(&format!("{event:?}"));
    match event {
      UserEvent::Clicked(what) => {
        if what.starts_with("click") {
          self.open_window(event_loop);
        }
      },
      #[cfg(all(unix, not(target_os = "macos")))]
      UserEvent::Linux(e) => match e {
        linux::LinuxEvent::Shown(id) => self.shown_ids.push(id),
        linux::LinuxEvent::Clicked(_, key) if key == "default" => {
          self.open_window(event_loop)
        },
        linux::LinuxEvent::TrayActivated(..) => self.open_window(event_loop),
        _ => {},
      },
    }
  }

  fn window_event(
    &mut self,
    event_loop: &ActiveEventLoop,
    _: WindowId,
    event: WindowEvent,
  ) {
    match event {
      WindowEvent::CloseRequested => {
        self.window = None;
        let running =
          self.tray.is_some() || cfg!(all(unix, not(target_os = "macos")));
        if running {
          self.log("the window closed; still running from the tray icon");
        } else {
          event_loop.exit();
        }
      },
      WindowEvent::RedrawRequested => {
        if let (Some(gpu), Some((window, surface))) =
          (&self.gpu, &mut self.window)
          && surface.draw_clear(gpu, BLUE) == FrameOutcome::Retry
        {
          window.request_redraw();
        }
      },
      WindowEvent::Resized(size) => {
        if let (Some(gpu), Some((window, surface))) =
          (&self.gpu, &mut self.window)
        {
          surface.resize(
            gpu,
            PhysicalSize { width: size.width, height: size.height },
          );
          window.request_redraw();
        }
      },
      _ => {},
    }
  }

  fn about_to_wait(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    self.handle_shell_events(event_loop);
    if self.check {
      self.step_check(event_loop);
    }
    event_loop.set_control_flow(ControlFlow::WaitUntil(
      Instant::now() + Duration::from_millis(100),
    ));
  }

  fn exiting(
    &mut self,
    _: &ActiveEventLoop,
  ) {
    shell::stop();
  }
}

fn main() -> ExitCode {
  let (mut check, mut slow, mut activation) = (false, false, Activation::None);
  for arg in std::env::args().skip(1) {
    match arg.as_str() {
      "--check" => check = true,
      "--slow" => slow = true,
      "--activator" => activation = Activation::Registry,
      "--shortcut" => activation = Activation::Shortcut,
      other => {
        eprintln!(
          "unknown argument {other:?}. Use --check, --slow, --activator and --shortcut, or nothing"
        );
        return ExitCode::FAILURE;
      },
    }
  }
  // --slow is a check you can watch.
  check |= slow;
  let event_loop = match EventLoop::<UserEvent>::with_user_event().build() {
    Ok(l) => l,
    Err(e) => {
      eprintln!("could not make the event loop: {e}");
      return ExitCode::FAILURE;
    },
  };
  let mut app = App {
    start: Instant::now(),
    check,
    activation,
    pause: if slow {
      Duration::from_secs(8)
    } else {
      Duration::ZERO
    },
    display: event_loop.owned_display_handle(),
    gpu: None,
    window: None,
    shell_events: Rc::new(RefCell::new(Vec::new())),
    tray: None,
    notifier: None,
    taskbar: None,
    #[cfg(all(unix, not(target_os = "macos")))]
    bus: None,
    proxy: Arc::new(Mutex::new(event_loop.create_proxy())),
    progress: 0,
    badge: false,
    step: Step::Start,
    step_at: Instant::now(),
    failures: Vec::new(),
    findings: Vec::new(),
    started: false,
    #[cfg(all(unix, not(target_os = "macos")))]
    shown_ids: Vec::new(),
  };
  if let Err(e) = event_loop.run_app(&mut app) {
    eprintln!("the event loop failed: {e}");
    return ExitCode::FAILURE;
  }
  for f in &app.findings {
    eprintln!("finding: {f}");
  }
  if app.failures.is_empty() {
    if check {
      eprintln!("every check passed");
    }
    ExitCode::SUCCESS
  } else {
    for f in &app.failures {
      eprintln!("failed: {f}");
    }
    ExitCode::FAILURE
  }
}
