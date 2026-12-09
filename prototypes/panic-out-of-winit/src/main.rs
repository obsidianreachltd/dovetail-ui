//! M29 prototype: does a panic in the application's code come out of
//! winit's event loop, on each system, so that a `catch_unwind` round
//! `run_app` can save the user's work (D0045)?
//!
//! Each case opens a window and panics in one kind of callback:
//!
//! - `resumed`: while the application starts;
//! - `redraw`: in `RedrawRequested`, after the window is drawn once;
//! - `resize`: in `Resized`, after the program asks for a new size;
//! - `timer`: when a `WaitUntil` time is reached;
//! - `user`: in `user_event`, sent from another thread;
//! - `key` and `click`: on a key press or a click, for a person to try;
//! - `quiet`: no panic; the window closes before it is drawn.
//!
//! The panic happens while a thread-local `RefCell` is borrowed, as it
//! would be in Dovetail's reactive code. A panic hook keeps the message,
//! where it happened, the thread and the backtrace, as D0045's hook would.
//!
//! After `run_app` the program checks that the panic came out, that the
//! hook ran first and saw a backtrace, that the `RefCell` is free again,
//! that the application's state can be read, and that a file can be
//! written. It prints a `caught:` line and ends with exit code 101. If the
//! system aborts instead, there is no `caught:` line.
//!
//! Without `--drop`, the program ends at once after a caught panic, as
//! D0045 says. With it, it drops the GPU, the window and the rest one at
//! a time first, saying which, to show what dropping does after a panic.
//!
//! With `--guarded`, each handler method catches its own panic and ends
//! the loop, as D0045 now says the desktop does. Without, only a
//! `catch_unwind` round `run_app` catches it.
//!
//! `--check` runs each case without a person, each in a copy of the
//! program, and prints what each did. `--case <name>` runs one.
//!
//! Throw-away code: it answers step 1 of the M29 plan.

use std::cell::RefCell;
use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::{Command, ExitCode, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dovetail_render::{Color, Gpu, PhysicalSize, WindowSurface};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, StartCause, WindowEvent};
use winit::event_loop::{
  ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy, OwnedDisplayHandle,
};
use winit::window::{Window, WindowId};

/// The cases `--check` runs. `key` and `click` need a person.
const AUTOMATIC: [&str; 5] = [
  "resumed", "redraw", "resize", "timer", "user",
];
/// `quiet` does not panic: its window closes before it is drawn.
const ALL: [&str; 8] = [
  "resumed", "redraw", "resize", "timer", "user", "key", "click", "quiet",
];

/// The size the `resize` case asks for, which no system opens with.
const NEW_SIZE: (u32, u32) = (643, 367);

thread_local! {
  /// Stands in for Dovetail's reactive state, borrowed while the
  /// application's code runs.
  static STATE: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// What the panic hook saw.
#[derive(Debug, Default)]
struct Seen {
  message: String,
  location: String,
  thread: String,
  backtrace_lines: usize,
  backtrace_time: Duration,
  at: Option<Instant>,
}

static HOOK: Mutex<Option<Seen>> = Mutex::new(None);

struct App {
  case: &'static str,
  display: OwnedDisplayHandle,
  proxy: EventLoopProxy<()>,
  window: Option<Arc<Window>>,
  gpu: Option<(Gpu, WindowSurface)>,
  /// Every callback the loop made, to read back after the panic.
  events: Vec<&'static str>,
  drawn: bool,
  /// When the `timer` case panics.
  due: Option<Instant>,
}

impl App {
  /// Panics while `STATE` is borrowed.
  fn fail(
    &mut self,
    place: &'static str,
  ) -> ! {
    self.events.push(place);
    STATE.with_borrow_mut(|state| {
      state.push(format!("panicking in {place}"));
      panic!("the {place} case panics on purpose");
    })
  }

  fn draw(&mut self) {
    if let Some((gpu, surface)) = &mut self.gpu {
      let _ = surface.draw_clear(gpu, Color::hex(0x2060c0));
    }
    self.drawn = true;
  }
}

impl ApplicationHandler for App {
  fn resumed(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    self.events.push("resumed");
    if self.window.is_some() {
      return;
    }
    let window = Arc::new(
      event_loop
        .create_window(
          Window::default_attributes()
            .with_title(format!("Panic: {}", self.case))
            .with_inner_size(LogicalSize::new(480.0, 320.0)),
        )
        .expect("a window opens"),
    );
    let size = window.inner_size();
    // Drawn so that the window is shown on Wayland. With no GPU the
    // other cases still run.
    match Gpu::with_window(
      Box::new(self.display.clone()),
      Arc::clone(&window),
      PhysicalSize { width: size.width, height: size.height },
    ) {
      Ok(pair) => self.gpu = Some(pair),
      Err(e) => println!("note: no GPU ({e:?}); the window is not drawn"),
    }
    window.request_redraw();
    self.window = Some(window);
    match self.case {
      "resumed" => self.fail("resumed"),
      // No panic: the window closes before it is drawn.
      "quiet" => event_loop.exit(),
      "timer" => self.due = Some(Instant::now() + Duration::from_millis(300)),
      "user" => {
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
          std::thread::sleep(Duration::from_millis(300));
          let _ = proxy.send_event(());
        });
      },
      _ => {},
    }
  }

  fn new_events(
    &mut self,
    _: &ActiveEventLoop,
    cause: StartCause,
  ) {
    // Checked on every wake, as the desktop runs its timers: other events
    // can wake the loop first, so `ResumeTimeReached` alone is not enough.
    if let Some(due) = self.due
      && Instant::now() >= due
    {
      self.events.push(match cause {
        StartCause::ResumeTimeReached { .. } => "woken by the time",
        _ => "woken by an event",
      });
      self.fail("timer");
    }
  }

  fn about_to_wait(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    if let Some(due) = self.due {
      event_loop.set_control_flow(ControlFlow::WaitUntil(due));
    }
  }

  fn user_event(
    &mut self,
    _: &ActiveEventLoop,
    (): (),
  ) {
    if self.case == "user" {
      self.fail("user");
    }
  }

  fn window_event(
    &mut self,
    event_loop: &ActiveEventLoop,
    _: WindowId,
    event: WindowEvent,
  ) {
    match event {
      WindowEvent::RedrawRequested => {
        let first = !self.drawn;
        self.draw();
        if self.case == "redraw" {
          if first {
            // Panic in the next one, after the window has been shown.
            if let Some(w) = &self.window {
              w.request_redraw();
            }
          } else {
            self.fail("redraw");
          }
        }
        if self.case == "resize"
          && first
          && let Some(w) = &self.window
        {
          let _ = w.request_inner_size(winit::dpi::PhysicalSize::new(
            NEW_SIZE.0, NEW_SIZE.1,
          ));
        }
      },
      WindowEvent::Resized(size) => {
        if let Some((gpu, surface)) = &mut self.gpu {
          surface.resize(
            gpu,
            PhysicalSize { width: size.width, height: size.height },
          );
        }
        if self.case == "resize" && (size.width, size.height) == NEW_SIZE {
          self.fail("resize");
        }
      },
      WindowEvent::KeyboardInput { event, .. }
        if self.case == "key" && event.state == ElementState::Pressed =>
      {
        self.fail("key");
      },
      WindowEvent::MouseInput { state: ElementState::Pressed, .. }
        if self.case == "click" =>
      {
        self.fail("click");
      },
      WindowEvent::CloseRequested => event_loop.exit(),
      _ => {},
    }
  }
}

/// Wraps the application's handler, as D0045's desktop would: each
/// method runs inside `catch_unwind`. A panic is kept, the loop is told to
/// exit, and nothing more is run. The panic is dealt with once `run_app`
/// returns, so it never depends on winit to carry it out of the loop.
struct Guarded<'a> {
  app: &'a mut App,
  panic: Option<Box<dyn std::any::Any + Send>>,
}

impl Guarded<'_> {
  fn guard(
    &mut self,
    event_loop: &ActiveEventLoop,
    f: impl FnOnce(&mut App),
  ) {
    if self.panic.is_some() {
      return;
    }
    if let Err(payload) = catch_unwind(AssertUnwindSafe(|| f(self.app))) {
      self.panic = Some(payload);
      event_loop.exit();
    }
  }
}

impl ApplicationHandler for Guarded<'_> {
  fn resumed(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    self.guard(event_loop, |app| app.resumed(event_loop));
  }

  fn new_events(
    &mut self,
    event_loop: &ActiveEventLoop,
    cause: StartCause,
  ) {
    self.guard(event_loop, |app| app.new_events(event_loop, cause));
  }

  fn about_to_wait(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    self.guard(event_loop, |app| app.about_to_wait(event_loop));
  }

  fn user_event(
    &mut self,
    event_loop: &ActiveEventLoop,
    (): (),
  ) {
    self.guard(event_loop, |app| app.user_event(event_loop, ()));
  }

  fn window_event(
    &mut self,
    event_loop: &ActiveEventLoop,
    id: WindowId,
    event: WindowEvent,
  ) {
    self.guard(event_loop, |app| app.window_event(event_loop, id, event));
  }
}

/// Drops the GPU, the window and the rest one at a time, saying which.
fn drop_all(mut app: App) {
  println!("dropping: the GPU");
  drop(app.gpu.take());
  println!("dropping: the window");
  drop(app.window.take());
  println!("dropping: the rest");
  drop(app);
  println!("dropped: all");
}

/// Keeps what the panic hook sees, as D0045's hook would, and calls the
/// hook that was there before.
fn install_hook() {
  let earlier = std::panic::take_hook();
  std::panic::set_hook(Box::new(move |info| {
    let started = Instant::now();
    let backtrace = std::backtrace::Backtrace::force_capture().to_string();
    let seen = Seen {
      message: info
        .payload()
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_default(),
      location: info
        .location()
        .map(|l| l.to_string())
        .unwrap_or_default(),
      thread: std::thread::current()
        .name()
        .unwrap_or("?")
        .to_owned(),
      backtrace_lines: backtrace.lines().count(),
      backtrace_time: started.elapsed(),
      at: Some(Instant::now()),
    };
    println!(
      "hook: {:?} at {} on thread {:?}, {} backtrace lines in {:.0?}",
      seen.message,
      seen.location,
      seen.thread,
      seen.backtrace_lines,
      seen.backtrace_time
    );
    if let Ok(mut hook) = HOOK.lock() {
      *hook = Some(seen);
    }
    earlier(info);
  }));
}

/// Runs one case in this process, and returns its exit code.
///
/// With `guarded`, each handler method catches its own panic and ends the
/// loop. Without, only a `catch_unwind` round `run_app` catches it, and
/// winit must carry the panic out of its loop.
///
/// With `drop`, everything is dropped before it returns. Without, a caught
/// panic ends the program at once with `process::exit`, as D0045's desktop
/// would.
fn run_case(
  case: &'static str,
  guarded: bool,
  drop: bool,
) -> ExitCode {
  install_hook();
  let event_loop = EventLoop::<()>::with_user_event()
    .build()
    .expect("an event loop starts");
  let mut app = App {
    case,
    display: event_loop.owned_display_handle(),
    proxy: event_loop.create_proxy(),
    window: None,
    gpu: None,
    events: Vec::new(),
    drawn: false,
    due: None,
  };
  let started = Instant::now();
  let result = if guarded {
    let mut guard = Guarded { app: &mut app, panic: None };
    match event_loop.run_app(&mut guard) {
      Ok(()) | Err(_) if guard.panic.is_some() => Err(guard.panic.take()),
      other => Ok(other),
    }
  } else {
    catch_unwind(AssertUnwindSafe(|| event_loop.run_app(&mut app)))
      .map_err(Some)
  };
  let caught_at = Instant::now();
  match result {
    Ok(Ok(())) => {
      println!("returned: the loop ended without a panic");
      if drop {
        drop_all(app);
      }
      ExitCode::from(if case == "quiet" { 0 } else { 1 })
    },
    Ok(Err(e)) => {
      println!("returned: the loop ended with an error: {e}");
      ExitCode::from(1)
    },
    Err(_) => {
      let state = STATE.with(|s| match s.try_borrow_mut() {
        Ok(state) => format!("free, holding {:?}", *state),
        Err(_) => "still borrowed".to_owned(),
      });
      let hook = HOOK
        .lock()
        .ok()
        .and_then(|mut h| h.take())
        .unwrap_or_default();
      let hook_first = hook.at.is_some_and(|at| at <= caught_at);
      let file = std::env::temp_dir().join(format!(
        "dovetail-panic-prototype-{}.txt",
        std::process::id()
      ));
      let wrote = std::fs::write(&file, "rescued\n").is_ok();
      let _ = std::fs::remove_file(&file);
      let window = app
        .window
        .as_ref()
        .map(|w| format!("{:?}", w.inner_size()));
      println!(
        "caught: case={case} guarded={guarded} after={:.0?} \
         hook_first={hook_first} hook_thread={:?} backtrace_lines={} \
         state={state} app_events={:?} window={window:?} \
         file_written={wrote}",
        caught_at - started,
        hook.thread,
        hook.backtrace_lines,
        app.events,
      );
      if drop {
        drop_all(app);
        return ExitCode::from(101);
      }
      let _ = std::io::Write::flush(&mut std::io::stdout());
      std::process::exit(101)
    },
  }
}

/// Runs this program again with `args`, and returns how it ended, if it
/// ended within `secs` seconds, and what it printed.
fn run_copy(
  args: &[&str],
  secs: u64,
) -> (Option<std::process::ExitStatus>, String) {
  let exe = std::env::current_exe().expect("the program's path");
  let mut child = Command::new(&exe)
    .args(args)
    .env("RUST_BACKTRACE", "0")
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .expect("a copy starts");
  let deadline = Instant::now() + Duration::from_secs(secs);
  let status = loop {
    if let Some(status) = child
      .try_wait()
      .expect("the copy can be waited on")
    {
      break Some(status);
    }
    if Instant::now() > deadline {
      let _ = child.kill();
      let _ = child.wait();
      break None;
    }
    std::thread::sleep(Duration::from_millis(50));
  };
  let mut out = String::new();
  let mut err = String::new();
  if let Some(mut o) = child.stdout.take() {
    let _ = o.read_to_string(&mut out);
  }
  if let Some(mut e) = child.stderr.take() {
    let _ = e.read_to_string(&mut err);
  }
  for line in err.lines() {
    out.push_str(line);
    out.push('\n');
  }
  (status, out)
}

fn status_text(status: Option<std::process::ExitStatus>) -> String {
  status.map_or("none (timed out)".to_owned(), |s| format!("{s}"))
}

/// Whether a copy caught its panic as it should: exit code 101, the hook
/// first, with a backtrace, the state free and a file written.
fn caught_well(
  status: Option<std::process::ExitStatus>,
  out: &str,
) -> bool {
  status.is_some_and(|s| s.code() == Some(101))
    && out.lines().any(|l| {
      l.starts_with("caught:")
        && l.contains("hook_first=true")
        && l.contains("state=free")
        && l.contains("file_written=true")
        && !l.contains("backtrace_lines=0 ")
    })
}

/// Runs each automatic case in a copy of this program, three ways:
///
/// - guarded, as D0045's desktop would, which must pass;
/// - with only a `catch_unwind` round `run_app`, to show what winit does;
/// - guarded and dropping everything after, with `quiet` too, to show what
///   dropping the GPU and the window does.
fn check() -> ExitCode {
  let mut all_good = true;
  println!("Guarded, as D0045's desktop would catch a panic:");
  for case in AUTOMATIC {
    let (status, out) = run_copy(&["--case", case, "--guarded"], 30);
    let good = caught_well(status, &out);
    all_good &= good;
    println!(
      "{} {case}: exit {}",
      if good { "PASS" } else { "FAIL" },
      status_text(status)
    );
    for line in out.lines().filter(|l| l.starts_with("caught:")) {
      println!("    {line}");
    }
  }
  println!("Only round run_app, relying on winit (not a pass or fail):");
  for case in AUTOMATIC {
    let (status, out) = run_copy(&["--case", case], 10);
    let after = out
      .lines()
      .find(|l| l.starts_with("caught:"))
      .and_then(|l| l.split(' ').find(|w| w.starts_with("after=")))
      .unwrap_or("not caught");
    println!(
      "    {case}: {}, exit {}, {after}",
      if caught_well(status, &out) {
        "caught"
      } else {
        "NOT caught"
      },
      status_text(status)
    );
  }
  println!("Dropping everything after the loop ends (not a pass or fail):");
  for case in AUTOMATIC.iter().chain(&["quiet"]) {
    let (status, out) = run_copy(&["--case", case, "--guarded", "--drop"], 30);
    let last = out
      .lines()
      .rfind(|l| l.starts_with("dropp"))
      .unwrap_or("nothing dropped");
    println!("    {case}: exit {}, last: {last}", status_text(status));
  }
  if all_good {
    println!("PASS  every guarded case caught its panic and could save work");
    ExitCode::SUCCESS
  } else {
    ExitCode::FAILURE
  }
}

fn main() -> ExitCode {
  let args: Vec<String> = std::env::args().skip(1).collect();
  let args: Vec<&str> = args.iter().map(String::as_str).collect();
  match args[..] {
    ["--check"] => check(),
    ["--case", name, ref flags @ ..]
      if flags
        .iter()
        .all(|f| ["--guarded", "--drop"].contains(f)) =>
    {
      match ALL.iter().find(|c| **c == name) {
        Some(case) => run_case(
          case,
          flags.contains(&"--guarded"),
          flags.contains(&"--drop"),
        ),
        None => {
          eprintln!("no case {name}; the cases are {ALL:?}");
          ExitCode::from(2)
        },
      }
    },
    _ => {
      eprintln!(
        "use --check, or --case with one of {ALL:?}, and --guarded or --drop"
      );
      ExitCode::from(2)
    },
  }
}
