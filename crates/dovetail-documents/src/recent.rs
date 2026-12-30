//! Recent files (M21, D0032): the files an application opened or saved,
//! newest first, kept between runs in its settings folder, and added to
//! the system's list as well.
//!
//! The list is text, one path to a line, after a header:
//!
//! ```text
//! dovetail-recent 1
//! C:\Users\ann\Documents\board.board
//! C:\Users\ann\Documents\old.board
//! ```

use std::path::{Path, PathBuf};

use dovetail::{Signal, create_signal};
use dovetail_commands::{MenuAction, MenuItem, MenuList};
use dovetail_locale::tr;

/// The first line of the saved list, with its version.
const HEADER: &str = "dovetail-recent 1";

/// The list, where it is kept, and how long it may be.
#[derive(Clone, Debug, PartialEq)]
struct Recent {
  files: Vec<PathBuf>,
  limit: usize,
  file: Option<PathBuf>,
}

/// An application's recent files, newest first, with no copies. It is a
/// small handle that can be copied into closures; components that read it
/// are built again when it changes.
///
/// Make it while a component builds:
/// `use_state(|| RecentFiles::new("my-app", 10)).get()`. Give it to a
/// document with [`DocumentFile::use_recent`](crate::DocumentFile::use_recent),
/// and show it with [`RecentFiles::menu`].
///
/// A list of two, kept only while the program runs:
///
/// ```
/// use std::path::{Path, PathBuf};
///
/// use dovetail_documents::RecentFiles;
///
/// # let (_tree, recent) =
/// #   dovetail_documents::owned(|| RecentFiles::kept_in(None, 2));
/// recent.add(Path::new("a.notes"));
/// recent.add(Path::new("b.notes"));
/// recent.add(Path::new("a.notes"));
/// recent.add(Path::new("c.notes"));
/// let files: Vec<PathBuf> = ["c.notes", "a.notes"].map(PathBuf::from).into();
/// assert_eq!(recent.files(), files);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecentFiles(Signal<Recent>);

impl RecentFiles {
  /// The recent files as menu items, made each time the menu opens (M21):
  /// up to ten files, numbered, each opened with `on_open`, then Clear
  /// Recent. A file that no longer exists is shown as missing, and cannot
  /// be chosen. With no files, one greyed-out item says so. Each file's
  /// item is read out with its name and folder.
  ///
  /// Add it to a menu with `Menu::list`: the File menu itself, or an Open
  /// Recent submenu of it, with `Menu::submenu`.
  pub fn menu(
    self,
    on_open: impl Fn(PathBuf) + 'static,
  ) -> MenuList {
    recent_files_menu(self, on_open)
  }

  /// The recent files of `app`, kept in `recent.txt` in its settings
  /// folder (`dovetail_core::settings_dir`), at most `limit` of them.
  ///
  /// # Panics
  ///
  /// If no component is building, as for all state.
  pub fn new(
    app: &str,
    limit: usize,
  ) -> RecentFiles {
    let file = dovetail::settings_dir(app).map(|d| d.join("recent.txt"));
    RecentFiles::kept_in(file, limit)
  }

  /// Recent files kept in `file`, or only while the program runs with
  /// `None`, at most `limit` of them. The list is read from the file now.
  ///
  /// # Panics
  ///
  /// If no component is building, as for all state.
  pub fn kept_in(
    file: Option<PathBuf>,
    limit: usize,
  ) -> RecentFiles {
    let mut files = file
      .as_deref()
      .and_then(|f| std::fs::read_to_string(f).ok())
      .map(|text| read(&text))
      .unwrap_or_default();
    files.truncate(limit);
    RecentFiles(create_signal(Recent { files, limit, file }))
  }

  /// The files, newest first.
  pub fn files(self) -> Vec<PathBuf> {
    self.0.map(|r| r.files.clone())
  }

  /// True when there are none.
  pub fn is_empty(self) -> bool {
    self.0.map(|r| r.files.is_empty())
  }

  /// Puts `path` first, taking it out from further down, adds it to the
  /// system's list, and keeps the list.
  pub fn add(
    self,
    path: &Path,
  ) {
    self.change(|files, limit| {
      files.retain(|f| f != path);
      files.insert(0, path.to_owned());
      files.truncate(limit);
    });
    dovetail::add_to_system_recent(path);
  }

  /// Takes `path` out of the list.
  pub fn remove(
    self,
    path: &Path,
  ) {
    self.change(|files, _| files.retain(|f| f != path));
  }

  /// Takes out the files that no longer exist.
  pub fn remove_missing(self) {
    self.change(|files, _| files.retain(|f| f.exists()));
  }

  /// Empties the list. The system's own list is left as it is.
  pub fn clear(self) {
    self.change(|files, _| files.clear());
  }

  fn change(
    self,
    edit: impl FnOnce(&mut Vec<PathBuf>, usize),
  ) {
    let before = self.files();
    self.0.update(|r| edit(&mut r.files, r.limit));
    if self.files() != before {
      self.keep();
    }
  }

  /// Writes the list to its file, if it has one. A list that cannot be
  /// written is still right while the program runs.
  fn keep(self) {
    let (file, text) = self.0.map(|r| (r.file.clone(), write(&r.files)));
    if let Some(file) = file {
      let written = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| dovetail::write_whole(&file, text.as_bytes()));
      if let Err(e) = written {
        dovetail::warning!(
          "documents",
          "the recent files could not be kept: {e}"
        );
      }
    }
  }
}

/// The saved list as text.
fn write(files: &[PathBuf]) -> String {
  let mut text = format!("{HEADER}\n");
  // A path that is not text, or that has a line break, cannot be kept on
  // a line of its own, and is left out.
  for path in files.iter().filter_map(|f| f.to_str()) {
    if !path.contains(['\n', '\r']) {
      text.push_str(path);
      text.push('\n');
    }
  }
  text
}

/// The files in saved text, or none if it is not a list this version
/// wrote.
fn read(text: &str) -> Vec<PathBuf> {
  let mut lines = text.lines();
  if lines.next() != Some(HEADER) {
    return Vec::new();
  }
  let mut files: Vec<PathBuf> = Vec::new();
  for line in lines.filter(|l| !l.is_empty()) {
    let path = PathBuf::from(line);
    if !files.contains(&path) {
      files.push(path);
    }
  }
  files
}

/// How many recent files a menu shows.
pub const MENU_FILES: usize = 10;

fn recent_files_menu(
  recent: RecentFiles,
  on_open: impl Fn(PathBuf) + 'static,
) -> MenuList {
  let on_open = std::rc::Rc::new(on_open);
  MenuList::new(move || {
    let files = recent.files();
    if files.is_empty() {
      return vec![MenuItem::Action(
        MenuAction::new(tr!("recent-none"), |()| {}).enabled(false),
      )];
    }
    let mut items: Vec<MenuItem> = files
      .into_iter()
      .take(MENU_FILES)
      .enumerate()
      .map(|(i, path)| {
        let name = path.file_name().map_or_else(
          || path.display().to_string(),
          |n| n.to_string_lossy().into_owned(),
        );
        let folder = path
          .parent()
          .map(|p| p.display().to_string())
          .unwrap_or_default();
        let exists = path.exists();
        let number = i + 1;
        let (text, label) = if exists {
          (
            tr!("recent-file", number = number, name = &name),
            tr!("recent-file.label", name = &name, folder = &folder),
          )
        } else {
          (
            tr!("recent-missing", number = number, name = &name),
            tr!("recent-missing.label", name = &name, folder = &folder),
          )
        };
        let on_open = std::rc::Rc::clone(&on_open);
        MenuItem::Action(
          MenuAction::new(text, move |()| on_open(path.clone()))
            .label(label)
            .enabled(exists),
        )
      })
      .collect();
    items.push(MenuItem::Separator);
    items.push(MenuItem::Action(MenuAction::new(
      tr!("recent-clear"),
      move |()| {
        recent.clear();
      },
    )));
    items
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_list_is_read_back_as_written() {
    let files = vec![
      PathBuf::from("/a/one.board"),
      PathBuf::from("C:\\b é\\two.board"),
    ];
    assert_eq!(read(&write(&files)), files);
  }

  #[test]
  fn a_damaged_or_foreign_list_is_empty() {
    assert!(read("").is_empty());
    assert!(read("something else\n/a\n").is_empty());
    assert!(read("dovetail-recent 2\n/a\n").is_empty());
  }

  #[test]
  fn copies_and_blank_lines_are_left_out() {
    assert_eq!(
      read("dovetail-recent 1\n/a\n\n/b\n/a\n"),
      [PathBuf::from("/a"), PathBuf::from("/b")]
    );
  }

  #[test]
  fn lines_that_cannot_be_kept_are_left_out() {
    let text = write(&[
      PathBuf::from("ok"),
      PathBuf::from("two\nlines"),
    ]);
    assert_eq!(text, "dovetail-recent 1\nok\n");
  }
}
