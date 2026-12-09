//! Problems with fonts are told to the reporter the host sets (M29): a
//! font that cannot be read, and a character no font has, once each.
//! One test, since the reporter is the same for every thread.

use std::sync::{Arc, Mutex};

use dovetail_text::{Fonts, TextProblem, set_problem_reporter};

mod common;

#[test]
fn a_font_that_cannot_be_read_and_a_missing_character_are_told_once() {
  let told = Arc::new(Mutex::new(Vec::new()));
  let into = Arc::clone(&told);
  set_problem_reporter(Some(Arc::new(move |p: &TextProblem| {
    into.lock().unwrap().push(p.clone());
  })));
  let dir = std::env::temp_dir()
    .join(format!("dovetail-text-problems-{}", std::process::id()));
  std::fs::create_dir_all(&dir).unwrap();
  let readable = dir.join("test.ttf");
  std::fs::write(&readable, common::sfnt(0)).unwrap();
  let missing = dir.join("missing.ttf");
  let fonts = Fonts::from_files([(missing.clone(), 0), (readable, 0)]);
  // The test font has A and B only. Ж and З share a block of 128, and
  // the space is not told.
  for _ in 0..2 {
    fonts.shape("AB Ж З", 16.0);
  }
  // The same file in another list is not told again.
  Fonts::from_files([(missing.clone(), 0)]).shape("A", 16.0);
  set_problem_reporter(None);
  let told = told.lock().unwrap();
  assert_eq!(told.len(), 2, "{told:?}");
  assert!(
    matches!(&told[0], TextProblem::FontUnreadable { path, index: 0, why }
      if *path == missing && !why.is_empty()),
    "{told:?}"
  );
  assert_eq!(told[1], TextProblem::NoFont { character: 'Ж' });
  let _ = std::fs::remove_dir_all(&dir);
}
