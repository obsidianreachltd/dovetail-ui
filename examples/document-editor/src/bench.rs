//! `--bench`: measures the editor with a large board (R01 criterion 6).
//! Use it with `--release`:
//!
//! ```sh
//! cargo run --release -p example-document-editor -- --bench
//! ```
//!
//! It runs copies of the program, each with a settings folder of its own,
//! and prints a table of what they measured:
//!
//! - **frames,** with no window, as `example-gpu-canvas --bench` does: the
//!   whole editor is built, laid out and painted on the GPU, and each frame
//!   waits for the GPU to finish. It times opening and saving the large
//!   board, and frames while zooming, panning, selecting and moving it.
//! - **the window,** the program as users run it, started five times: the
//!   time to its first frame, the time to show the large board when it is
//!   started with it, and the memory it then uses.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use dovetail::layout::{Content, Layout, Rect};
use dovetail::prelude::*;
use dovetail::render::{Gpu, PaintInput, Painter, PollType, font_measure};
use dovetail::{KeyEvent, NamedKey, Role, Task, WheelEvent, WheelSource};

use crate::EDITOR;
use crate::board::Board;

/// The large board's shapes.
const SHAPES: usize = 10_000;
/// The window the frames are measured in, in pixels.
const WIDTH: f32 = 1600.0;
const HEIGHT: f32 = 1000.0;
/// Frames measured for each step; the median is given.
const RUNS: usize = 15;
/// Times the program is started.
const STARTS: usize = 5;
/// How long a copy may take before the measurement gives up.
const PATIENCE: Duration = Duration::from_secs(120);

fn median(mut times: Vec<Duration>) -> Duration {
  times.sort();
  times[times.len() / 2]
}

fn ms(d: Duration) -> String {
  format!("{:.1} ms", d.as_secs_f64() * 1000.0)
}

fn editor() -> crate::Editor {
  EDITOR.get().expect("the editor is built")
}

/// The editor without a window, painted on the GPU.
struct Frames {
  gpu: Gpu,
  painter: Painter,
  target: dovetail::render::Canvas,
  tree: Tree,
  layout: Layout,
}

impl Frames {
  /// One frame: build what changed, lay out, paint, and wait for the GPU.
  fn frame(&mut self) -> Duration {
    let start = Instant::now();
    self.tree.update();
    let changes =
      self
        .layout
        .update(&self.tree, WIDTH, HEIGHT, &font_measure());
    self.painter.paint(
      &self.gpu,
      &mut self.target,
      &PaintInput {
        region: changes.damage_bounds().or(Some(Rect::default())),
        ..PaintInput::new(self.layout.boxes(), 1.0)
      },
    );
    self
      .gpu
      .device()
      .poll(PollType::wait_indefinitely())
      .expect("wait for the GPU");
    start.elapsed()
  }

  /// The board's canvas.
  fn canvas(&self) -> std::rc::Rc<dovetail::Element> {
    self
      .layout
      .boxes()
      .iter()
      .find_map(|b| match &b.content {
        Content::Element(e) if e.role == Role::Canvas => Some(e.clone()),
        _ => None,
      })
      .expect("the board's canvas")
  }

  /// A wheel notch, or `dy` of them, in the middle of the canvas.
  fn wheel(
    &self,
    dy: f32,
  ) {
    let canvas = self.canvas();
    let on_wheel = canvas.on_wheel.clone().expect("a wheel handler");
    let mut event = WheelEvent::new(WIDTH / 2.0, HEIGHT / 2.0, 0.0, dy);
    event.source = WheelSource::Notches;
    on_wheel.call(event);
  }

  fn key(
    &self,
    key: NamedKey,
  ) {
    let canvas = self.canvas();
    let on_key = canvas.on_key.clone().expect("a key handler");
    on_key.handle(&KeyEvent::named(key));
  }

  /// The median of `RUNS` frames, each after `step`.
  fn measure(
    &mut self,
    mut step: impl FnMut(&mut Frames, usize),
  ) -> Duration {
    median(
      (0..RUNS)
        .map(|i| {
          step(self, i);
          self.frame()
        })
        .collect(),
    )
  }
}

/// Measures frames, opening and saving, and prints each as `RESULT` and
/// a row of the table.
fn frames_part(file: &Path) -> ExitCode {
  let Ok(gpu) = Gpu::headless() else {
    println!("FAIL  no GPU adapter");
    return ExitCode::FAILURE;
  };
  let painter = Painter::new(&gpu);
  let target = painter.canvas(&gpu, WIDTH as u32, HEIGHT as u32);
  let mut tree = Tree::new();
  tree.mount(ui! { crate::App {} });
  let mut f = Frames {
    gpu,
    painter,
    target,
    tree,
    layout: Layout::new(),
  };
  let info = f.gpu.adapter_info();
  println!("GPU {} ({:?})", info.name, info.backend);
  let row =
    |what: &str, time: Duration| println!("ROW | {what} | {} |", ms(time));

  row("First frame, with the sample board", f.frame());
  let start = Instant::now();
  editor()
    .doc
    .file()
    .open_from(file)
    .expect("the large board opens");
  row("Open the large board's file", start.elapsed());
  row("First frame of the large board", f.frame());

  // Warm up, then measure.
  for _ in 0..5 {
    f.wheel(-1.0);
    f.frame();
  }
  let zoom = f.measure(|f, i| f.wheel(if i % 2 == 0 { -1.0 } else { 1.0 }));
  row("Zoom by one wheel notch", zoom);
  let pan = f.measure(|f, i| {
    f.key(if i % 2 == 0 {
      NamedKey::ArrowRight
    } else {
      NamedKey::ArrowLeft
    })
  });
  row("Pan with an arrow key", pan);
  let select = f.measure(|f, i| {
    if i % 2 == 0 {
      editor().commands.run("board.select_all");
    } else {
      f.key(NamedKey::Escape);
    }
  });
  row("Select all or none", select);
  editor().commands.run("board.select_all");
  f.frame();
  let nudge = f.measure(|f, i| {
    f.key(if i % 2 == 0 {
      NamedKey::ArrowRight
    } else {
      NamedKey::ArrowLeft
    })
  });
  row(
    "Move every shape with an arrow key (one undoable step)",
    nudge,
  );
  let idle = f.measure(|_, _| {});
  row("Nothing changed", idle);

  let saved = file.with_file_name("saved.dpcb");
  let save = median(
    (0..5)
      .map(|_| {
        let start = Instant::now();
        editor()
          .doc
          .file()
          .save_to(&saved)
          .expect("the large board saves");
        start.elapsed()
      })
      .collect(),
  );
  row("Save the large board's file", save);
  // The parts of a save: the same bytes written whole, as a save writes
  // them, and written and renamed without being flushed to the disk.
  let bytes = std::fs::read(&saved).expect("the saved board reads back");
  let time_writes = |write: &dyn Fn() -> std::io::Result<()>| {
    median(
      (0..5)
        .map(|_| {
          let start = Instant::now();
          write().expect("the board's bytes are written");
          start.elapsed()
        })
        .collect(),
    )
  };
  let whole = time_writes(&|| dovetail::write_whole(&saved, &bytes));
  row(
    "Of a save: its bytes written whole, flushed to the disk",
    whole,
  );
  let fresh = saved.with_file_name("unflushed.dpcb");
  let unflushed = time_writes(&|| {
    std::fs::write(&fresh, &bytes)?;
    std::fs::rename(&fresh, &saved)
  });
  row(
    "Of a save: its bytes written and renamed, not flushed",
    unflushed,
  );
  let text = time_writes(&|| {
    std::hint::black_box(editor().doc.read(crate::board::Board::to_text));
    Ok(())
  });
  row("Of a save: the board made into text", text);
  ExitCode::SUCCESS
}

/// Writes `marker` once the editor shows `file`, checking every 10 ms.
fn watch(
  file: PathBuf,
  marker: PathBuf,
) {
  let _ = Task::after(
    Duration::from_millis(10),
    Callback::new(move |()| {
      let shown = EDITOR
        .get()
        .is_some_and(|e| e.doc.file().path().as_deref() == Some(&file));
      if shown {
        let _ = std::fs::write(&marker, "shown");
      } else {
        watch(file.clone(), marker.clone());
      }
    }),
  );
}

/// The editor's window as users run it, which says when it shows the board
/// it was started with.
#[component]
fn Watched(
  settings: Option<PathBuf>,
  watching: Option<(PathBuf, PathBuf)>,
) -> View {
  use_state(move || {
    if let Some((file, marker)) = watching.clone() {
      watch(file, marker);
    }
  });
  ui! { crate::MainWindow { settings: settings } }
}

/// Runs the program as users do. With a board, it opens it and writes the
/// marker once it is shown.
fn window_part(watching: Option<(PathBuf, PathBuf)>) -> ExitCode {
  if let Some((file, _)) = &watching {
    dovetail::queue_open_files(vec![file.clone()]);
  }
  let settings = dovetail::app_settings_dir();
  match dovetail::run_windows(ui! {
    Watched { settings: settings, watching: watching }
  }) {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      println!("FAIL  the window did not run: {e}");
      ExitCode::FAILURE
    },
  }
}

/// A copy of this program with `args`, with `home` as its settings folder.
fn copy(
  home: &Path,
  args: &[&str],
) -> Command {
  let exe = std::env::current_exe().expect("the program's own path");
  let mut c = Command::new(exe);
  c.args(args)
    .env(crate::self_test::settings_variable(), home)
    .stderr(Stdio::null());
  c
}

/// Waits until `file` exists, or `child` ends, or patience runs out.
fn wait_for(
  child: &mut Child,
  file: &Path,
) -> Option<Instant> {
  let start = Instant::now();
  while start.elapsed() < PATIENCE {
    if file.exists() {
      return Some(Instant::now());
    }
    if let Ok(Some(_)) = child.try_wait() {
      return None;
    }
    std::thread::sleep(Duration::from_millis(2));
  }
  None
}

/// How much memory process `pid` has in use, in bytes: its working set on
/// Windows, and its resident size elsewhere.
fn memory_of(pid: u32) -> Option<u64> {
  if cfg!(windows) {
    let out = Command::new("powershell")
      .args([
        "-NoProfile",
        "-Command",
        &format!("(Get-Process -Id {pid}).WorkingSet64"),
      ])
      .output()
      .ok()?;
    String::from_utf8_lossy(&out.stdout)
      .trim()
      .parse()
      .ok()
  } else if cfg!(target_os = "linux") {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
  } else {
    let out = Command::new("ps")
      .args(["-o", "rss=", "-p", &pid.to_string()])
      .output()
      .ok()?;
    let kb: u64 = String::from_utf8_lossy(&out.stdout)
      .trim()
      .parse()
      .ok()?;
    Some(kb * 1024)
  }
}

fn stop(mut child: Child) {
  let _ = child.kill();
  let _ = child.wait();
}

/// Starts the window `STARTS` times: with nothing, to its first frame,
/// and with the large board, to the board shown, and then its memory.
fn starts(
  home: &Path,
  file: &Path,
) -> Result<(), String> {
  let dir = file.parent().expect("a folder");
  let mut first = Vec::new();
  let mut shown = Vec::new();
  let mut memory = Vec::new();
  for run in 0..STARTS {
    let ready = dir.join(format!("ready-{run}.txt"));
    let start = Instant::now();
    let mut child = copy(home, &["--bench-part", "window"])
      .env("DOVETAIL_DEV_READY", &ready)
      .stdout(Stdio::null())
      .spawn()
      .map_err(|e| format!("the window did not start: {e}"))?;
    let at = wait_for(&mut child, &ready);
    stop(child);
    first.push(at.ok_or("the window showed no frame")? - start);

    // Shown once it is open and a frame has been drawn: whichever comes
    // last, to within a frame.
    let marker = dir.join(format!("shown-{run}.txt"));
    let ready = dir.join(format!("ready-board-{run}.txt"));
    let start = Instant::now();
    let mut child = copy(home, &["--bench-part", "window"])
      .arg(file)
      .arg(&marker)
      .env("DOVETAIL_DEV_READY", &ready)
      .stdout(Stdio::null())
      .spawn()
      .map_err(|e| format!("the window did not start: {e}"))?;
    let opened = wait_for(&mut child, &marker);
    let drawn = wait_for(&mut child, &ready);
    let (Some(opened), Some(drawn)) = (opened, drawn) else {
      stop(child);
      return Err("the window did not show the large board".into());
    };
    shown.push(opened.max(drawn) - start);
    // Let it draw the board and settle.
    std::thread::sleep(Duration::from_secs(2));
    memory.extend(memory_of(child.id()));
    stop(child);
  }
  println!(
    "| Start the program, to its first frame | {} |",
    ms(median(first))
  );
  println!(
    "| Start it with the large board, to the board open and drawn | {} |",
    ms(median(shown))
  );
  memory.sort_unstable();
  match memory.get(memory.len() / 2) {
    Some(bytes) => println!(
      "| Memory in use, with the large board shown | {:.0} MB |",
      *bytes as f64 / 1_048_576.0
    ),
    None => {
      println!("| Memory in use, with the large board shown | not known |")
    },
  }
  Ok(())
}

/// Runs the headless part, and prints its rows.
fn frames(
  home: &Path,
  file: &Path,
) -> Result<(), String> {
  let mut child = copy(home, &["--bench-part", "frames"])
    .arg(file)
    .stdout(Stdio::piped())
    .spawn()
    .map_err(|e| format!("the frames part did not start: {e}"))?;
  let stdout = child.stdout.take().expect("piped");
  let mut gpu = None;
  let mut rows = Vec::new();
  for line in BufReader::new(stdout)
    .lines()
    .map_while(Result::ok)
  {
    if let Some(name) = line.strip_prefix("GPU ") {
      gpu = Some(name.to_owned());
    } else if let Some(row) = line.strip_prefix("ROW ") {
      rows.push(row.to_owned());
    } else if line.starts_with("FAIL") {
      println!("{line}");
    }
  }
  let ok = child.wait().is_ok_and(|s| s.success());
  if !ok {
    return Err("the frames part failed".into());
  }
  println!(
    "GPU: {}. Frames are {WIDTH} x {HEIGHT} pixels, with no window, and \
     wait for the GPU; each is the median of {RUNS}.",
    gpu.unwrap_or_else(|| "not known".into())
  );
  println!();
  println!("| Step | Time |");
  println!("|---|---|");
  for row in rows {
    println!("{row}");
  }
  Ok(())
}

fn run_all() -> Result<(), String> {
  if cfg!(debug_assertions) {
    println!("note: this is a debug build; measure with --release");
  }
  let dir = std::env::temp_dir().join(format!(
    "dovetail-document-editor-bench-{}",
    std::process::id()
  ));
  let _ = std::fs::remove_dir_all(&dir);
  let home = dir.join("home");
  std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
  let file = dir.join("large.dpcb");
  let text = Board::large(SHAPES).to_text();
  std::fs::write(&file, &text).map_err(|e| e.to_string())?;
  println!(
    "Board Designer, {} {}, {} processors, a board of {SHAPES} shapes \
     ({:.1} MB as a file)",
    std::env::consts::OS,
    std::env::consts::ARCH,
    std::thread::available_parallelism().map_or(0, |n| n.get()),
    text.len() as f64 / 1_048_576.0
  );
  let result = frames(&home, &file).and_then(|()| starts(&home, &file));
  let _ = std::fs::remove_dir_all(&dir);
  result
}

/// Runs the measurement, or one of its parts, if the arguments ask for it.
pub fn run(args: &[String]) -> Option<ExitCode> {
  match args.get(1).map(String::as_str) {
    Some("--bench") => Some(match run_all() {
      Ok(()) => ExitCode::SUCCESS,
      Err(e) => {
        println!("FAIL  {e}");
        ExitCode::FAILURE
      },
    }),
    Some("--bench-part") => match args.get(2).map(String::as_str) {
      Some("frames") => Some(frames_part(Path::new(args.get(3)?))),
      Some("window") => {
        let watching = match (args.get(3), args.get(4)) {
          (Some(file), Some(marker)) => {
            Some((PathBuf::from(file), PathBuf::from(marker)))
          },
          _ => None,
        };
        Some(window_part(watching))
      },
      _ => None,
    },
    _ => None,
  }
}
