//! A menu that opens from the keyboard under a pointer that has not moved
//! (D0062): the keys choose, and the pointer takes over once it moves.

extern crate dovetail_core as dovetail;

use dovetail::{Modifiers, NamedKey, Point, Role, Signal, View, use_state};
use dovetail_commands::{
  CommandScope, Commands, ContextMenu, Menu, MenuBar, MenuItem, ToolPalette,
};
use dovetail_controls::{Button, Column, Text};
use dovetail_macros::{component, ui};
use dovetail_testing::{Find, TestUi, label, role, text};

/// Commands that write their names in `ran`.
fn commands(ran: Signal<String>) -> Commands {
  let mut commands = Commands::new();
  for name in ["One", "Two", "Three"] {
    commands = commands.define(name, name, None, move || ran.set(name.into()));
  }
  for name in ["Pen", "Brush", "Chalk"] {
    commands = commands.define_choice(name, "tools", name, None, move || {
      ran.set(name.into());
    });
  }
  commands
}

#[component]
fn App() -> View {
  let ran = use_state(|| "nothing".to_string());
  let commands = use_state(|| commands(ran)).get();
  let names = ["One", "Two", "Three"].map(String::from);
  let menu = names
    .iter()
    .fold(Menu::new("File"), |menu, name| menu.command(name));
  ui! {
    CommandScope {
      commands: commands,
      Column {
        MenuBar { commands: commands, menus: vec![menu] }
        ToolPalette {
          commands: commands,
          tools: vec![["Pen", "Brush", "Chalk"].map(String::from).to_vec()],
          columns: Some(1),
        }
        ContextMenu {
          commands: commands,
          items: names.map(MenuItem::Command).to_vec(),
          Button { text: "Inside" }
        }
        Text { value: format!("ran {}", ran.get()) }
      }
    }
  }
}

fn start() -> TestUi {
  TestUi::new(ui! { App {} })
}

/// Opens a menu with `open`, to learn where `item` is, closes it, and rests
/// the pointer there before opening it again.
fn open_under_pointer(
  ui: &mut TestUi,
  item: Find,
  open: impl Fn(&mut TestUi),
) -> Point {
  open(ui);
  let at = ui.find(item.clone()).centre();
  ui.key(NamedKey::Escape);
  assert!(!ui.has(item.clone()), "closed");
  ui.move_to(at, Modifiers::default());
  open(ui);
  assert_eq!(ui.find(item).centre(), at, "it opened under the pointer");
  at
}

fn nudge(
  ui: &mut TestUi,
  at: Point,
) {
  ui.move_to((at.x + 1.0, at.y), Modifiers::default());
}

fn open_context_menu(ui: &mut TestUi) {
  ui.focus(label("Inside"));
  ui.key(NamedKey::ContextMenu);
}

#[test]
fn enter_runs_nothing_in_a_context_menu_with_no_item_highlighted() {
  let mut ui = start();
  let three = role(Role::MenuItem).label("Three");
  open_under_pointer(&mut ui, three, open_context_menu);
  ui.key(NamedKey::Enter);
  assert!(ui.has(text("ran nothing")), "{}", ui.describe());
}

#[test]
fn the_keys_choose_in_a_context_menu_until_the_pointer_moves() {
  let mut ui = start();
  let three = role(Role::MenuItem).label("Three");
  let at = open_under_pointer(&mut ui, three.clone(), open_context_menu);
  ui.key(NamedKey::ArrowDown);
  ui.key(NamedKey::Enter);
  assert!(ui.has(text("ran One")), "{}", ui.describe());

  open_context_menu(&mut ui);
  ui.key(NamedKey::ArrowDown);
  nudge(&mut ui, at);
  ui.key(NamedKey::Enter);
  assert!(ui.has(text("ran Three")), "{}", ui.describe());
}

#[test]
fn a_menu_of_the_menu_bar_keeps_its_first_item() {
  let mut ui = start();
  let three = role(Role::MenuItem).label("Three");
  let open = |ui: &mut TestUi| {
    ui.key(NamedKey::F10);
  };
  open_under_pointer(&mut ui, three, open);
  ui.key(NamedKey::Enter);
  assert!(ui.has(text("ran One")), "{}", ui.describe());
}

#[test]
fn a_group_of_tools_keeps_its_first_tool() {
  let mut ui = start();
  let chalk = role(Role::MenuItemRadio).label("Chalk");
  let open = |ui: &mut TestUi| {
    ui.focus(role(Role::RadioButton));
    ui.key(NamedKey::ContextMenu);
  };
  let at = open_under_pointer(&mut ui, chalk, open);
  ui.key(NamedKey::Enter);
  assert!(ui.has(text("ran Pen")), "{}", ui.describe());

  open(&mut ui);
  nudge(&mut ui, at);
  ui.key(NamedKey::Enter);
  assert!(ui.has(text("ran Chalk")), "{}", ui.describe());
}
