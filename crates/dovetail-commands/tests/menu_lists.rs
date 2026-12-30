//! M21: menu items that are not commands, and lists of them made each time
//! the menu opens, as the recent files are. Drawn menus, the keyboard,
//! and the system's menu bar. With `TestUi`: no window or GPU.

extern crate dovetail_core as dovetail;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use dovetail::host::{NativeMenus, set_native_menus};
use dovetail::{
  Callback, MenuItemSpec, MenuModel, NamedKey, Role, Signal, View, use_state,
};
use dovetail_commands::{
  CommandScope, Commands, Menu, MenuAction, MenuBar, MenuItem, MenuList,
};
use dovetail_controls::{Column, Text};
use dovetail_macros::{component, ui};
use dovetail_testing::{TestUi, role, text};

thread_local! {
  static NAMES: Cell<Option<Signal<Vec<String>>>> = const { Cell::new(None) };
}

#[component]
fn Files() -> View {
  let names = use_state(|| vec!["a".to_owned(), "b".to_owned()]);
  let picked = use_state(String::new);
  NAMES.set(Some(names));
  let commands =
    use_state(|| Commands::new().define("file.new", "New", None, || {})).get();
  let list = MenuList::new(move || {
    let mut items: Vec<MenuItem> = names
      .get()
      .into_iter()
      .enumerate()
      .map(|(i, name)| {
        let chosen = name.clone();
        MenuItem::Action(
          MenuAction::new(format!("{} {name}", i + 1), move |()| {
            picked.set(chosen.clone())
          })
          .label(format!("{name}, in the folder")),
        )
      })
      .collect();
    items.push(MenuItem::Action(
      MenuAction::new("Nothing here", |()| {}).enabled(false),
    ));
    items
  });
  let menus = vec![
    Menu::new("File")
      .command("file.new")
      .separator()
      .list(list),
  ];
  ui! {
    CommandScope {
      commands: commands,
      Column {
        MenuBar { commands: commands, menus: menus }
        Text { value: format!("picked {}", picked.get()) }
      }
    }
  }
}

#[test]
fn items_in_a_list_are_drawn_and_chosen_with_the_pointer() {
  let mut ui = TestUi::new(ui! { Files {} });
  ui.click(role(Role::MenuItem).label("File"));
  // Each is read out with its own label, not its text.
  ui.click(role(Role::MenuItem).label("b, in the folder"));
  ui.find(text("picked b"));
  // The list is made again when the menu opens.
  NAMES.with(|n| n.get().expect("names").set(vec!["c".to_owned()]));
  ui.update();
  ui.click(role(Role::MenuItem).label("File"));
  assert!(
    ui.try_find(role(Role::MenuItem).label("b, in the folder"))
      .is_err()
  );
  let disabled = ui.find(role(Role::MenuItem).label("Nothing here"));
  assert!(disabled.is_disabled());
  ui.click(role(Role::MenuItem).label("c, in the folder"));
  ui.find(text("picked c"));
}

#[test]
fn the_keyboard_reaches_items_in_a_list_and_skips_disabled_ones() {
  let mut ui = TestUi::new(ui! { Files {} });
  ui.click(role(Role::MenuItem).label("File"));
  // New is highlighted first; Down twice reaches "2 b".
  ui.key(NamedKey::ArrowDown);
  ui.key(NamedKey::ArrowDown);
  ui.key(NamedKey::Enter);
  ui.find(text("picked b"));
  // Up from New goes round to the last item that can be chosen, past
  // the disabled one.
  ui.click(role(Role::MenuItem).label("File"));
  ui.key(NamedKey::ArrowUp);
  ui.key(NamedKey::Enter);
  ui.find(text("picked b"));
}

#[derive(Default)]
struct Host {
  last: RefCell<Option<(MenuModel, Callback<String>)>>,
}

impl NativeMenus for Host {
  fn set_menus(
    &self,
    menus: &MenuModel,
    on_choose: Callback<String>,
  ) {
    *self.last.borrow_mut() = Some((menus.clone(), on_choose));
  }
}

#[test]
fn the_system_menu_bar_gets_the_items_and_chooses_them() {
  let host = Rc::new(Host::default());
  set_native_menus(Some(host.clone()));
  let mut ui = TestUi::new(ui! { Files {} });
  let (model, choose) = host.last.borrow().clone().expect("menus given");
  let items: Vec<(String, String, bool)> = model.menus[0]
    .items
    .iter()
    .filter_map(|i| match i {
      MenuItemSpec::Command { id, label, enabled, .. } => {
        Some((id.clone(), label.clone(), *enabled))
      },
      MenuItemSpec::Separator | MenuItemSpec::Submenu(_) => None,
    })
    .collect();
  let labels: Vec<&str> = items.iter().map(|i| i.1.as_str()).collect();
  assert_eq!(labels, ["New", "1 a", "2 b", "Nothing here"]);
  assert!(!items[3].2, "the disabled one is disabled there too");
  choose.call(items[1].0.clone());
  ui.update();
  ui.find(text("picked a"));
  set_native_menus(None);
}
