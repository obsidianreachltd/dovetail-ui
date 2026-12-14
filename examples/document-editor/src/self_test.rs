//! The self-test, in windows of its own. It runs in three copies of the
//! program, each with a settings folder of the test's own:
//!
//! 1. The editor: selects shapes on the board, by click and by box, and in
//!    the list, edits one in the inspector, undoes and redoes, moves the
//!    selection with the arrow keys, zooms, adds and deletes, saves the
//!    board and opens it again. It prints the board and saves it as PDF,
//!    runs the long check with its progress, busy pointer and taskbar
//!    progress, and is told by a notification when the check ends while
//!    the window is minimised. The panels' layout comes back in a new
//!    window.
//! 2. A copy that edits a board and panics.
//! 3. A copy that shows the report of that panic, then recovers the work.
//!
//! File dialogs and the printer are answered by the test, and every
//! pointer and key event is sent to the window by the program, not
//! through the system.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

use dovetail::docking::{Axis, DockLayout, Node, TabStack};
use dovetail::host::FileDialogs;
use dovetail::log::Level;
use dovetail::prelude::*;
use dovetail::print::testing::{PdfReader, TestPrinter};
use dovetail::{
  CursorIcon, FileDialog, KeyCode, KeyEvent, Modifiers, NamedKey, NoDialog,
  Role, Task, TaskbarProgress, WindowState,
};
use dovetail_testing::windows::{TestWindow, TestWindows};
use dovetail_testing::{label, role, text};

use crate::board::Board;
use crate::{DOCK, EDITOR};

/// File dialogs that always choose the same file.
struct Choose(PathBuf);

impl FileDialogs for Choose {
  fn show(
    &self,
    dialog: FileDialog,
    done: Callback<Option<PathBuf>>,
  ) -> Result<(), NoDialog> {
    let _ = dialog;
    done.call(Some(self.0.clone()));
    Ok(())
  }
}

fn editor() -> crate::Editor {
  EDITOR.get().expect("the window has an editor")
}

fn pass(what: &str) {
  println!("PASS  {what}");
}

/// A point on the board, in millimetres, as a point in the window.
fn board_point(
  t: &mut TestWindows,
  w: TestWindow,
  at: (f32, f32),
) -> Point {
  let r = t.find(w, role(Role::Canvas)).rect();
  let at = editor().camera().to_screen(at);
  Point::new(r.x + at.x, r.y + at.y)
}

/// The middle of the shape called `name`, in the window, where a click on
/// the canvas reaches it.
fn shape_point(
  t: &mut TestWindows,
  w: TestWindow,
  name: &str,
) -> Point {
  let (x0, y0, x1, y1) = editor().doc.read(|b| {
    b.shapes
      .iter()
      .find(|s| s.name == name)
      .unwrap_or_else(|| panic!("no shape is called {name}"))
      .bounds()
  });
  board_point(t, w, ((x0 + x1) / 2.0, (y0 + y1) / 2.0))
}

/// Presses Redo's shortcut: Command+Shift+Z on macOS, Ctrl+Y elsewhere.
fn redo(
  t: &mut TestWindows,
  w: TestWindow,
) {
  if cfg!(target_os = "macos") {
    let keys = Modifiers { shift: true, ..Modifiers::COMMAND };
    t.press(w, KeyEvent::new(KeyCode::Character("z".into()), keys));
  } else {
    t.shortcut(w, 'y');
  }
}

fn wait_for(
  t: &mut TestWindows,
  w: TestWindow,
  what: &str,
) {
  let wanted = what.to_owned();
  t.wait_until(what, move |t| t.has(w, text(&wanted)));
}

fn steps(
  t: &mut TestWindows,
  w: TestWindow,
  file: &Path,
) {
  // The sample board, fitted to the canvas.
  wait_for(t, w, "Zoom 100%");
  t.find(w, text("Nothing is selected. Click a shape on the board."));
  pass("the sample board is shown whole, with nothing selected");

  // A click on the canvas selects a pad; the inspector shows it.
  let p1 = shape_point(t, w, "P1");
  t.click_at(w, p1);
  wait_for(t, w, "Selected: P1");
  t.find(w, text("Pad"));
  t.find(w, role(Role::TextInput).label("X (mm)"));
  pass("clicking a pad on the board selects it, and the inspector shows it");

  // The inspector changes it, as one step of the document.
  t.click(w, role(Role::TextInput).label("X (mm)"));
  t.shortcut(w, 'a');
  t.type_text(w, "20\n");
  t.wait_until("P1 to move to x = 20", |_| {
    editor().doc.read(|b| b.shapes[0].position()) == (20.0, 12.0)
  });
  assert!(
    editor().doc.file().is_dirty(),
    "the edit marks the board changed"
  );
  pass("the inspector moves the pad, and the board is changed");

  // Undo and redo, with their shortcuts.
  let p2 = shape_point(t, w, "P2");
  t.click_at(w, p2);
  wait_for(t, w, "Selected: P2");
  t.shortcut(w, 'z');
  t.wait_until("Undo to put P1 back", |_| {
    editor().doc.read(|b| b.shapes[0].position()) == (15.0, 12.0)
  });
  redo(t, w);
  t.wait_until("Redo to move P1 again", |_| {
    editor().doc.read(|b| b.shapes[0].position()) == (20.0, 12.0)
  });
  pass("Undo and Redo take the inspector's change back and forth");

  // The arrow keys move the selection, as one step. The canvas has
  // focus from the click on P2.
  for _ in 0..4 {
    t.key(w, NamedKey::ArrowRight);
  }
  t.wait_until("P2 to move 2 mm right", |_| {
    editor().doc.read(|b| b.shapes[3].position()) == (17.0, 17.0)
  });
  t.shortcut(w, 'z');
  t.wait_until("one Undo to take back all four moves", |_| {
    editor().doc.read(|b| b.shapes[3].position()) == (15.0, 17.0)
  });
  pass("the arrow keys move the selection, and one Undo takes it back");

  // Select all, then Escape, with the canvas still focused.
  t.shortcut(w, 'a');
  let count = editor().doc.read(|b| b.shapes.len());
  wait_for(t, w, &format!("Selected: {count} shapes"));
  assert_eq!(
    t.focused(w).map(|f| f.role()),
    Some(Role::Canvas),
    "the canvas keeps the focus"
  );
  t.key(w, NamedKey::Escape);
  wait_for(t, w, "Selected: nothing");
  pass("Select all selects every shape, and Escape selects nothing");

  // A box round the bottom of the board catches its two vias.
  let from = board_point(t, w, (4.0, 31.0));
  let to = board_point(t, w, (56.0, 37.0));
  t.drag(w, from, to);
  wait_for(t, w, "Selected: 2 shapes");
  t.find(w, text("2 shapes are selected. Select one to change it."));
  pass("a box dragged on the board selects the shapes it touches");

  // Zoom in and out, and back to the whole board, with the shortcuts.
  // The toolbar's last buttons may be in its overflow menu when the
  // system's font is wider.
  t.shortcut(w, '=');
  wait_for(t, w, "Zoom 125%");
  t.shortcut(w, '=');
  wait_for(t, w, "Zoom 156%");
  t.shortcut(w, '-');
  wait_for(t, w, "Zoom 125%");
  t.shortcut(w, '0');
  wait_for(t, w, "Zoom 100%");
  pass("Zoom in, Zoom out and Whole board change the zoom by their shortcuts");

  // Add a via, from the list select it, and delete it.
  t.click(w, label("Add via"));
  wait_for(t, w, "Selected: V3");
  t.find(w, text("Via"));
  t.key(w, NamedKey::Delete);
  t.wait_until("V3 to be deleted", |_| {
    editor()
      .doc
      .read(|b| b.shapes.iter().all(|s| s.name != "V3"))
  });
  t.click(w, text("T2"));
  wait_for(t, w, "Selected: T2");
  t.find(w, role(Role::TextInput).label("End X (mm)"));
  pass("Add via adds one, Delete deletes it, and the list selects a trace");

  // Save, then open it again.
  dovetail::host::set_file_dialogs(Some(Rc::new(Choose(file.to_owned()))));
  t.shortcut(w, 's');
  t.wait_until("the board to be saved", |_| {
    file.exists() && !editor().doc.file().is_dirty()
  });
  let saved =
    Board::from_text(&std::fs::read_to_string(file).expect("the file"))
      .expect("the saved file reads back");
  assert_eq!(saved, editor().doc.get(), "the file holds the board");
  t.shortcut(w, 'n');
  t.wait_until("a new board", |_| editor().doc.file().path().is_none());
  t.shortcut(w, 'o');
  t.wait_until("the saved board to open", |_| {
    editor().doc.file().path().as_deref() == Some(file)
  });
  assert_eq!(
    editor().doc.get(),
    saved,
    "the board comes back as it was saved"
  );
  dovetail::host::set_file_dialogs(None);
  pass("the board is saved, and opens again as it was");
}

/// Prints the board, and saves it as PDF.
fn print_steps(
  t: &mut TestWindows,
  w: TestWindow,
  dir: &Path,
) {
  // A test printer instead of the system's dialogs.
  let printer = t.with(|_| TestPrinter::install());
  t.shortcut(w, 'p');
  t.wait_until("Mod+P to print the board on one page", |_| {
    let printed = printer.printed();
    printed.len() == 1
      && printed[0].pages.len() == 1
      && printed[0].title == "board.dpcb"
  });
  pass("Print sends the board, on one page titled with its file's name");

  let pdf = dir.join("board.pdf");
  let choose = Rc::new(Choose(pdf.clone()));
  t.with(move |_| dovetail::host::set_file_dialogs(Some(choose)));
  t.with(|_| editor().commands.run("file.save_pdf"));
  t.wait_until("the PDF to be saved", |_| {
    editor().printing.busy().is_none() && pdf.exists()
  });
  let bytes = std::fs::read(&pdf).expect("the PDF");
  let reader = PdfReader::new(&bytes).expect("the PDF reads back");
  assert_eq!(reader.page_count(), 1);
  assert_eq!(reader.title().as_deref(), Some("board.dpcb"));
  let page = reader.page_text(0).expect("the page's text");
  let shapes = editor().doc.read(|b| b.shapes.len());
  for said in [
    "board.dpcb",
    "P1",
    "P8",
    &format!("{shapes} shapes"),
  ] {
    assert!(page.contains(said), "the page says {said:?}: {page}");
  }
  t.with(|_| {
    dovetail::host::set_file_dialogs(None);
    TestPrinter::uninstall();
  });
  pass("Save as PDF writes the board, with its name and its pads' names");
}

/// Runs the long check: once to its end, once cancelled, and once while
/// the window is minimised.
fn check_steps(
  t: &mut TestWindows,
  w: TestWindow,
) {
  let shapes = editor().doc.read(|b| b.shapes.len());
  let check = Modifiers { shift: true, ..Modifiers::COMMAND };
  t.press(w, KeyEvent::new(KeyCode::Character("c".into()), check));
  t.wait_until("the check's progress, taskbar and busy pointer", |t| {
    t.has(w, text("Checking the board"))
      && t.taskbar().progress != TaskbarProgress::None
      && t.cursor_over(w, role(Role::Canvas)) == CursorIcon::Progress
  });
  pass("the check shows its progress, on the taskbar too, with a busy pointer");
  let done = format!("Board checked: {shapes} shapes, no problems found.");
  wait_for(t, w, &done);
  t.wait_until("the taskbar and the pointer to be as before", |t| {
    t.taskbar().progress == TaskbarProgress::None
      && t.cursor_over(w, role(Role::Canvas)) != CursorIcon::Progress
  });
  assert!(
    t.logged(Level::Info)
      .iter()
      .any(|r| r.part == "check" && r.message == done),
    "the result is logged"
  );
  pass("the check ends with its result in the status line and the log");
  // Test input does not bring the window to the front, so whether it is
  // there is the system's choice.
  let in_front = t.with(|_| {
    dovetail::app_windows()
      .iter()
      .any(|w| w.focused && w.state != WindowState::Minimised)
  });
  let shown = t.notifications();
  assert_eq!(shown.len(), usize::from(!in_front), "{shown:?}");
  if let Some(n) = shown.first() {
    assert!(n.title == "Checking the board" && n.text == done, "{n:?}");
  }
  pass("a notification says it ended only when the window is not in front");

  t.press(w, KeyEvent::new(KeyCode::Character("c".into()), check));
  wait_for(t, w, "Checking the board");
  t.click(w, role(Role::Button).label("Cancel"));
  wait_for(t, w, "The check was cancelled.");
  pass("Cancel stops the check");

  // Minimised, the window is not seen, so a notification says when the
  // check ends. Without a window manager, as under Xvfb, a window cannot
  // be minimised.
  if cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_none()
  {
    println!(
      "SKIP  the notification, which needs a window that can be minimised"
    );
    return;
  }
  let before = t.notifications().len();
  t.set_state(w, WindowState::Minimised);
  t.with(|_| editor().commands.run("board.check"));
  t.wait_until("a notification of the check's end", |t| {
    let shown = t.notifications();
    shown.len() == before + 1
      && shown
        .last()
        .is_some_and(|n| n.title == "Checking the board" && n.text == done)
  });
  t.set_state(w, WindowState::Normal);
  pass("a check that ends while the window is minimised notifies");
}

/// A layout unlike the first: the board on the left, the others in tabs.
fn other_layout() -> DockLayout {
  DockLayout::new(Node::split(
    Axis::Horizontal,
    vec![
      (0.6, Node::Tabs(TabStack::one("board"))),
      (0.4, Node::Tabs(TabStack::of(&["inspector", "shapes"]))),
    ],
  ))
}

fn dock() -> dovetail::docking::Dock {
  DOCK.get().expect("the window has a dock")
}

/// The editor's own part: everything but the panic.
fn editor_part(settings: &Path) {
  let dir = settings.parent().expect("a folder").to_owned();
  let file = dir.join("board.dpcb");
  let mut t = TestWindows::new();
  let open = |t: &mut TestWindows| {
    let settings = Some(settings.to_owned());
    t.open(
      "Board Designer",
      (1000.0, 640.0),
      ui! { super::App { settings: settings } },
    )
  };
  let w = open(&mut t);
  steps(&mut t, w, &file);
  print_steps(&mut t, w, &dir);
  check_steps(&mut t, w);

  // The panels' layout is kept, and the next window has it.
  let layout = t.with(|_| {
    dock().set_layout(other_layout());
    dock().layout()
  });
  let kept = settings.join("settings.txt");
  // As the settings file writes it, with line breaks escaped.
  let written = format!(
    "dock.layout = {}",
    layout
      .to_text()
      .replace('\\', "\\\\")
      .replace('\n', "\\n")
  );
  t.wait_until("the layout to be kept in the settings", |_| {
    std::fs::read_to_string(&kept).is_ok_and(|text| text.contains(&written))
  });
  t.close(w);
  let w = open(&mut t);
  t.wait_until("the next window to have the layout", |_| {
    DOCK.get().is_some_and(|d| d.layout() == layout)
  });
  pass("the panels' layout is kept in the settings, and comes back");
  t.close(w);
}

/// The editor's window, which adds a pad, then panics in a timer, as a
/// mistake in the program would.
#[component]
fn PanicAfterEdit(settings: Option<PathBuf>) -> View {
  use_state(|| {
    Task::after(
      Duration::from_millis(500),
      Callback::new(|()| {
        editor().commands.run("board.add_pad");
        println!("PASS  the copy changed the board, and panics");
        let _ = Task::after(
          Duration::from_millis(100),
          Callback::new(|()| {
            panic!("--panic-part: the self-test panics on purpose")
          }),
        );
      }),
    )
  });
  ui! { crate::MainWindow { settings: settings } }
}

/// Runs the editor as it runs for users, so a panic is reported, then
/// panics.
fn panic_part(settings: &Path) {
  let settings = Some(settings.to_owned());
  if let Err(e) =
    dovetail::run_windows(ui! { PanicAfterEdit { settings: settings } })
  {
    println!("FAIL  the copy did not run: {e}");
  }
}

/// Shows the panic's report, then recovers the work.
fn report_part(settings: &Path) {
  let mut t = TestWindows::new();
  let settings = Some(settings.to_owned());
  let w = t.open(
    "Board Designer",
    (1000.0, 640.0),
    ui! { super::App { settings: settings } },
  );
  wait_for(&mut t, w, "Board Designer stopped unexpectedly");
  assert!(
    !t.has(w, text("Recover unsaved work")),
    "recovery waits for the report"
  );
  pass("the next start shows the report of the panic");
  t.click(w, role(Role::Button).label("Close"));
  wait_for(&mut t, w, "Recover unsaved work");
  t.click(w, role(Role::Button).label("Recover"));
  t.wait_until("the work to come back", |_| {
    editor()
      .doc
      .read(|b| b.shapes.iter().any(|s| s.name == "P9"))
      && editor().doc.file().is_dirty()
  });
  assert!(dovetail::crash_reports().is_empty(), "the report is seen");
  pass("then it offers the unsaved work, and recovers it");
  t.close(w);
}

/// The variable that names the user's settings folder on this system, so
/// a copy keeps its settings, log and reports in a folder of the test's
/// own.
pub(crate) fn settings_variable() -> &'static str {
  if cfg!(windows) {
    "APPDATA"
  } else if cfg!(target_os = "macos") {
    "HOME"
  } else {
    "XDG_CONFIG_HOME"
  }
}

/// Runs this program's `part` with `home` as the settings folder, passing
/// on what it says, and gives its exit code. One that does not end within
/// three minutes is stopped.
fn run_part(
  home: &Path,
  part: &str,
) -> Option<i32> {
  let exe = std::env::current_exe().expect("the program's own path");
  let mut child = Command::new(exe)
    .args(["--self-test-part", part])
    .env(settings_variable(), home)
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    .expect("a copy of the program starts");
  let stdout = child.stdout.take().expect("piped");
  let echo = std::thread::spawn(move || {
    for line in BufReader::new(stdout)
      .lines()
      .map_while(Result::ok)
    {
      println!("{line}");
    }
  });
  let start = Instant::now();
  let status = loop {
    match child.try_wait() {
      Ok(Some(status)) => break status.code(),
      Ok(None) if start.elapsed() < Duration::from_secs(180) => {
        std::thread::sleep(Duration::from_millis(50));
      },
      _ => {
        let _ = child.kill();
        let _ = child.wait();
        break None;
      },
    }
  };
  let _ = echo.join();
  status
}

/// Every file in `dir` and the folders in it whose name ends with
/// `ending`.
fn files_ending(
  dir: &Path,
  ending: &str,
) -> Vec<PathBuf> {
  let mut found = Vec::new();
  for entry in std::fs::read_dir(dir)
    .into_iter()
    .flatten()
    .flatten()
  {
    let path = entry.path();
    if path.is_dir() {
      found.extend(files_ending(&path, ending));
    } else if path.to_string_lossy().ends_with(ending) {
      found.push(path);
    }
  }
  found
}

fn run_all() -> bool {
  let dir = std::env::temp_dir()
    .join(format!("dovetail-document-editor-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  let home = dir.join("home");
  std::fs::create_dir_all(&home).expect("a folder for the test");
  if run_part(&home, "editor") != Some(0) {
    println!("FAIL  the editor's part");
    return false;
  }
  match run_part(&home, "panic") {
    Some(101) => pass("the copy that panicked ended with code 101"),
    code => {
      println!("FAIL  the copy that panicked ended with {code:?}, not 101");
      return false;
    },
  }
  let reports = files_ending(&home, ".crash.txt");
  let [report] = reports.as_slice() else {
    println!("FAIL  one report was expected, and {} found", reports.len());
    return false;
  };
  let report = std::fs::read_to_string(report).unwrap_or_default();
  if !(report.contains("--panic-part") && report.contains("recovery copy")) {
    println!("FAIL  the report is not as expected:\n{report}");
    return false;
  }
  pass("its report says what happened, and that the work was kept");
  if run_part(&home, "report") != Some(0) {
    println!("FAIL  the report and recovery part");
    return false;
  }
  let _ = std::fs::remove_dir_all(&dir);
  true
}

/// Runs the self-test, or one of its parts, if the arguments ask for it.
pub fn run(args: &[String]) -> Option<ExitCode> {
  match args.get(1).map(String::as_str) {
    Some("--self-test") => Some(if run_all() {
      println!("document-editor: self-test passed");
      ExitCode::SUCCESS
    } else {
      ExitCode::FAILURE
    }),
    Some("--self-test-part") => {
      let settings = dovetail::app_settings_dir().expect("a settings folder");
      match args.get(2).map(String::as_str) {
        Some("editor") => editor_part(&settings),
        Some("panic") => panic_part(&settings),
        Some("report") => report_part(&settings),
        _ => return None,
      }
      Some(ExitCode::SUCCESS)
    },
    _ => None,
  }
}
