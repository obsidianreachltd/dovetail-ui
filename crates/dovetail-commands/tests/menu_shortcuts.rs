//! A menu shortcut is the window's key first. On macOS the system menu bar
//! hands a shortcut's key back to the window as `MenuKey::key_event`
//! before it runs the command, so a focused text field uses Command+Z for
//! its own typing, as it uses Ctrl+Z on the other systems. With `TestUi`:
//! no window or GPU.

extern crate dovetail_core as dovetail;

use std::cell::Cell;
use std::rc::Rc;

use dovetail::{KeyEvent, Role, View, use_state};
use dovetail_commands::{CommandScope, Commands, Shortcut};
use dovetail_controls::{Column, Text, TextField};
use dovetail_macros::{component, ui};
use dovetail_testing::{TestUi, role, text};

thread_local! {
  static UNDONE: Rc<Cell<u32>> = Rc::new(Cell::new(0));
}

#[component]
fn Editor() -> View {
  let commands = use_state(|| {
    let undone = UNDONE.with(Rc::clone);
    Commands::new().define("edit.undo", "Undo", Some("Mod+Z"), move || {
      undone.set(undone.get() + 1)
    })
  })
  .get();
  let name = use_state(String::new);
  ui! {
    CommandScope {
      commands: commands,
      Column {
        TextField { value: name.get(), on_change: move |v| name.set(v), label: "Name" }
        Text { value: format!("name [{}]", name.get()) }
      }
    }
  }
}

/// The press the menu bar hands back for Undo's shortcut.
fn menu_undo() -> KeyEvent {
  Shortcut::parse("Mod+Z")
    .expect("a shortcut")
    .menu_key()
    .key_event()
    .expect("a key")
}

#[test]
fn a_menu_shortcut_undoes_the_typing_in_a_focused_text_field() {
  let mut ui = TestUi::new(ui! { Editor {} });
  let undone = UNDONE.with(Rc::clone);

  // With nothing focused, the shortcut runs the command.
  assert!(ui.press(menu_undo()), "used");
  assert_eq!(undone.get(), 1);

  // In a focused text field it undoes the typing, and the document's Undo
  // does not run.
  ui.focus(role(Role::TextInput).label("Name"));
  ui.type_text("abc");
  assert!(ui.has(text("name [abc]")));
  assert!(ui.press(menu_undo()), "used by the field");
  assert!(!ui.has(text("name [abc]")), "the typing is undone");
  assert_eq!(undone.get(), 1, "the document's Undo did not run");
}
