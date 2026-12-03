//! M22: the commands package's words in other languages. The framework's
//! own commands, such as Undo, take the name of the locale they are shown
//! in, even when it changes after they were made; and shortcuts name their
//! keys as the system does. With `TestUi`: no window or GPU.

extern crate dovetail_core as dovetail;

use std::cell::Cell;

use dovetail::{KeyEvent, Locale, Modifiers, Role, Signal, View, use_state};
use dovetail_commands::{
  CommandButton, CommandScope, CommandSearch, Commands, History, Menu, MenuBar,
};
use dovetail_controls::Column;
use dovetail_layout::Content;
use dovetail_locale::Localised;
use dovetail_macros::{component, ui};
use dovetail_testing::{Options, TestUi, role, text};

thread_local! {
  static LANGUAGE: Cell<Option<Signal<Option<Locale>>>> =
    const { Cell::new(None) };
}

/// An editor with undo, its menu and command search, in the language a
/// test chooses, or the system's.
#[component]
fn Editor() -> View {
  let language = use_state(|| None::<Locale>);
  LANGUAGE.set(Some(language));
  let commands =
    use_state(|| History::new().add_commands(Commands::new())).get();
  let menus = vec![
    Menu::new("Edit")
      .command("edit.undo")
      .command("edit.redo"),
  ];
  ui! {
    Localised {
      locale: language.get(),
      CommandScope {
        commands: commands,
        Column {
          MenuBar { commands: commands, menus: menus }
          CommandButton { commands: commands, id: "edit.undo" }
          CommandSearch { commands: commands }
        }
      }
    }
  }
}

/// True when some text drawn is exactly `text`.
fn shows(
  ui: &TestUi,
  text: &str,
) -> bool {
  ui.layout().boxes().iter().any(
    |b| matches!(&b.content, Content::Text { text: t, .. } if &**t == text),
  )
}

fn german() -> Locale {
  Locale::parse("de-DE").unwrap()
}

#[test]
fn commands_and_their_shortcuts_are_shown_in_german() {
  let mut ui = TestUi::with_options(
    ui! { Editor {} },
    Options::default().in_locale(german()),
  );
  assert!(ui.has(role(Role::Button).label("Rückgängig")));
  assert!(ui.has(role(Role::MenuBar).label("Menüleiste")));
  // The menu names the command and its keys as German Windows does.
  ui.click(text("Edit"));
  assert!(ui.has(role(Role::MenuItem).label("Wiederholen")));
  if cfg!(target_os = "macos") {
    assert!(shows(&ui, "⌘Z"));
  } else {
    assert!(shows(&ui, "Strg+Z"));
    assert!(shows(&ui, "Strg+Y"));
  }
}

#[test]
fn the_framework_commands_follow_a_change_of_language() {
  let mut ui = TestUi::new(ui! { Editor {} });
  assert!(ui.has(role(Role::Button).label("Undo")));
  let language = LANGUAGE.get().expect("the editor was built");
  language.set(Some(Locale::parse("ar").unwrap()));
  ui.update();
  assert!(
    ui.has(role(Role::Button).label("تراجع")),
    "{}",
    ui.describe()
  );
  language.set(Some(german()));
  ui.update();
  assert!(ui.has(role(Role::Button).label("Rückgängig")));
  // Command search is found, and finds, by the German names.
  ui.press(
    KeyEvent::character('p')
      .with(Modifiers { shift: true, ..Modifiers::COMMAND }),
  );
  assert!(ui.has(role(Role::Group).label("Befehle suchen")));
  ui.type_text("wied");
  assert!(
    ui.has(role(Role::ListBoxOption).label("Wiederholen")),
    "{}",
    ui.describe()
  );
}
