//! The self-test, in a window of its own: selects shapes on the board, by
//! click and by box, and in the list, edits one in the inspector, undoes and redoes, moves the
//! selection with the arrow keys, zooms, adds and deletes, saves the board
//! and opens it again.
//!
//! File dialogs are answered by the test, and every pointer and key event
//! is sent to the window by the program, not through the system.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;

use dovetail::host::FileDialogs;
use dovetail::prelude::*;
use dovetail::{
  FileDialog, KeyCode, KeyEvent, Modifiers, NamedKey, NoDialog, Role,
};
use dovetail_testing::windows::{TestWindow, TestWindows};
use dovetail_testing::{label, role, text};

use crate::EDITOR;
use crate::board::Board;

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
  t.click(w, label("T2"));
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

pub fn run() -> ExitCode {
  let file = std::env::temp_dir().join(format!(
    "dovetail-document-editor-{}.dpcb",
    std::process::id()
  ));
  let _ = std::fs::remove_file(&file);
  let mut t = TestWindows::new();
  let w = t.open("Board Designer", (1000.0, 640.0), ui! { super::App {} });
  steps(&mut t, w, &file);
  t.close(w);
  let _ = std::fs::remove_file(&file);
  println!("document-editor: self-test passed");
  ExitCode::SUCCESS
}
