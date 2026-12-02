//! Files from the system (M21, decision D0032): files dragged from other
//! programs, the files an application was started with, and files the
//! system asks a running application to open.
//!
//! - Files dragged from the system arrive as a drag of [`DroppedFiles`],
//!   which a drop handler reads with `DragData::get`, as it reads
//!   Dovetail's own drags.
//! - [`args`] gives the files and options an application was started
//!   with.
//! - [`on_open_files`] sets the handler for files the system asks the
//!   application to open while it runs: sent by a second copy, or, on
//!   macOS, opened from the Finder. The desktop crate queues them with
//!   [`open_files`] and hands them over with [`deliver_open_files`].

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Files dragged from the system onto a window, or dragged out of one to
/// the system. A drop handler reads them with `DragData::get`. Paths are
/// whole.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DroppedFiles(pub Vec<PathBuf>);

/// What assistive tools are told about a drop target while files from
/// another program are over it, after its own description (M21).
pub const FILES_OVER: &str = "Files are being dragged over it";

/// What an application was started with: its options, and its files made
/// whole against the folder it started in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Args {
  /// The folder the application started in.
  pub folder: PathBuf,
  /// The words that start with `-`, such as `--verbose`, in order.
  /// Dovetail's own `--self-test` and the `-psn_…` macOS adds are left
  /// out.
  pub options: Vec<String>,
  /// The other words, as paths made whole against `folder`. Every word
  /// after `--` is a file, even one that starts with `-`.
  pub files: Vec<PathBuf>,
}

impl Args {
  /// Sorts `words`, the words after the program's name, started in
  /// `folder`.
  pub fn parse(
    folder: &Path,
    words: impl IntoIterator<Item = OsString>,
  ) -> Args {
    let mut args = Args {
      folder: folder.to_owned(),
      ..Args::default()
    };
    let mut only_files = false;
    for word in words {
      let text = word.to_string_lossy();
      if only_files {
        args.files.push(folder.join(&word));
      } else if text == "--" {
        only_files = true;
      } else if text == "--self-test" || text.starts_with("-psn_") {
        // Dovetail's and the system's, not the application's.
      } else if text.starts_with('-') && text.len() > 1 {
        args.options.push(text.into_owned());
      } else {
        args.files.push(folder.join(&word));
      }
    }
    args
  }

  /// True when `option`, such as `"--verbose"`, was given.
  pub fn has(
    &self,
    option: &str,
  ) -> bool {
    self.options.iter().any(|o| o == option)
  }
}

/// What this application was started with: its command line, without the
/// program's name, and the folder it started in.
pub fn args() -> Args {
  let folder = std::env::current_dir().unwrap_or_default();
  Args::parse(&folder, std::env::args_os().skip(1))
}

/// The folder for `app`'s settings in the user's settings folder, which
/// may not exist yet:
///
/// - Windows: `%APPDATA%\app`;
/// - macOS: `~/Library/Application Support/app`;
/// - Linux and others: `$XDG_CONFIG_HOME/app`, or `~/.config/app`.
///
/// `None` when the system does not say where the user's folders are.
pub fn settings_dir(app: &str) -> Option<PathBuf> {
  let var = |name: &str| {
    std::env::var_os(name)
      .filter(|v| !v.is_empty())
      .map(PathBuf::from)
  };
  let base = if cfg!(windows) {
    var("APPDATA")
  } else if cfg!(target_os = "macos") {
    var("HOME").map(|h| h.join("Library").join("Application Support"))
  } else {
    var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
  };
  Some(base?.join(app))
}

/// Adds a file to the system's list of recent files.
pub type SystemRecent = Rc<dyn Fn(&Path)>;

type OpenHandler = Rc<dyn Fn(Vec<PathBuf>)>;

thread_local! {
  static HANDLER: RefCell<Option<OpenHandler>> = const { RefCell::new(None) };
  static WAITING: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// Sets what is done with files the system asks the application to open
/// while it runs: files a second copy was started with, and on macOS
/// files opened from the Finder. Files that came before a handler was set
/// are kept, and given to it on the next turn of the event loop. Setting
/// it again replaces it, so a component can set it each time it builds.
pub fn on_open_files(handler: impl Fn(Vec<PathBuf>) + 'static) {
  HANDLER.with_borrow_mut(|h| *h = Some(Rc::new(handler)));
}

/// Removes the handler set with [`on_open_files`]. Files that come then
/// are kept until one is set.
pub fn clear_open_files_handler() {
  HANDLER.with_borrow_mut(|h| *h = None);
}

/// Queues `files` for the handler set with [`on_open_files`]. The desktop
/// crate calls it; [`deliver_open_files`] hands them over.
pub fn open_files(files: Vec<PathBuf>) {
  if !files.is_empty() {
    WAITING.with_borrow_mut(|w| w.extend(files));
  }
}

/// Gives the queued files to the handler, if one is set and files are
/// waiting. True when it did. Call it between events, not while
/// components build.
pub fn deliver_open_files() -> bool {
  let Some(handler) = HANDLER.with_borrow(Clone::clone) else {
    return false;
  };
  let files = WAITING.with_borrow_mut(std::mem::take);
  if files.is_empty() {
    return false;
  }
  handler(files);
  true
}

thread_local! {
  static SYSTEM_RECENT: RefCell<Option<SystemRecent>> = const { RefCell::new(None) };
}

/// Installs what adds files to the system's list of recent files (M21):
/// the desktop crate does, except in tests.
pub fn set_system_recent(recent: Option<SystemRecent>) {
  SYSTEM_RECENT.with_borrow_mut(|r| *r = recent);
}

/// Adds `path` to the system's list of recent files, where there is one:
/// the jump list on Windows, the Dock menu on macOS, and the file
/// managers' Recent on Linux.
pub fn add_to_system_recent(path: &Path) {
  if let Some(recent) = SYSTEM_RECENT.with_borrow(Clone::clone) {
    recent(path);
  }
}

#[cfg(test)]
mod tests {
  use std::cell::RefCell;
  use std::rc::Rc;

  use super::*;

  fn words(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
  }

  #[test]
  fn arguments_are_sorted_into_options_and_whole_paths() {
    let folder = Path::new("start");
    let args = Args::parse(
      folder,
      words(&[
        "--verbose",
        "a.txt",
        "--self-test",
        "-psn_0_12345",
        "sub dir/b é.txt",
        "-",
        "--",
        "--not-an-option",
      ]),
    );
    assert_eq!(args.options, ["--verbose"]);
    assert_eq!(
      args.files,
      [
        folder.join("a.txt"),
        folder.join("sub dir/b é.txt"),
        folder.join("-"),
        folder.join("--not-an-option"),
      ]
    );
    assert!(args.has("--verbose"));
    assert!(!args.has("--self-test"));
  }

  #[test]
  fn a_whole_path_is_kept() {
    let whole = std::env::temp_dir().join("x.txt");
    let args = Args::parse(Path::new("elsewhere"), [whole.clone().into()]);
    assert_eq!(args.files, [whole]);
  }

  #[test]
  fn files_wait_for_a_handler_and_are_given_once() {
    clear_open_files_handler();
    open_files(vec![PathBuf::from("one")]);
    assert!(!deliver_open_files());
    let got = Rc::new(RefCell::new(Vec::new()));
    let into = Rc::clone(&got);
    on_open_files(move |files| into.borrow_mut().extend(files));
    open_files(vec![PathBuf::from("two")]);
    assert!(deliver_open_files());
    assert!(!deliver_open_files());
    assert_eq!(
      *got.borrow(),
      [
        PathBuf::from("one"),
        PathBuf::from("two")
      ]
    );
    clear_open_files_handler();
  }
}
