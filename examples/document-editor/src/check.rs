//! "Check board": a long task on another thread (M11). Its progress shows
//! in a dialog with Cancel and on the taskbar button or dock icon, the
//! pointer is busy while it runs (M32), and a notification says when it
//! ends while the window is in the background (M23).

use std::time::Duration;

use dovetail::locale::tr;
use dovetail::prelude::*;
use dovetail::{
  Cancelled, Notification, TaskEnd, WindowState, notify, spawn_task,
};

use crate::Editor;
use crate::board::{Board, Kind};

/// How long the check looks at each shape. It is slow on purpose, so its
/// progress can be seen.
pub const CHECK_STEP: Duration = Duration::from_millis(100);

/// Pads and vias that overlap one another, by name: copper that would be
/// joined by mistake. Traces may touch what they join, so they are left
/// out.
pub fn problems(board: &Board) -> Vec<(String, String)> {
  let copper: Vec<_> = board
    .shapes
    .iter()
    .filter(|s| !matches!(s.kind, Kind::Trace { .. }))
    .collect();
  let mut found = Vec::new();
  for (i, a) in copper.iter().enumerate() {
    let (a0, b0, a1, b1) = a.bounds();
    for b in &copper[i + 1..] {
      let (c0, d0, c1, d1) = b.bounds();
      if a0 < c1 && c0 < a1 && b0 < d1 && d0 < b1 {
        found.push((a.name.clone(), b.name.clone()));
      }
    }
  }
  found
}

/// True when one of the application's windows is in front and not
/// minimised, so the user sees the result without a notification.
fn seen() -> bool {
  dovetail::app_windows()
    .iter()
    .any(|w| w.focused && w.state != WindowState::Minimised)
}

/// What the check found, in words.
fn result(
  shapes: usize,
  found: &[(String, String)],
) -> String {
  match found {
    [] => tr!("check-ok", shapes = shapes),
    [(a, b), ..] => {
      tr!(
        "check-problems",
        count = found.len(),
        first = a.as_str(),
        second = b.as_str()
      )
    },
  }
}

/// Starts the check, unless one is running.
pub fn start(editor: Editor) {
  if editor.check.get().is_some() {
    return;
  }
  let board = editor.doc.get();
  let count = board.shapes.len();
  let task = spawn_task(
    move |cx| {
      for (i, shape) in board.shapes.iter().enumerate() {
        cx.progress(
          i as f32 / count.max(1) as f32,
          tr!("check-looking", shape = shape.name.as_str()),
        );
        cx.sleep(CHECK_STEP)?;
      }
      Ok::<_, Cancelled>(problems(&board))
    },
    Some(Callback::new(move |progress| {
      editor.check.update(|c| {
        if let Some(c) = c {
          c.1 = Some(progress);
        }
      })
    })),
    Callback::new(move |end: TaskEnd<Vec<(String, String)>, Cancelled>| {
      editor.check.set(None);
      let message = match end {
        TaskEnd::Done(found) => result(count, &found),
        TaskEnd::Cancelled | TaskEnd::Failed(Cancelled) => {
          tr!("check-cancelled")
        },
        TaskEnd::Panicked(e) => tr!("check-failed", error = e),
      };
      dovetail::info!("check", "{message}");
      editor.status.set(message.clone());
      if !seen() {
        // The system brings the window forward when it is clicked.
        let _ = notify(Notification::new(tr!("check-title"), message));
      }
    }),
  );
  editor.check.set(Some((task, None)));
  editor.status.set(tr!("check-running"));
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::board::Shape;

  #[test]
  fn overlapping_copper_is_a_problem_and_traces_are_not() {
    let mut board = Board::sample();
    assert!(problems(&board).is_empty());
    board.shapes.push(Shape {
      name: "P9".into(),
      kind: Kind::Pad { centre: (16.0, 12.0), size: (3.0, 2.0) },
    });
    assert_eq!(problems(&board), [("P1".to_owned(), "P9".to_owned())]);
  }
}
