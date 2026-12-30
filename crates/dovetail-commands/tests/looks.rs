//! M32 step 9: command buttons light under the pointer and deepen while
//! pressed, icon-only ones show their name and key, and menu bar titles
//! light up and open their menus as the pointer moves along the bar.

extern crate dovetail_core as dovetail;

use std::time::Duration;

use dovetail::{
  Color, Modifiers, NamedKey, PointerButton, Role, View, use_state,
};
use dovetail_commands::{
  CommandButton, CommandGroup, CommandScope, Commands, Menu, MenuBar,
};
use dovetail_controls::Column;
use dovetail_image::icons;
use dovetail_macros::{component, ui};
use dovetail_testing::{Find, TestUi, role};

#[component]
fn App() -> View {
  let commands = use_state(|| {
    Commands::new()
      .define("file.save", "Save", Some("Ctrl+S"), || {})
      .with_icon("file.save", icons::close())
      .define("file.close", "Close", None, || {})
      .define("edit.cut", "Cut", None, || {})
      .define_toggle("view.grid", "Grid", None, |_| {})
      .with_icon("view.grid", icons::close())
      .define_toggle("view.rulers", "Rulers", None, |_| {})
  })
  .get();
  let menus = vec![
    Menu::new("File")
      .command("file.save")
      .command("file.close"),
    Menu::new("Edit").command("edit.cut"),
  ];
  ui! {
    CommandScope {
      commands: commands,
      Column {
        MenuBar { commands: commands, menus: menus }
        CommandButton { commands: commands, id: "file.save", icon_only: true }
        CommandButton { commands: commands, id: "view.grid", icon_only: true }
        CommandGroup {
          commands: commands,
          ids: vec!["view.grid".to_string(), "view.rulers".to_string()],
          label: "View",
        }
      }
    }
  }
}

fn app() -> TestUi {
  TestUi::new(ui! { App {} })
}

/// The background of the element `search` finds, as laid out.
fn background(
  ui: &TestUi,
  search: Find,
) -> Color {
  let key = ui
    .find(search)
    .node()
    .key
    .clone()
    .expect("an element");
  ui.layout()
    .element(&key)
    .expect("laid out")
    .style
    .background
}

fn title(name: &str) -> Find {
  role(Role::MenuItem).label(name)
}

#[test]
fn a_menu_title_lights_under_the_pointer() {
  let mut ui = app();
  let dim = background(&ui, title("Edit"));
  ui.hover(title("Edit"));
  assert_ne!(background(&ui, title("Edit")), dim);
  ui.leave();
  assert_eq!(background(&ui, title("Edit")), dim);
}

#[test]
fn with_a_menu_open_the_pointer_opens_the_next_title_it_reaches() {
  let mut ui = app();
  ui.click(title("File"));
  assert!(ui.has(role(Role::Menu).label("File")));
  ui.hover(title("Edit"));
  assert!(ui.has(role(Role::Menu).label("Edit")), "moved to Edit");
  assert!(!ui.has(role(Role::Menu).label("File")));
  ui.hover(title("File"));
  assert!(ui.has(role(Role::Menu).label("File")), "and back");
  // A click on another title while a menu is open opens that one.
  ui.click(title("Edit"));
  assert!(ui.has(role(Role::Menu).label("Edit")));
}

/// The arrow keys move along the bar while the pointer rests on a title:
/// only a pointer that comes onto another title opens its menu.
#[test]
fn a_pointer_resting_on_a_title_does_not_undo_the_arrow_keys() {
  let mut ui = app();
  let open = |ui: &TestUi, name: &str| {
    ui.has(role(Role::Menu).label(name))
      && ui.find_all(role(Role::Menu)).len() == 1
  };
  ui.click(title("File"));
  ui.key(NamedKey::ArrowRight);
  assert!(open(&ui, "Edit"), "Right, with the pointer on File");
  ui.key(NamedKey::ArrowRight);
  assert!(open(&ui, "File"), "and round to File");
  ui.key(NamedKey::ArrowLeft);
  assert!(open(&ui, "Edit"), "Left, with the pointer on File");
  // The pointer still opens the titles it comes onto.
  ui.hover(title("Edit"));
  assert!(open(&ui, "Edit"));
  ui.hover(title("File"));
  assert!(open(&ui, "File"), "the pointer moved to File");
  // A click on the open menu's own title closes it.
  ui.click(title("File"));
  assert!(!ui.has(role(Role::Menu)));
}

#[test]
fn f10_opens_the_first_menu_with_the_pointer_on_another_title() {
  let mut ui = app();
  ui.hover(title("Edit"));
  ui.key(NamedKey::F10);
  assert!(ui.has(role(Role::Menu).label("File")));
  ui.key(NamedKey::ArrowRight);
  assert!(ui.has(role(Role::Menu).label("Edit")));
}

#[test]
fn an_icon_only_command_shows_its_name_and_key() {
  let mut ui = app();
  ui.hover(role(Role::Button).label("Save"));
  ui.advance(Duration::from_secs(1));
  let tip = ui.find(role(Role::Tooltip)).node().label.clone();
  let tip = tip.expect("a tooltip says something");
  assert!(tip.starts_with("Save (") && tip.ends_with("S)"), "{tip}");
  ui.leave();
  // The icon button, not the group's.
  let grid = ui.find_all(role(Role::Button).label("Grid"))[0].centre();
  ui.move_to(grid, dovetail::Modifiers::default());
  ui.advance(Duration::from_secs(1));
  assert_eq!(
    ui.find(role(Role::Tooltip))
      .node()
      .label
      .as_deref(),
    Some("Grid"),
    "a toggle without a key: its name"
  );
}

#[test]
fn toggle_and_group_buttons_light_and_deepen() {
  let mut ui = app();
  let rulers = || role(Role::Button).label("Rulers");
  let dim = background(&ui, rulers());
  ui.hover(rulers());
  ui.advance(Duration::from_secs(1));
  let lit = background(&ui, rulers());
  assert_ne!(lit, dim, "lit");
  let at = ui.find(rulers()).centre();
  ui.pointer_down(at, PointerButton::Primary, Modifiers::default());
  assert_ne!(background(&ui, rulers()), lit, "pressed");
  ui.pointer_up(PointerButton::Primary, Modifiers::default());
  let grid = || role(Role::Button).label("Grid");
  let found = ui.find_all(grid());
  assert_eq!(found.len(), 2, "the icon button and the group's");
  let key = found[0].node().key.clone().expect("an element");
  let fill = |ui: &TestUi| {
    ui.layout()
      .element(&key)
      .expect("laid out")
      .style
      .background
  };
  let dim = fill(&ui);
  ui.move_to(found[0].centre(), Modifiers::default());
  ui.advance(Duration::from_secs(1));
  assert_ne!(fill(&ui), dim, "the toggle button is lit");
}

#[test]
fn an_open_menu_floats_with_a_shadow_and_no_line() {
  // M35 step 9: elevation in place of a border.
  let mut ui = app();
  ui.click(title("File"));
  let key = ui
    .find(role(Role::Menu).label("File"))
    .node()
    .key
    .clone()
    .expect("an element");
  let style = &ui.layout().element(&key).expect("laid out").style;
  let theme = dovetail_theme::ThemeData::light();
  let floating = theme.elevation_look(dovetail_theme::Elevation::Floating);
  assert_eq!(style.shadow, floating.shadow);
  assert!(style.shadow.is_some());
  assert_eq!(style.border.width, 0.0);
  assert_eq!(style.background, theme.menu_look().background);
}
