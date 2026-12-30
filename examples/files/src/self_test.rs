//! The self-test, in a real window (M20, `TestWindows`). Files are dropped
//! through the window's own test functions, so nothing reaches the
//! system. It checks:
//!
//! - text files dropped on the page open, and others are refused, with
//!   assistive tools told while files are over it;
//! - a second copy started with a file hands it to this one and ends;
//! - the recent files are in order, kept in their file, and open from
//!   File > Open Recent;
//! - File > Open Folder asks for a folder and lists its text files. The
//!   test answers the dialog.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

use dovetail::host::{FileDialogs, set_file_dialogs};
use dovetail::{Callback, FileDialog, FileDialogKind, NoDialog, Role};
use dovetail_testing::windows::{TestWindow, TestWindows};
use dovetail_testing::{label, role};

use crate::{RECENT_FILE, STATE, State};

/// File dialogs that choose this folder, when asked for one.
struct ChooseFolder(PathBuf);

impl FileDialogs for ChooseFolder {
  fn show(
    &self,
    dialog: FileDialog,
    done: Callback<Option<PathBuf>>,
  ) -> Result<(), NoDialog> {
    assert_eq!(dialog.kind, FileDialogKind::Folder);
    done.call(Some(self.0.clone()));
    Ok(())
  }
}

fn state() -> State {
  STATE.get().expect("the app is built")
}

/// Waits until `check` is true, then says it passed.
fn expect(
  t: &mut TestWindows,
  says: &str,
  mut check: impl FnMut(&mut TestWindows) -> bool,
) {
  t.wait_until(says, |t| check(t));
  println!("PASS  {says}");
}

/// The open file's text starts with `start`.
fn showing(start: &str) -> impl FnMut(&mut TestWindows) -> bool + '_ {
  move |_| state().doc.get().starts_with(start)
}

/// A folder of files for the test, made empty.
fn folder() -> PathBuf {
  let dir = std::env::temp_dir()
    .join(format!("dovetail-files-self-test-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  std::fs::create_dir_all(&dir).expect("a folder for the test");
  // The second copy names its file from its working folder, which macOS
  // gives with links followed (`/private/var`, not `/var`), so the test
  // names its files the same way. Windows would add `\\?\` instead.
  if cfg!(unix) {
    std::fs::canonicalize(&dir).expect("the test's folder")
  } else {
    dir
  }
}

/// Starts this program again with `file`, named as this copy is, in
/// `dir`, and waits for it to end.
fn second_copy(
  name: &str,
  dir: &Path,
  file: &str,
) {
  let me = std::env::current_exe().expect("this program");
  let mut child = Command::new(me)
    .arg(format!("--copy-name={name}"))
    .arg(file)
    .current_dir(dir)
    .stdout(Stdio::null())
    .spawn()
    .expect("the second copy starts");
  // real time: the second copy is a real process.
  let give_up = Instant::now() + Duration::from_secs(20);
  loop {
    if let Some(status) = child.try_wait().expect("the second copy") {
      assert!(status.success(), "the second copy ended with {status}");
      break;
    }
    if Instant::now() > give_up {
      let _ = child.kill();
      panic!("the second copy did not end");
    }
    std::thread::sleep(Duration::from_millis(20));
  }
}

fn steps(
  t: &mut TestWindows,
  w: TestWindow,
  dir: &Path,
  name: &str,
) {
  let (a, b, picture) =
    (dir.join("a.txt"), dir.join("b.txt"), dir.join("c.png"));
  std::fs::write(&a, "Alpha\nfirst file\n").expect("a.txt");
  std::fs::write(&b, "Bravo\nsecond file\n").expect("b.txt");
  std::fs::write(&picture, [0x89, b'P', b'N', b'G']).expect("c.png");

  // Dropping.
  assert!(
    t.drag_files_over(w, label("Page"), std::slice::from_ref(&a)),
    "the page takes a text file"
  );
  // The description follows on the next rebuild, which may come a frame
  // after the drag (it did on Linux CI).
  expect(
    t,
    "assistive tools are told the files are over the page",
    |t| {
      t.find(w, role(Role::Group).label("Page"))
        .description()
        .is_some_and(|d| d.contains(&dovetail_testing::files_over()))
    },
  );
  t.files_left(w);
  assert!(t.drop_files(w, label("Page"), std::slice::from_ref(&a)));
  expect(t, "a text file dropped on the page opens", showing("Alpha"));
  assert!(
    !t.drop_files(w, label("Page"), std::slice::from_ref(&picture)),
    "the page refuses a picture"
  );
  expect(
    t,
    "a refused file leaves the page as it was",
    showing("Alpha"),
  );

  // A second copy, started in the folder with a relative path.
  second_copy(name, dir, "b.txt");
  println!("PASS  a second copy with a file ends");
  expect(t, "its file opens in this copy", showing("Bravo"));

  // The recent files.
  expect(t, "opened files are recent, newest first", |_| {
    state().recent.files() == [b.clone(), a.clone()]
  });
  let kept = std::fs::read_to_string(dir.join("recent.txt")).expect("kept");
  let lines: Vec<&str> = kept.lines().collect();
  assert_eq!(
    lines,
    [
      "dovetail-recent 1",
      b.to_str().expect("text"),
      a.to_str().expect("text")
    ]
  );
  println!("PASS  the recent files are kept in their file");
  t.click(w, role(Role::MenuItem).label("File"));
  t.click(w, role(Role::MenuItem).label("Open Recent"));
  let folder = dir.display().to_string();
  t.click(w, role(Role::MenuItem).label(format!("a.txt, in {folder}")));
  expect(
    t,
    "a recent file opens from File > Open Recent",
    showing("Alpha"),
  );
  t.click(w, role(Role::MenuItem).label("File"));
  t.click(w, role(Role::MenuItem).label("Open Recent"));
  t.click(w, role(Role::MenuItem).label("Clear Recent"));
  expect(t, "Clear Recent empties the list", |_| {
    state().recent.is_empty()
  });

  // A folder.
  set_file_dialogs(Some(Rc::new(ChooseFolder(dir.to_owned()))));
  t.click(w, role(Role::MenuItem).label("File"));
  t.click(w, role(Role::MenuItem).label("Open Folder..."));
  expect(t, "File > Open Folder lists the folder's text files", |t| {
    t.find_all(w, role(Role::Button).label("b.txt"))
      .len()
      == 1
      && t
        .find_all(w, role(Role::Button).label("c.png"))
        .is_empty()
  });
  t.click(w, role(Role::Button).label("b.txt"));
  expect(t, "a file in the folder opens", showing("Bravo"));
  set_file_dialogs(None);
}

pub fn run() -> ExitCode {
  let dir = folder();
  let recent: &'static Path =
    Box::leak(dir.join("recent.txt").into_boxed_path());
  RECENT_FILE.set(Some(recent));
  // This copy is the first for a name of its own.
  let name = format!("{}-self-test-{}", crate::APP, std::process::id());
  assert_eq!(
    dovetail::single_instance(Some(&name)),
    dovetail::Instance::First,
    "the first copy"
  );
  let mut t = TestWindows::new();
  let w = t.open(
    "Files self-test",
    (640.0, 480.0),
    dovetail::ui! {
      crate::Viewer {}
    },
  );
  // A failed check panics with what it waited for, and the program fails.
  steps(&mut t, w, &dir, &name);
  t.close(w);
  let _ = std::fs::remove_dir_all(&dir);
  println!("PASS  files reach the viewer from outside it");
  ExitCode::SUCCESS
}
