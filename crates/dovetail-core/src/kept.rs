//! Settings that last (M34, decision D0041): the user's choices, such as
//! a theme or a unit, kept as named values in a text file and read again
//! on the next run.
//!
//! The file is plain text, so a person can read and mend it:
//!
//! ```text
//! dovetail-settings 1
//! shortcut.plant.add = Mod+Shift+G
//! theme = dark
//! ```
//!
//! - Names are made of letters, digits, `.`, `-` and `_`, and are kept in
//!   order of name.
//! - A value is the rest of the line after `=`, trimmed. A line break and
//!   a backslash are written `\n` and `\\`.
//! - Blank lines and lines that start with `#` are skipped.
//!
//! [`Settings`] is the store. [`Setting`] is a handle to one value, with
//! a default.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use crate::files::KeepFileError;
use crate::reactive::{self, ComponentId, Signal};
use crate::task::Task;
use crate::view::Callback;

/// The first line of a settings file, with its version.
const HEADER: &str = "dovetail-settings 1";

/// A line of a settings file that could not be read, and was skipped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrongLine {
  /// The line, counting from 1.
  pub line: usize,
  /// What was wrong.
  pub message: String,
}

/// Why some of a settings file could not be read. The lines that could
/// be read are kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsReadError {
  /// Each line that was skipped, in order.
  pub lines: Vec<WrongLine>,
}

impl fmt::Display for SettingsReadError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    for (i, wrong) in self.lines.iter().enumerate() {
      if i > 0 {
        f.write_str("; ")?;
      }
      write!(f, "line {}: {}", wrong.line, wrong.message)?;
    }
    Ok(())
  }
}

impl std::error::Error for SettingsReadError {}

/// True when `name` can be kept: not empty, and made of letters, digits,
/// `.`, `-` and `_`.
fn is_name(name: &str) -> bool {
  !name.is_empty()
    && name
      .chars()
      .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// `value` as it is written in the file.
fn escape(value: &str) -> String {
  let mut out = String::with_capacity(value.len());
  for c in value.chars() {
    match c {
      '\\' => out.push_str("\\\\"),
      '\n' => out.push_str("\\n"),
      c => out.push(c),
    }
  }
  out
}

/// A value as it was written in the file, or what is wrong with it.
fn unescape(text: &str) -> Result<String, String> {
  let mut out = String::with_capacity(text.len());
  let mut chars = text.chars();
  while let Some(c) = chars.next() {
    if c != '\\' {
      out.push(c);
      continue;
    }
    match chars.next() {
      Some('\\') => out.push('\\'),
      Some('n') => out.push('\n'),
      Some(other) => return Err(format!("`\\{other}` is not an escape")),
      None => return Err("the value ends with a lone `\\`".to_owned()),
    }
  }
  Ok(out)
}

/// The values in `text`, and the lines that were skipped. Text without
/// the version line gives no values.
pub(crate) fn read(text: &str) -> (BTreeMap<String, String>, Vec<WrongLine>) {
  let mut values = BTreeMap::new();
  let mut wrong = Vec::new();
  let mut lines = text.lines().enumerate();
  let first = lines
    .next()
    .map(|(_, l)| l.trim_start_matches('\u{feff}'));
  if first.map(str::trim) != Some(HEADER) {
    wrong.push(WrongLine {
      line: 1,
      message: format!("the first line is not `{HEADER}`"),
    });
    return (values, wrong);
  }
  for (index, line) in lines {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
      continue;
    }
    let mut skip = |message: String| {
      wrong.push(WrongLine { line: index + 1, message });
    };
    let Some((name, value)) = line.split_once('=') else {
      skip("there is no `=`".to_owned());
      continue;
    };
    let name = name.trim();
    if !is_name(name) {
      skip(format!(
        "`{name}` is not a name: use letters, digits, `.`, `-` and `_`"
      ));
      continue;
    }
    match unescape(value.trim()) {
      Ok(value) => {
        values.insert(name.to_owned(), value);
      },
      Err(message) => skip(message),
    }
  }
  (values, wrong)
}

/// `values` as the text of a settings file.
pub(crate) fn write(values: &BTreeMap<String, String>) -> String {
  let mut out = format!("{HEADER}\n");
  for (name, value) in values {
    out.push_str(name);
    out.push_str(" = ");
    out.push_str(&escape(value));
    out.push('\n');
  }
  out
}

/// The names whose values differ between `a` and `b`, or that only one
/// has.
fn differing(
  a: &BTreeMap<String, String>,
  b: &BTreeMap<String, String>,
) -> BTreeSet<String> {
  let only_or_changed = |x: &BTreeMap<String, String>,
                         y: &BTreeMap<String, String>| {
    x.iter()
      .filter(|(name, value)| y.get(*name) != Some(*value))
      .map(|(name, _)| name.clone())
      .collect::<Vec<_>>()
  };
  let mut names: BTreeSet<String> = only_or_changed(a, b).into_iter().collect();
  names.extend(only_or_changed(b, a));
  names
}

#[derive(Default)]
struct Inner {
  values: BTreeMap<String, String>,
  /// The default of each [`Setting`], as text.
  defaults: BTreeMap<String, String>,
  /// The components that read each name while they built.
  readers: BTreeMap<String, BTreeSet<ComponentId>>,
  /// The file kept up to date, and the text last written to it.
  file: Option<(PathBuf, String)>,
  /// Why the file could not be written the last time.
  write_error: Option<Arc<std::io::Error>>,
  /// The timer that writes the file, while a change waits to be written.
  pending: Option<Task>,
  /// Writes a change still waiting if the program panics (M29).
  rescue: Option<crate::Rescue>,
}

impl Inner {
  /// Writes the file, if one is kept and its text changed.
  fn write(&mut self) {
    let text = write(&self.values);
    let Some((path, written)) = &mut self.file else {
      return;
    };
    if *written == text {
      return;
    }
    if let Some(dir) = path.parent() {
      let _ = std::fs::create_dir_all(dir);
    }
    match crate::files::write_whole(path, text.as_bytes()) {
      Ok(()) => {
        *written = text;
        self.write_error = None;
      },
      Err(e) => self.write_error = Some(Arc::new(e)),
    }
  }
}

impl Drop for Inner {
  /// A change still waiting to be written is written when the settings
  /// go, so it is not lost when the application closes.
  fn drop(&mut self) {
    if self.pending.take().is_some() {
      self.write();
    }
  }
}

type Shared = Rc<RefCell<Inner>>;

/// The user's settings, kept between runs as named values in a text file
/// (D0041). Values are text: a type is kept with its `Display` and read
/// back with its `FromStr`.
///
/// Make it while a component builds, once, with `use_state`, and give it
/// to the components that need it, for example with `provide_context`:
///
/// ```
/// use dovetail_core::{BuildContext, Component, Settings, Tree, View, use_state};
///
/// struct Zoom;
///
/// impl Component for Zoom {
///   type Props = ();
///
///   fn build(_: &(), _: &mut BuildContext<'_>) -> View {
///     let settings = use_state(|| {
///       let settings = Settings::new();
///       // An application keeps its file in `settings_dir("my-app")`.
///       let file = std::env::temp_dir().join("dovetail-doc-zoom.txt");
///       let _ = std::fs::remove_file(&file);
///       if let Err(e) = settings.keep_in_file(file) {
///         eprintln!("some settings could not be read: {e}");
///       }
///       settings
///     })
///     .get();
///     let zoom = settings.setting("zoom", 100);
///     let zoom_in = move |_: ()| zoom.set(zoom.get() + 10);
///     let _ = zoom_in;
///     View::text(format!("Zoom: {}%", zoom.get()))
///   }
/// }
///
/// let mut tree = Tree::new();
/// tree.mount(View::component::<Zoom>(()));
/// assert_eq!(tree.output(tree.root().unwrap()), Some(&View::text("Zoom: 100%")));
/// ```
///
/// It is a small handle that can be copied into closures. A component
/// that reads a value while it builds is built again when that value
/// changes, and not when another does. Changes are written together, once
/// the event that made them has been handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings(Signal<Shared>);

impl Settings {
  /// No values, and no file. Made while a component builds, they belong
  /// to it, as all state does. Made while none builds, such as in a test,
  /// they belong to no component and last until the thread ends (D0050).
  pub fn new() -> Settings {
    Settings(reactive::create_signal_anywhere(Shared::default()))
  }

  fn shared(self) -> Shared {
    self.0.get_untracked()
  }

  /// Reads the values kept in `path`, if the file is there, and from then
  /// on writes them there whenever one changes. The file's values replace
  /// any set before. A file that cannot be read gives no values, and is
  /// left as it is until a value changes.
  ///
  /// # Errors
  ///
  /// [`KeepFileError::Io`] when the file is there but cannot be read, and
  /// [`KeepFileError::Format`] when some of its lines are wrong. Those
  /// lines are skipped and the others kept. A file that is missing is not
  /// an error.
  pub fn keep_in_file(
    self,
    path: impl Into<PathBuf>,
  ) -> Result<(), KeepFileError<SettingsReadError>> {
    let path = path.into();
    let shared = self.shared();
    let (result, values, written) = match crate::files::read_kept(&path) {
      Ok(None) => (Ok(()), Some(BTreeMap::new()), String::new()),
      Ok(Some(text)) => {
        let (values, lines) = read(&text);
        if lines.is_empty() {
          (Ok(()), Some(values), text)
        } else {
          let error = KeepFileError::Format(SettingsReadError { lines });
          (Err(error), Some(values), String::new())
        }
      },
      Err(e) => (Err(e), None, String::new()),
    };
    let changed = {
      let mut inner = shared.borrow_mut();
      let changed = values.map_or_else(BTreeSet::new, |values| {
        let old = std::mem::replace(&mut inner.values, values);
        differing(&old, &inner.values)
      });
      inner.file = Some((path, written));
      if inner.rescue.is_none() {
        let weak = Rc::downgrade(&shared);
        inner.rescue = Some(crate::on_panic(move || {
          let shared = weak.upgrade()?;
          let mut inner = shared.try_borrow_mut().ok()?;
          inner.pending.take()?;
          inner.write();
          Some(match &inner.write_error {
            None => "a change to the settings was written".to_owned(),
            Some(e) => {
              format!("a change to the settings could not be written: {e}")
            },
          })
        }));
      }
      changed
    };
    self.mark_readers(&shared, &changed);
    result
  }

  /// Marks the readers of `names` to be built again.
  fn mark_readers(
    self,
    shared: &Shared,
    names: &BTreeSet<String>,
  ) {
    let ids: BTreeSet<ComponentId> = {
      let mut inner = shared.borrow_mut();
      names
        .iter()
        .filter_map(|name| inner.readers.remove(name))
        .flatten()
        .collect()
    };
    if !ids.is_empty() {
      reactive::mark(ids);
    }
  }

  /// The text kept as `name`, making the component that builds a reader
  /// of it.
  fn text(
    shared: &Shared,
    name: &str,
  ) -> Option<String> {
    let mut inner = shared.borrow_mut();
    if let Some(id) = reactive::current() {
      inner
        .readers
        .entry(name.to_owned())
        .or_default()
        .insert(id);
    }
    inner.values.get(name).cloned()
  }

  /// The value kept as `name`, or `None` when there is none or it does
  /// not read as a `T`. Read while a component builds, it builds the
  /// component again when this value changes.
  pub fn get<T: FromStr>(
    self,
    name: &str,
  ) -> Option<T> {
    Self::text(&self.shared(), name)?.parse().ok()
  }

  /// Keeps `value` as `name`, and writes the file once the event being
  /// handled is done.
  ///
  /// # Panics
  ///
  /// If `name` is not made of letters, digits, `.`, `-` and `_`. Names are
  /// written in the program, so this is a mistake in it.
  pub fn set(
    self,
    name: &str,
    value: impl fmt::Display,
  ) {
    assert!(
      is_name(name),
      "`{name}` cannot be a setting's name: use letters, digits, `.`, `-` \
       and `_`"
    );
    let value = value.to_string();
    let shared = self.shared();
    {
      let mut inner = shared.borrow_mut();
      if inner.values.get(name) == Some(&value) {
        return;
      }
      inner.values.insert(name.to_owned(), value);
    }
    self.changed(&shared, name);
  }

  /// Takes away the value kept as `name`, if there is one.
  pub fn remove(
    self,
    name: &str,
  ) {
    let shared = self.shared();
    if shared.borrow_mut().values.remove(name).is_some() {
      self.changed(&shared, name);
    }
  }

  /// The names kept that start with `prefix`, in order, such as every
  /// name that starts with `"shortcut."`. It does not make the component
  /// that builds a reader.
  pub fn names(
    self,
    prefix: &str,
  ) -> Vec<String> {
    self
      .shared()
      .borrow()
      .values
      .keys()
      .filter(|name| name.starts_with(prefix))
      .cloned()
      .collect()
  }

  /// A handle to the setting kept as `name`, which gives `default` when
  /// nothing is kept, or what is kept does not read as a `T`. `T` must
  /// read back what it writes.
  ///
  /// # Panics
  ///
  /// If `name` is not a name, as for [`set`](Self::set).
  pub fn setting<T: FromStr + fmt::Display>(
    self,
    name: &'static str,
    default: T,
  ) -> Setting<T> {
    assert!(
      is_name(name),
      "`{name}` cannot be a setting's name: use letters, digits, `.`, `-` \
       and `_`"
    );
    self
      .shared()
      .borrow_mut()
      .defaults
      .insert(name.to_owned(), default.to_string());
    Setting { settings: self, name, _type: PhantomData }
  }

  /// Why the file kept with [`keep_in_file`](Self::keep_in_file) could not
  /// be written the last time it was, if it could not. It is tried again
  /// when a value next changes.
  pub fn write_error(self) -> Option<Arc<std::io::Error>> {
    self.shared().borrow().write_error.clone()
  }

  /// Writes the file now, if a change is waiting, rather than once the
  /// event being handled is done. Tests without a window use it.
  pub fn flush(self) {
    let shared = self.shared();
    let pending = shared.borrow_mut().pending.take();
    if let Some(task) = pending {
      task.cancel();
    }
    shared.borrow_mut().write();
  }

  /// The values as the text of a settings file.
  pub fn to_text(self) -> String {
    write(&self.shared().borrow().values)
  }

  /// Builds the readers of `name` again, and writes the file soon.
  fn changed(
    self,
    shared: &Shared,
    name: &str,
  ) {
    self.mark_readers(shared, &BTreeSet::from([name.to_owned()]));
    let waiting = {
      let inner = shared.borrow();
      inner.file.is_none() || inner.pending.is_some()
    };
    if waiting {
      return;
    }
    let weak: Weak<RefCell<Inner>> = Rc::downgrade(shared);
    // With no owner (D0046): the settings outlive the component whose
    // handler changed them, so the write must not end with it. Holding
    // only a weak pointer, the timer does nothing once the settings go.
    let task = reactive::with_owner(None, || {
      Task::after(
        Duration::ZERO,
        Callback::new(move |()| {
          if let Some(shared) = weak.upgrade() {
            let mut inner = shared.borrow_mut();
            inner.pending = None;
            inner.write();
          }
        }),
      )
    });
    shared.borrow_mut().pending = Some(task);
  }
}

impl Default for Settings {
  /// The same as [`Settings::new`].
  ///
  /// # Panics
  ///
  /// If no component is building, as for all state.
  fn default() -> Settings {
    Settings::new()
  }
}

/// A handle to one setting, made with [`Settings::setting`]: the value
/// kept, or its default. It can be copied into closures, like a signal.
pub struct Setting<T> {
  settings: Settings,
  name: &'static str,
  _type: PhantomData<fn() -> T>,
}

impl<T> Clone for Setting<T> {
  fn clone(&self) -> Self {
    *self
  }
}

impl<T> Copy for Setting<T> {}

impl<T> PartialEq for Setting<T> {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    self.settings == other.settings && self.name == other.name
  }
}

impl<T> Eq for Setting<T> {}

impl<T> fmt::Debug for Setting<T> {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.debug_struct("Setting")
      .field("name", &self.name)
      .finish_non_exhaustive()
  }
}

impl<T: FromStr + fmt::Display> Setting<T> {
  /// The setting's name.
  pub fn name(self) -> &'static str {
    self.name
  }

  /// The value kept, or the default when nothing is kept or it does not
  /// read as a `T`. Read while a component builds, it builds the
  /// component again when this value changes.
  ///
  /// # Panics
  ///
  /// If the default does not read back as a `T`.
  pub fn get(self) -> T {
    let shared = self.settings.shared();
    if let Some(value) =
      Settings::text(&shared, self.name).and_then(|text| text.parse().ok())
    {
      return value;
    }
    let default = shared.borrow().defaults.get(self.name).cloned();
    default
      .and_then(|text| text.parse().ok())
      .unwrap_or_else(|| {
        panic!(
          "the default of the setting `{}` does not read back as it was \
           written",
          self.name
        )
      })
  }

  /// Keeps `value`, as [`Settings::set`] does.
  pub fn set(
    self,
    value: T,
  ) {
    self.settings.set(self.name, value);
  }

  /// Takes away the value kept, so the default is used again.
  pub fn reset(self) {
    self.settings.remove(self.name);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
      .iter()
      .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
      .collect()
  }

  #[test]
  fn values_are_read_back_as_written() {
    let kept = values(&[
      ("theme", "dark"),
      ("shortcut.plant.add", "Mod+Shift+G"),
      ("note", "two\nlines, a \\ and = signs"),
      ("größe", "Ünïcödé 文字"),
      ("empty", ""),
    ]);
    let text = write(&kept);
    let (back, wrong) = read(&text);
    assert_eq!(back, kept);
    assert!(wrong.is_empty(), "{wrong:?}");
  }

  #[test]
  fn the_file_is_in_order_of_name() {
    let text = write(&values(&[("b", "2"), ("a", "1"), ("a.b", "3")]));
    assert_eq!(text, "dovetail-settings 1\na = 1\na.b = 3\nb = 2\n");
  }

  #[test]
  fn values_are_trimmed_and_comments_and_blank_lines_skipped() {
    let text = "dovetail-settings 1\n\n# a comment\n  unit  =  mm  \r\n";
    let (back, wrong) = read(text);
    assert_eq!(back, values(&[("unit", "mm")]));
    assert!(wrong.is_empty());
  }

  #[test]
  fn wrong_lines_are_skipped_and_the_rest_kept() {
    let text = "dovetail-settings 1\n\
                theme = dark\n\
                no equals sign\n\
                bad name = x\n\
                bad.escape = a\\tb\n\
                lone = ends\\\n\
                unit = mm\n";
    let (back, wrong) = read(text);
    assert_eq!(back, values(&[("theme", "dark"), ("unit", "mm")]));
    let lines: Vec<usize> = wrong.iter().map(|w| w.line).collect();
    assert_eq!(lines, [3, 4, 5, 6]);
    let error = SettingsReadError { lines: wrong };
    assert!(
      error
        .to_string()
        .starts_with("line 3: there is no `=`; line 4: `bad name`"),
      "{error}"
    );
  }

  #[test]
  fn text_without_the_version_line_gives_no_values() {
    for text in [
      "theme 2\nshortcut plant.add Mod+G\n",
      "",
      "dovetail-settings 2\na = 1\n",
    ] {
      let (back, wrong) = read(text);
      assert!(back.is_empty(), "{text:?}");
      assert_eq!(wrong.len(), 1);
      assert_eq!(wrong[0].line, 1);
    }
  }

  #[test]
  fn a_byte_order_mark_is_allowed() {
    let (back, wrong) = read("\u{feff}dovetail-settings 1\na = 1\n");
    assert_eq!(back, values(&[("a", "1")]));
    assert!(wrong.is_empty());
  }

  #[test]
  fn names_are_letters_digits_dots_dashes_and_underscores() {
    for name in ["theme", "a.b-c_d", "Größe", "x1"] {
      assert!(is_name(name), "{name}");
    }
    for name in ["", "a b", "a=b", "a/b", "#a"] {
      assert!(!is_name(name), "{name}");
    }
  }
}
