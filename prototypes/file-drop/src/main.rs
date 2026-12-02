//! M21 prototype: where is the pointer while files from the system are
//! dragged over a window, can files be dragged out, how does a second
//! copy hand its files to the first, and do macOS's open-file events
//! arrive (D0032)?
//!
//! winit 0.30.13 says when files come over a window, are let go on it, or
//! leave, but never where the pointer is. Two ways are tried, chosen with
//! `--target`:
//!
//! - `winit`: winit's file events, with the pointer read from the system
//!   on each one and 60 times a second while files are over the window.
//!   Works on Windows, macOS and X11. The drop cannot be refused.
//! - `own`: the system's own drag messages, which carry the point and let
//!   the window refuse a drop there. On Windows a drop target of our own
//!   replaces winit's; on macOS `draggingUpdated:` is added to winit's
//!   window delegate. Not on X11.
//!
//! The left half of the window takes files (green while they are over it)
//! and the right half refuses them (red). A drop flashes blue. Every event
//! is logged to stderr.
//!
//! Press and drag in the window to drag a file out to the file manager or
//! another program (Windows only for now), with the shell's loop or, with
//! `--drag ole`, OLE's.
//!
//! Start a second copy with files, and it sends them to the first and
//! ends. `--app NAME` names the copies, and `--no-window` makes a first
//! copy end at once with code 3, for checks.
//!
//! `--check` runs without a person: a second copy, a stale socket on Unix,
//! and on Windows a file dropped on each half of a window of each kind,
//! with the pointer moved there first. It stops if the window is not in
//! front before it moves the pointer.
//!
//! Throw-away code. Its `unsafe` lives in `dovetail-desktop`'s platform
//! modules (D0013), behind `dovetail_desktop::prototype_files`.

mod copies;

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dovetail_desktop::prototype_files::{
  self as files, DragLoop, DragOutEnd, SystemDrop,
};
use dovetail_render::{Color, FrameOutcome, Gpu, PhysicalSize, WindowSurface};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{
  ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy, OwnedDisplayHandle,
};
use winit::window::{Window, WindowAttributes, WindowId};

const GREY: Color = Color::hex(0x6c6f85);
const GREEN: Color = Color::hex(0x40a02b);
const RED: Color = Color::hex(0xd20f39);
const BLUE: Color = Color::hex(0x1e66f5);

/// How a window learns where dragged files are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
  /// winit's file events, and the pointer read from the system.
  Winit,
  /// The system's own drag messages.
  Own,
}

/// Files sent by later copies or by the system, waiting to be shown.
type Inbox = Arc<Mutex<Vec<(String, Vec<PathBuf>)>>>;

/// What one window saw.
#[derive(Default)]
struct Seen {
  /// Every drop event, with when.
  events: Vec<(Duration, String)>,
  /// Our drop target's events, as given.
  drops: Vec<SystemDrop>,
  /// winit's file events: hovered, dropped and cancelled files.
  hovered: Vec<PathBuf>,
  dropped: Vec<PathBuf>,
  cancelled: usize,
  /// The pointer read from the system when winit's drop came.
  pointer_at_drop: Option<(f64, f64)>,
  /// `CursorMoved` events while files were over the window.
  moves_while_hovered: usize,
  /// Files are over the window, and would be taken where they are.
  hover: Option<bool>,
  /// Where the pointer last was, read from the system while hovering.
  polled: Option<(f64, f64)>,
  /// Until when a drop shows.
  flash: Option<Instant>,
}

struct Win {
  window: Arc<Window>,
  surface: WindowSurface,
  target: Target,
  seen: Rc<RefCell<Seen>>,
  /// Keeps our drop target registered.
  _drop_target: Option<files::DropTarget>,
  /// Where the primary button went down, for dragging out.
  press: Option<PhysicalPosition<f64>>,
  pointer: PhysicalPosition<f64>,
}

/// One automatic drop: on which window, how far across it, and what came.
struct Probe {
  window: usize,
  across: f64,
  drag_loop: DragLoop,
  /// The button is held when the drag starts and let go during it, as in a
  /// real drag. Otherwise the files drop at once.
  held: bool,
  stage: Stage,
  at: Instant,
  point: (i32, i32),
  result: Option<Result<DragOutEnd, String>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
  Focus,
  Drop,
  /// The button is down; the drag starts next.
  Held,
  Settle,
}

struct App {
  start: Instant,
  display: OwnedDisplayHandle,
  gpu: Option<Gpu>,
  windows: HashMap<WindowId, Win>,
  order: Vec<WindowId>,
  targets: Vec<Target>,
  inbox: Inbox,
  file: PathBuf,
  check: bool,
  drag_loop: DragLoop,
  probes: Vec<Probe>,
  failures: Vec<String>,
  started: bool,
}

fn physical(size: winit::dpi::PhysicalSize<u32>) -> PhysicalSize {
  PhysicalSize { width: size.width, height: size.height }
}

fn log(
  start: Instant,
  text: &str,
) {
  let line = format!("{:>8.3} {text}", start.elapsed().as_secs_f64());
  eprintln!("{line}");
  // Also kept in a file, for a copy the Finder or Explorer started, whose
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

/// The file the log is also written to.
fn log_file() -> std::path::PathBuf {
  std::env::temp_dir().join("dovetail-file-drop.log")
}

/// Whether files at `point` would be taken: only on the left half.
fn takes(
  window: &Window,
  point: (f64, f64),
) -> bool {
  point.0 < f64::from(window.inner_size().width) / 2.0
}

impl App {
  fn note(
    &self,
    id: WindowId,
    text: String,
  ) {
    let Some(win) = self.windows.get(&id) else {
      return;
    };
    log(self.start, &format!("{:?}: {text}", win.target));
    win
      .seen
      .borrow_mut()
      .events
      .push((self.start.elapsed(), text));
  }

  fn open(
    &mut self,
    event_loop: &ActiveEventLoop,
    target: Target,
    place: LogicalPosition<f64>,
  ) -> Result<WindowId, String> {
    #[allow(unused_mut)]
    let mut attributes = WindowAttributes::default()
      .with_title(format!(
        "{target:?} drop target: the left half takes files, the right refuses"
      ))
      .with_inner_size(LogicalSize::new(400.0, 300.0))
      .with_position(place);
    #[cfg(windows)]
    if target == Target::Own {
      use winit::platform::windows::WindowAttributesExtWindows;
      attributes = attributes.with_drag_and_drop(false);
    }
    let window = Arc::new(
      event_loop
        .create_window(attributes)
        .map_err(|e| format!("could not open a window: {e}"))?,
    );
    let size = physical(window.inner_size());
    let surface = match &self.gpu {
      Some(gpu) => WindowSurface::new(gpu, Arc::clone(&window), size)
        .map_err(|e| format!("could not make a surface: {e:?}"))?,
      None => {
        let (gpu, surface) = Gpu::with_window(
          Box::new(self.display.clone()),
          Arc::clone(&window),
          size,
        )
        .map_err(|e| format!("could not set up the GPU: {e:?}"))?;
        self.gpu = Some(gpu);
        surface
      },
    };
    let seen = Rc::new(RefCell::new(Seen::default()));
    #[cfg_attr(target_os = "macos", allow(unused_mut))]
    let mut drop_target = None;
    if target == Target::Own {
      let (for_handler, seen_by) = (Arc::clone(&window), Rc::clone(&seen));
      let start = self.start;
      let handler = move |drop: SystemDrop| {
        let w = &for_handler;
        let mut seen = seen_by.borrow_mut();
        let answer = match &drop {
          SystemDrop::Enter { point, .. } | SystemDrop::Over { point } => {
            let t = takes(w, *point);
            seen.hover = Some(t);
            t
          },
          SystemDrop::Leave => {
            seen.hover = None;
            false
          },
          SystemDrop::Drop { point, .. } => {
            seen.hover = None;
            let t = takes(w, *point);
            if t {
              seen.flash = Some(Instant::now() + Duration::from_millis(400));
            }
            t
          },
        };
        // Moves come many times a second; log the others.
        if !matches!(drop, SystemDrop::Over { .. }) {
          let text = format!("own target: {drop:?} -> takes {answer}");
          log(start, &format!("Own: {text}"));
          seen.events.push((start.elapsed(), text));
        }
        seen.drops.push(drop);
        w.request_redraw();
        answer
      };
      #[cfg(target_os = "macos")]
      {
        if !files::track_drags(&window, handler) {
          return Err("could not track drags on this window".into());
        }
      }
      #[cfg(not(target_os = "macos"))]
      {
        drop_target = Some(files::register_drop_target(&window, handler)?);
      }
    }
    let id = window.id();
    window.request_redraw();
    self.windows.insert(
      id,
      Win {
        window,
        surface,
        target,
        seen,
        _drop_target: drop_target,
        press: None,
        pointer: PhysicalPosition::new(0.0, 0.0),
      },
    );
    self.order.push(id);
    Ok(id)
  }

  fn fail(
    &mut self,
    text: String,
  ) {
    log(self.start, &format!("FAILED: {text}"));
    self.failures.push(text);
  }

  /// Drags the prototype's file out of `id`'s window.
  fn drag_out(
    &self,
    id: WindowId,
    drag_loop: DragLoop,
  ) -> Result<DragOutEnd, String> {
    let window = Arc::clone(&self.windows[&id].window);
    // No borrow of the window's `Seen` is held here: our drop target is
    // called back while the drag runs.
    files::drag_out(&window, &[self.file.as_path()], drag_loop)
  }

  /// Takes files from the inbox and logs them.
  fn take_inbox(&mut self) {
    let arrived = std::mem::take(&mut *self.inbox.lock().expect("the inbox"));
    for (from, paths) in arrived {
      log(self.start, &format!("files from {from}: {paths:?}"));
      for w in self.windows.values() {
        w.seen.borrow_mut().flash =
          Some(Instant::now() + Duration::from_millis(400));
        w.window.request_redraw();
      }
    }
  }

  /// Runs the automatic drops, one stage at a time.
  fn step_check(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    let Some(probe) = self.probes.first() else {
      if self.check {
        event_loop.exit();
      }
      return;
    };
    let id = self.order[probe.window];
    let window = Arc::clone(&self.windows[&id].window);
    let since = probe.at.elapsed();
    match probe.stage {
      Stage::Focus => {
        window.focus_window();
        let p = &mut self.probes[0];
        p.stage = Stage::Drop;
        p.at = Instant::now();
      },
      Stage::Drop if since >= Duration::from_millis(500) => {
        // Moving the pointer is real input: only into our own window in
        // front, checked straight before.
        if !files::is_in_front(&window) {
          self.fail(
            "the window is not in front: stopped before moving the pointer"
              .into(),
          );
          self.probes.clear();
          return;
        }
        let size = window.inner_size();
        let point = (
          (f64::from(size.width) * self.probes[0].across) as i32,
          (size.height / 2) as i32,
        );
        *self.windows[&id].seen.borrow_mut() = Seen::default();
        if !files::move_pointer(&window, point) {
          self.fail("could not move the pointer".into());
        }
        let p = &mut self.probes[0];
        p.point = point;
        p.at = Instant::now();
        if p.held {
          p.stage = Stage::Held;
          // The press must reach the system before the drag starts, or
          // the drag sees no button and drops at once.
          if !files::press_primary(true) {
            self.fail("could not press the button".into());
          }
        } else {
          self.run_drag(id, false);
        }
      },
      // The drag starts from the press event, as an application's would.
      Stage::Held if since >= Duration::from_secs(2) => {
        files::press_primary(false);
        self.fail("the button press never reached the window".into());
        self.probes.remove(0);
      },
      Stage::Settle if since >= Duration::from_millis(300) => {
        let probe = self.probes.remove(0);
        self.judge(id, &probe);
      },
      _ => {},
    }
  }

  /// Runs the first probe's drag, letting go of a held button from another
  /// thread while the drag's loop runs on this one.
  fn run_drag(
    &mut self,
    id: WindowId,
    held: bool,
  ) {
    if held {
      std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(250));
        // Always let go, so the button is never left down.
        files::press_primary(false);
      });
    }
    let result = self.drag_out(id, self.probes[0].drag_loop);
    let p = &mut self.probes[0];
    p.result = Some(result);
    p.stage = Stage::Settle;
    p.at = Instant::now();
  }

  /// Checks what one automatic drop showed.
  fn judge(
    &mut self,
    id: WindowId,
    probe: &Probe,
  ) {
    let target = self.windows[&id].target;
    let seen = Rc::clone(&self.windows[&id].seen);
    let seen = seen.borrow();
    let left = probe.across < 0.5;
    let want = (f64::from(probe.point.0), f64::from(probe.point.1));
    let near = |p: (f64, f64)| {
      (p.0 - want.0).abs() <= 2.0 && (p.1 - want.1).abs() <= 2.0
    };
    let file = vec![self.file.clone()];
    let mut problems = Vec::new();
    log(
      self.start,
      &format!(
        "{target:?}, {} half, {:?} loop{}: drag out gave {:?}; {} drop events, winit hovered {:?}, dropped {:?}, cancelled {}, CursorMoved while hovered {}",
        if left { "left" } else { "right" },
        probe.drag_loop,
        if probe.held { ", held" } else { "" },
        probe.result,
        seen.drops.len(),
        seen.hovered,
        seen.dropped,
        seen.cancelled,
        seen.moves_while_hovered,
      ),
    );
    match target {
      Target::Own => {
        match seen.drops.first() {
          Some(SystemDrop::Enter { files, point }) => {
            if *files != file {
              problems.push(format!("entered with {files:?}"));
            }
            if !near(*point) {
              problems.push(format!("entered at {point:?}, not {want:?}"));
            }
          },
          other => problems.push(format!("first event {other:?}, not Enter")),
        }
        let dropped = seen.drops.iter().find_map(|d| match d {
          SystemDrop::Drop { files, point } => Some((files.clone(), *point)),
          _ => None,
        });
        match (left, &dropped, &probe.result) {
          (true, Some((files, point)), Some(Ok(DragOutEnd::Taken))) => {
            if *files != file || !near(*point) {
              problems.push(format!("dropped {files:?} at {point:?}"));
            }
          },
          (false, None, Some(Ok(end))) => {
            // Both loops report a drop the target refused as copied, let
            // go at once or held: a finding for the report, not a failure.
            if *end == DragOutEnd::Taken {
              log(self.start, "a refused drop was reported as taken");
            }
          },
          _ => problems.push(format!(
            "dropped {dropped:?}, and the drag out ended {:?}",
            probe.result
          )),
        }
      },
      Target::Winit => {
        if seen.hovered != file {
          problems.push(format!("hovered {:?}", seen.hovered));
        }
        if seen.dropped != file {
          problems.push(format!("dropped {:?}", seen.dropped));
        }
        match seen.pointer_at_drop {
          Some(p) if near(p) => {},
          other => problems
            .push(format!("pointer at the drop {other:?}, not {want:?}")),
        }
        // winit takes every drop: it cannot refuse the right half.
        if probe.result != Some(Ok(DragOutEnd::Taken)) {
          problems.push(format!("the drag out ended {:?}", probe.result));
        }
      },
    }
    drop(seen);
    for p in problems {
      self.fail(format!(
        "{target:?}, {} half: {p}",
        if left { "left" } else { "right" }
      ));
    }
  }
}

impl ApplicationHandler for App {
  fn resumed(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    if self.started {
      return;
    }
    self.started = true;
    let inbox = Arc::clone(&self.inbox);
    files::on_open_files(move |paths| {
      inbox
        .lock()
        .expect("the inbox")
        .push(("the system".into(), paths));
    });
    let mut x = 100.0;
    for target in self.targets.clone() {
      if let Err(e) =
        self.open(event_loop, target, LogicalPosition::new(x, 100.0))
      {
        self.fail(e);
        event_loop.exit();
        return;
      }
      x += 460.0;
    }
    if self.check {
      let mut probes = Vec::new();
      for (window, target) in self.targets.iter().enumerate() {
        let kinds: &[(DragLoop, bool)] = match target {
          Target::Own => &[
            (DragLoop::Shell, false),
            (DragLoop::Ole, false),
            (DragLoop::Shell, true),
            (DragLoop::Ole, true),
          ],
          Target::Winit => &[
            (DragLoop::Shell, false),
            (DragLoop::Shell, true),
          ],
        };
        for &(drag_loop, held) in kinds {
          for across in [0.25, 0.75] {
            probes.push(Probe {
              window,
              across,
              drag_loop,
              held,
              stage: Stage::Focus,
              at: Instant::now(),
              point: (0, 0),
              result: None,
            });
          }
        }
      }
      self.probes = probes;
    }
    self.take_inbox();
  }

  fn user_event(
    &mut self,
    _: &ActiveEventLoop,
    (): (),
  ) {
    self.take_inbox();
  }

  fn window_event(
    &mut self,
    event_loop: &ActiveEventLoop,
    id: WindowId,
    event: WindowEvent,
  ) {
    let Some(win) = self.windows.get(&id) else {
      return;
    };
    let window = Arc::clone(&win.window);
    let seen = Rc::clone(&win.seen);
    match event {
      WindowEvent::HoveredFile(path) => {
        let point = files::pointer_in(&window);
        {
          let mut s = seen.borrow_mut();
          s.hovered.push(path.clone());
          s.hover = Some(point.is_some_and(|p| takes(&window, p)));
          s.polled = point;
        }
        self.note(
          id,
          format!("winit: HoveredFile {path:?}, pointer {point:?}"),
        );
        window.request_redraw();
      },
      WindowEvent::DroppedFile(path) => {
        let point = files::pointer_in(&window);
        {
          let mut s = seen.borrow_mut();
          s.dropped.push(path.clone());
          s.pointer_at_drop = point;
          s.hover = None;
          s.flash = Some(Instant::now() + Duration::from_millis(400));
        }
        self.note(
          id,
          format!("winit: DroppedFile {path:?}, pointer {point:?}"),
        );
        window.request_redraw();
      },
      WindowEvent::HoveredFileCancelled => {
        {
          let mut s = seen.borrow_mut();
          s.cancelled += 1;
          s.hover = None;
        }
        self.note(id, "winit: HoveredFileCancelled".into());
        window.request_redraw();
      },
      WindowEvent::CursorMoved { position, .. } => {
        if seen.borrow().hover.is_some() {
          seen.borrow_mut().moves_while_hovered += 1;
          self
            .note(id, format!("CursorMoved {position:?} while files are over"));
        }
        let press = self.windows[&id].press;
        if let Some(press) = press
          && (position.x - press.x).hypot(position.y - press.y) > 6.0
        {
          self
            .windows
            .get_mut(&id)
            .expect("the window")
            .press = None;
          self.note(id, "dragging the file out".into());
          let result = self.drag_out(id, self.drag_loop);
          self.note(id, format!("dragging out ended: {result:?}"));
        }
        self
          .windows
          .get_mut(&id)
          .expect("the window")
          .pointer = position;
      },
      WindowEvent::MouseInput {
        state: ElementState::Pressed,
        button: MouseButton::Left,
        ..
      } if self.check => {
        let waiting = self.probes.first().is_some_and(|p| {
          p.stage == Stage::Held && self.order.get(p.window) == Some(&id)
        });
        if waiting {
          self.run_drag(id, true);
        }
      },
      WindowEvent::MouseInput { state, button: MouseButton::Left, .. }
        if !self.check =>
      {
        let w = self.windows.get_mut(&id).expect("the window");
        w.press = (state == ElementState::Pressed).then_some(w.pointer);
      },
      WindowEvent::RedrawRequested => {
        let Some(gpu) = &self.gpu else {
          return;
        };
        let colour = {
          let s = seen.borrow();
          if s.flash.is_some_and(|f| Instant::now() < f) {
            BLUE
          } else {
            match s.hover {
              Some(true) => GREEN,
              Some(false) => RED,
              None => GREY,
            }
          }
        };
        if let Some(win) = self.windows.get_mut(&id)
          && win.surface.draw_clear(gpu, colour) == FrameOutcome::Retry
        {
          win.window.request_redraw();
        }
      },
      WindowEvent::Resized(size) => {
        if let (Some(gpu), Some(win)) = (&self.gpu, self.windows.get_mut(&id)) {
          win.surface.resize(gpu, physical(size));
          win.window.request_redraw();
        }
      },
      WindowEvent::CloseRequested => event_loop.exit(),
      _ => {},
    }
  }

  fn about_to_wait(
    &mut self,
    event_loop: &ActiveEventLoop,
  ) {
    self.take_inbox();
    let mut wake = Instant::now() + Duration::from_millis(250);
    // While files are over a window that uses winit's events, read the
    // pointer from the system, since winit does not say where it is.
    for id in self.order.clone() {
      let win = &self.windows[&id];
      let (window, seen) = (Arc::clone(&win.window), Rc::clone(&win.seen));
      let mut s = seen.borrow_mut();
      if let Some(f) = s.flash {
        if Instant::now() >= f {
          s.flash = None;
          window.request_redraw();
        } else {
          wake = wake.min(f);
        }
      }
      if win.target != Target::Winit || s.hover.is_none() {
        continue;
      }
      wake = wake.min(Instant::now() + Duration::from_millis(16));
      let point = files::pointer_in(&window);
      if point != s.polled {
        s.polled = point;
        let t = point.is_some_and(|p| takes(&window, p));
        if s.hover != Some(t) {
          s.hover = Some(t);
          window.request_redraw();
        }
        drop(s);
        self.note(id, format!("polled pointer {point:?}"));
      }
    }
    if self.check {
      self.step_check(event_loop);
      wake = wake.min(Instant::now() + Duration::from_millis(50));
    }
    event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
  }
}

/// Waits for `child` to end, for up to five seconds, ending it if not.
fn wait_for(child: &mut std::process::Child) -> Option<i32> {
  let give_up = Instant::now() + Duration::from_secs(5);
  loop {
    if let Ok(Some(status)) = child.try_wait() {
      return status.code();
    }
    if Instant::now() > give_up {
      let _ = child.kill();
      let _ = child.wait();
      return None;
    }
    std::thread::sleep(Duration::from_millis(20));
  }
}

/// A second copy sends its files to the first, and ends.
fn check_second_copy(
  name: &str,
  inbox: &Inbox,
  file: &Path,
  failures: &mut Vec<String>,
) {
  let start = Instant::now();
  let exe = std::env::current_exe().expect("this program's path");
  let mut child = Command::new(exe)
    .args(["--app", name])
    .arg(file)
    .spawn()
    .expect("a second copy");
  let code = wait_for(&mut child);
  let give_up = Instant::now() + Duration::from_secs(5);
  let got = loop {
    if let Some(m) = inbox.lock().expect("the inbox").pop() {
      break Some(m);
    }
    if Instant::now() > give_up {
      break None;
    }
    std::thread::sleep(Duration::from_millis(20));
  };
  log(
    start,
    &format!("second copy: ended with {code:?}; the first got {got:?}"),
  );
  if code != Some(0) {
    failures.push(format!("the second copy ended with {code:?}, not 0"));
  }
  match got {
    Some((_, paths)) if paths == [file] => {},
    other => failures.push(format!("the first copy got {other:?}")),
  }
}

/// A socket left by a copy that crashed does not stop the next starting.
#[cfg(unix)]
fn check_stale_socket(
  name: &str,
  failures: &mut Vec<String>,
) {
  let stale = format!("{name}-stale");
  let path = copies::socket_path(&stale);
  // Bound and closed, but not taken away: as a crashed copy leaves it.
  drop(std::os::unix::net::UnixListener::bind(&path).expect("a socket"));
  let exe = std::env::current_exe().expect("this program's path");
  let mut child = Command::new(exe)
    .args(["--app", &stale, "--no-window"])
    .spawn()
    .expect("a copy");
  let code = wait_for(&mut child);
  eprintln!("stale socket: the next copy ended with {code:?}");
  if code != Some(3) {
    failures.push(format!(
      "with a stale socket, the next copy ended with {code:?}, not 3 (first)"
    ));
  }
  if path.exists() {
    failures.push("the first copy left its socket behind".into());
  }
}

fn main() -> ExitCode {
  let mut check = false;
  let mut no_window = false;
  let mut name = "dovetail-file-drop".to_owned();
  let mut target = if cfg!(any(windows, target_os = "macos")) {
    Target::Own
  } else {
    Target::Winit
  };
  let mut drag_loop = DragLoop::Shell;
  let mut rest: Vec<OsString> = Vec::new();
  let mut args = std::env::args_os().skip(1);
  while let Some(arg) = args.next() {
    match arg.to_str() {
      Some("--check") => check = true,
      Some("--no-window") => no_window = true,
      Some("--app") => match args.next().and_then(|a| a.into_string().ok()) {
        Some(n) => name = n,
        None => {
          eprintln!("--app needs a name");
          return ExitCode::FAILURE;
        },
      },
      Some("--drag") => {
        drag_loop = match args.next().as_ref().and_then(|a| a.to_str()) {
          Some("shell") => DragLoop::Shell,
          Some("ole") => DragLoop::Ole,
          other => {
            eprintln!("--drag is shell or ole, not {other:?}");
            return ExitCode::FAILURE;
          },
        };
      },
      Some("--target") => {
        target = match args.next().as_ref().and_then(|a| a.to_str()) {
          Some("own") => Target::Own,
          Some("winit") => Target::Winit,
          other => {
            eprintln!("--target is own or winit, not {other:?}");
            return ExitCode::FAILURE;
          },
        };
      },
      Some(other) if other.starts_with("--") => {
        eprintln!(
          "unknown argument {other:?}. Use --target own|winit, \
           --drag shell|ole, --check, \
           --app NAME and --no-window, then files"
        );
        return ExitCode::FAILURE;
      },
      // macOS adds a process serial number when the Finder starts it.
      Some(psn) if psn.starts_with("-psn_") => {},
      _ => rest.push(arg),
    }
  }
  if check {
    name = format!("{name}-check-{}", std::process::id());
  }

  let start = Instant::now();
  let folder = std::env::current_dir().unwrap_or_default();
  let listener = match copies::start(&name, &copies::encode(&folder, &rest)) {
    Ok(copies::Start::Sent) => {
      log(
        start,
        &format!("sent {} files to the first copy", rest.len()),
      );
      return ExitCode::SUCCESS;
    },
    Ok(copies::Start::First(listener)) => listener,
    Err(e) => {
      eprintln!("could not reach or become the first copy: {e}");
      return ExitCode::FAILURE;
    },
  };
  if no_window {
    log(start, "the first copy");
    return ExitCode::from(3);
  }

  let event_loop = match EventLoop::<()>::with_user_event().build() {
    Ok(l) => l,
    Err(e) => {
      eprintln!("could not make the event loop: {e}");
      return ExitCode::FAILURE;
    },
  };
  // AppKit sends the files the application was opened with before the
  // loop's first events: listen from now.
  if files::listen_for_open_files() {
    log(start, "listening for macOS open-file events");
  }
  let inbox: Inbox = Arc::new(Mutex::new(Vec::new()));
  let proxy: EventLoopProxy<()> = event_loop.create_proxy();
  {
    let inbox = Arc::clone(&inbox);
    std::thread::spawn(move || {
      while let Some(message) = listener.next() {
        match copies::decode(&message) {
          Some((folder, args)) => {
            inbox
              .lock()
              .expect("the inbox")
              .push(("a second copy".into(), copies::files(&folder, &args)));
            let _ = proxy.send_event(());
          },
          None => eprintln!("a message that is not one: {message:?}"),
        }
      }
    });
  }
  let first: Vec<String> = rest
    .iter()
    .map(|a| a.to_string_lossy().into_owned())
    .collect();
  let given = copies::files(&folder, &first);
  if !given.is_empty() {
    inbox
      .lock()
      .expect("the inbox")
      .push(("the command line".into(), given));
  }

  let file = std::env::temp_dir().join("dovetail-file-drop.txt");
  if let Err(e) =
    std::fs::write(&file, "Dragged by the M21 file-drop prototype.\n")
  {
    eprintln!("could not write {}: {e}", file.display());
    return ExitCode::FAILURE;
  }

  let mut failures = Vec::new();
  if check {
    inbox.lock().expect("the inbox").clear();
    check_second_copy(&name, &inbox, &file, &mut failures);
    #[cfg(unix)]
    check_stale_socket(&name, &mut failures);
  }

  // The drops can only be checked on Windows, where the pointer can be
  // moved and a drag started with no button held.
  let targets = if check {
    if cfg!(windows) {
      vec![Target::Own, Target::Winit]
    } else {
      Vec::new()
    }
  } else {
    vec![target]
  };
  let mut app = App {
    start,
    display: event_loop.owned_display_handle(),
    gpu: None,
    windows: HashMap::new(),
    order: Vec::new(),
    targets,
    inbox,
    file,
    check,
    drag_loop,
    probes: Vec::new(),
    failures,
    started: false,
  };
  if !(check && app.targets.is_empty())
    && let Err(e) = event_loop.run_app(&mut app)
  {
    eprintln!("the event loop failed: {e}");
    return ExitCode::FAILURE;
  }
  if app.failures.is_empty() {
    if check {
      log(start, "every check passed");
    }
    ExitCode::SUCCESS
  } else {
    for f in &app.failures {
      eprintln!("failed: {f}");
    }
    ExitCode::FAILURE
  }
}
