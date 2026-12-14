//! Undo and redo: edits made through commands are kept so they can be
//! taken back and done again.

use std::rc::Rc;

use dovetail::{Signal, create_signal};
use dovetail_locale::tr;

use crate::commands::Commands;

struct Step {
  name: String,
  undo: Rc<dyn Fn()>,
  redo: Rc<dyn Fn()>,
  /// What later edits with the same key join (M26).
  join: Option<String>,
}

/// The steps behind the signal. (A wrapper, so the handle can derive its
/// traits.)
pub struct Steps {
  done: Vec<Step>,
  undone: Vec<Step>,
  limit: usize,
  /// The last step may be joined: nothing was undone, redone or sealed
  /// since it was done.
  open: bool,
}

impl std::fmt::Debug for Steps {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    write!(
      f,
      "History({} done, {} undone)",
      self.done.len(),
      self.undone.len()
    )
  }
}

/// An undo history: each edit is done through it, and kept so it can be
/// undone and redone. It is a small handle that can be copied into
/// closures.
///
/// Components that show it (such as the Undo menu item) are built again
/// when it changes.
///
/// An edit done through the history, then undone and redone:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Role, View, use_state};
/// use dovetail_commands::History;
/// use dovetail_controls::{Button, Column, Text};
/// use dovetail_macros::{component, ui};
/// use dovetail_testing::{TestUi, role, text};
///
/// #[component]
/// fn Name() -> View {
///   let name = use_state(|| "Ann".to_string());
///   let history = use_state(History::new).get();
///   let rename = move |()| {
///     let set = move || name.set("Bob".into());
///     let back = move || name.set("Ann".into());
///     history.apply("Rename", set, back);
///   };
///   ui! {
///     Column {
///       Text { value: name.get() }
///       Button { text: "Rename", on_click: rename }
///       Button { text: "Undo", on_click: move |()| { history.undo(); } }
///       Button { text: "Redo", on_click: move |()| { history.redo(); } }
///     }
///   }
/// }
///
/// let mut ui = TestUi::new(ui! { Name {} });
/// ui.click(role(Role::Button).label("Rename"));
/// assert!(ui.has(text("Bob")));
/// ui.click(role(Role::Button).label("Undo"));
/// assert!(ui.has(text("Ann")));
/// ui.click(role(Role::Button).label("Redo"));
/// assert!(ui.has(text("Bob")));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct History(Signal<Steps>);

impl Default for History {
  fn default() -> Self {
    Self::new()
  }
}

impl History {
  /// An empty history that keeps the last 1,000 edits.
  pub fn new() -> History {
    History(create_signal(Steps {
      done: Vec::new(),
      undone: Vec::new(),
      limit: 1000,
      open: false,
    }))
  }

  /// Does an edit now, and keeps it: `redo` makes the change, and `undo`
  /// takes it back. `name` says what it was, as in "Undo Add item". Doing
  /// an edit forgets what was undone before.
  pub fn apply(
    self,
    name: impl Into<String>,
    redo: impl Fn() + 'static,
    undo: impl Fn() + 'static,
  ) {
    redo();
    let step = Step {
      name: name.into(),
      undo: Rc::new(undo),
      redo: Rc::new(redo),
      join: None,
    };
    self.0.update(|s| {
      s.undone.clear();
      s.done.push(step);
      s.open = false;
      if s.done.len() > s.limit {
        s.done.remove(0);
      }
    });
  }

  /// Does an edit now, as [`History::apply`] does, but joins it to the
  /// last step when that was done with the same `key` and nothing was
  /// undone, redone or sealed since (M26): a run of typing undoes as one
  /// step. The joined step keeps the first edit's `undo` and takes this
  /// edit's `redo`, so both must set the whole state, as snapshots do.
  pub fn apply_joined(
    self,
    name: impl Into<String>,
    key: &str,
    redo: impl Fn() + 'static,
    undo: impl Fn() + 'static,
  ) {
    redo();
    let redo: Rc<dyn Fn()> = Rc::new(redo);
    let name = name.into();
    self.0.update(|s| {
      s.undone.clear();
      match s.done.last_mut() {
        Some(last) if s.open && last.join.as_deref() == Some(key) => {
          last.redo = redo;
        },
        _ => {
          s.done.push(Step {
            name,
            undo: Rc::new(undo),
            redo,
            join: Some(key.to_owned()),
          });
          if s.done.len() > s.limit {
            s.done.remove(0);
          }
        },
      }
      s.open = true;
    });
  }

  /// Ends the run of joined edits, so the next starts a step of its own,
  /// as when the caret moves between bursts of typing (M26).
  pub fn seal(self) {
    if self.0.map(|s| s.open) {
      self.0.update(|s| s.open = false);
    }
  }

  /// Takes back the last edit. Returns whether there was one.
  pub fn undo(self) -> bool {
    let mut step = None;
    self.0.update(|s| step = s.done.pop());
    let Some(step) = step else {
      return false;
    };
    // The edit runs outside the history, as it changes other state.
    (step.undo)();
    self.0.update(|s| {
      s.undone.push(step);
      s.open = false;
    });
    true
  }

  /// Does the last undone edit again. Returns whether there was one.
  pub fn redo(self) -> bool {
    let mut step = None;
    self.0.update(|s| step = s.undone.pop());
    let Some(step) = step else {
      return false;
    };
    (step.redo)();
    self.0.update(|s| {
      s.done.push(step);
      s.open = false;
    });
    true
  }

  /// True when there is an edit to undo.
  pub fn can_undo(self) -> bool {
    self.0.map(|s| !s.done.is_empty())
  }

  /// True when there is an edit to redo.
  pub fn can_redo(self) -> bool {
    self.0.map(|s| !s.undone.is_empty())
  }

  /// The name of the edit Undo would take back.
  pub fn undo_name(self) -> Option<String> {
    self
      .0
      .map(|s| s.done.last().map(|e| e.name.clone()))
  }

  /// The name of the edit Redo would do again.
  pub fn redo_name(self) -> Option<String> {
    self
      .0
      .map(|s| s.undone.last().map(|e| e.name.clone()))
  }

  /// Forgets every edit, as after saving a new document.
  pub fn clear(self) {
    self.0.update(|s| {
      s.done.clear();
      s.undone.clear();
    });
  }

  /// Defines Undo (`edit.undo`, Mod+Z) and Redo (`edit.redo`: Mod+Shift+Z
  /// on macOS, Mod+Y elsewhere) for this history, each enabled only when
  /// there is something to undo or redo.
  pub fn add_commands(
    self,
    commands: Commands,
  ) -> Commands {
    let redo_key = if cfg!(target_os = "macos") {
      "Mod+Shift+Z"
    } else {
      "Mod+Y"
    };
    // Named in the locale where they are shown.
    let undo_name = || tr!("command-undo");
    let redo_name = || tr!("command-redo");
    commands
      .define("edit.undo", undo_name(), Some("Mod+Z"), move || {
        self.undo();
      })
      .named_by("edit.undo", undo_name)
      .enabled_when("edit.undo", move || self.can_undo())
      .define("edit.redo", redo_name(), Some(redo_key), move || {
        self.redo();
      })
      .named_by("edit.redo", redo_name)
      .enabled_when("edit.redo", move || self.can_redo())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn edits_through_commands_undo_and_redo() {
    let (_tree, (list, history, commands)) = crate::owned(|| {
      let list = create_signal(Vec::<String>::new());
      let history = History::new();
      let commands = history.add_commands(Commands::new());
      (list, history, commands)
    });
    let add = move |item: &'static str| {
      history.apply(
        format!("Add {item}"),
        move || list.update(|l| l.push(item.to_owned())),
        move || {
          list.update(|l| {
            l.pop();
          })
        },
      );
    };
    assert!(!commands.is_enabled("edit.undo"), "nothing to undo yet");
    add("milk");
    add("eggs");
    assert_eq!(list.get(), ["milk", "eggs"]);
    assert_eq!(history.undo_name().as_deref(), Some("Add eggs"));

    assert!(commands.run("edit.undo"));
    assert_eq!(list.get(), ["milk"]);
    assert!(commands.is_enabled("edit.redo"));
    assert_eq!(history.redo_name().as_deref(), Some("Add eggs"));

    assert!(commands.run("edit.undo"));
    assert!(list.get().is_empty());
    assert!(!commands.run("edit.undo"), "disabled with nothing left");

    assert!(commands.run("edit.redo"));
    assert!(commands.run("edit.redo"));
    assert_eq!(list.get(), ["milk", "eggs"]);
    assert!(!commands.is_enabled("edit.redo"));

    // A new edit after an undo forgets what was undone.
    commands.run("edit.undo");
    add("bread");
    assert_eq!(list.get(), ["milk", "bread"]);
    assert!(!history.can_redo());
    history.clear();
    assert!(!history.can_undo());
  }

  #[test]
  fn joined_edits_undo_as_one_step_until_sealed() {
    let (_tree, (text, history)) =
      crate::owned(|| (create_signal(String::new()), History::new()));
    let type_ = move |c: char| {
      let before = text.get();
      let after = format!("{before}{c}");
      history.apply_joined(
        "Typing",
        "typing",
        move || text.set(after.clone()),
        move || text.set(before.clone()),
      );
    };
    type_('a');
    type_('b');
    type_('c');
    assert_eq!(text.get(), "abc");
    assert!(history.undo());
    assert_eq!(text.get(), "", "one step");
    assert!(history.redo());
    assert_eq!(text.get(), "abc", "redo sets the whole run");
    // After a redo, typing starts a new step.
    type_('d');
    history.seal();
    type_('e');
    history.undo();
    assert_eq!(text.get(), "abcd");
    history.undo();
    assert_eq!(text.get(), "abc");
  }
}
