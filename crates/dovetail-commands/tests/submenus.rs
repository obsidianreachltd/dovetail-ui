//! D0061: menus inside menus, in a menu bar and a context menu, with the
//! pointer and the keyboard, right to left, and in the system's menus.
//! With `TestUi`: no window or GPU.

extern crate dovetail_core as dovetail;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use dovetail::NamedKey::{
  ArrowDown as Down, ArrowLeft as Left, ArrowRight as Right, ArrowUp as Up,
  End, Enter, Escape, Home, Tab,
};
use dovetail::host::{NativeMenus, set_native_menus};
use dovetail::{
  Callback, Length, Locale, MenuItemSpec, MenuModel, MenuSpec, NamedKey,
  PointerButton, Rect, Role, View, use_state,
};
use dovetail_commands::{
  CommandScope, Commands, ContextMenu, Menu, MenuAction, MenuBar, MenuItem,
  MenuList,
};
use dovetail_controls::{Column, Text};
use dovetail_macros::{component, ui};
use dovetail_testing::{Find, Options, TestUi, role, text};

/// Longer than the pointer must rest for a submenu to open or close.
const REST: Duration = Duration::from_millis(400);
/// Not long enough for it.
const PASSING: Duration = Duration::from_millis(100);

/// File: New, Recent > (a, b, Older > c), Empty >, Export > (PDF, off),
/// Close. Then Edit: Cut. The same File items are in a context menu.
#[component]
fn App() -> View {
  let picked = use_state(String::new);
  let commands = use_state(move || {
    let pick = move |name: &'static str| move || picked.set(name.to_owned());
    let c = Commands::new()
      .define("new", "New", None, pick("new"))
      .define("pdf", "PDF", Some("Mod+E"), pick("pdf"))
      .define("off", "Off", None, pick("off"))
      .define("close", "Close", None, pick("close"))
      .define("cut", "Cut", None, pick("cut"));
    c.set_enabled("off", false);
    c
  })
  .get();
  let file = move |name: &'static str| {
    MenuItem::Action(MenuAction::new(name, move |()| picked.set(name.into())))
  };
  let older = Menu {
    title: "Older".into(),
    items: vec![file("c")],
  };
  // A submenu's items can be a list, and a list can hold a submenu.
  let recent = MenuList::new(move || {
    vec![
      file("a"),
      file("b"),
      MenuItem::Submenu(older.clone()),
    ]
  });
  let menu = Menu::new("File")
    .command("new")
    .submenu(Menu::new("Recent").list(recent))
    .submenu(Menu::new("Empty"))
    .submenu(Menu::new("Export").command("pdf").command("off"))
    .command("close");
  let items = menu.items.clone();
  let menus = vec![menu, Menu::new("Edit").command("cut")];
  ui! {
    CommandScope {
      commands: commands,
      Column {
        MenuBar { commands: commands, menus: menus }
        ContextMenu {
          commands: commands,
          items: items,
          Column {
            width: Length::Fixed(800.0),
            Text { value: format!("picked {}", picked.get()) }
          }
        }
      }
    }
  }
}

fn app() -> TestUi {
  TestUi::new(ui! { App {} })
}

fn item(name: &str) -> Find {
  role(Role::MenuItem).label(name)
}

fn menu(name: &str) -> Find {
  role(Role::Menu).label(name)
}

fn expanded(
  ui: &TestUi,
  name: &str,
) -> Option<bool> {
  ui.find(item(name)).node().expanded
}

fn rect(
  ui: &TestUi,
  search: Find,
) -> Rect {
  ui.find(search).rect()
}

/// The items drawn as highlighted, from the outermost menu in. The bar's
/// titles are left out.
fn lit(ui: &TestUi) -> Vec<String> {
  let clear = dovetail::Color::TRANSPARENT;
  ui.find_all(role(Role::MenuItem))
    .iter()
    .filter(|f| !["File", "Edit"].contains(&f.label().unwrap_or_default()))
    .filter(|f| {
      let key = f.node().key.clone().expect("an element");
      let e = ui.layout().element(&key).expect("laid out");
      e.style.background != clear
    })
    .map(|f| f.label().unwrap_or_default().to_owned())
    .collect()
}

fn keys(
  ui: &mut TestUi,
  keys: &[NamedKey],
) {
  for &key in keys {
    ui.key(key);
  }
}

#[test]
fn resting_on_an_item_opens_its_submenu_beside_it() {
  let mut ui = app();
  ui.click(item("File"));
  assert_eq!(expanded(&ui, "Recent"), Some(false));
  assert_eq!(expanded(&ui, "New"), None, "only a submenu's item says");
  ui.hover(item("Recent"));
  assert_eq!(lit(&ui), ["Recent"], "lit at once");
  ui.advance(PASSING);
  assert!(!ui.has(menu("Recent")), "not open yet");
  ui.advance(REST);
  assert_eq!(expanded(&ui, "Recent"), Some(true));
  let (row, sub) = (rect(&ui, item("Recent")), rect(&ui, menu("Recent")));
  assert_eq!((sub.x, sub.y), (row.x + row.width, row.y));
  // And one inside that.
  ui.hover(item("Older"));
  ui.advance(REST);
  assert_eq!(lit(&ui), ["Recent", "Older"]);
  ui.click(item("c"));
  ui.find(text("picked c"));
  assert!(ui.find_all(role(Role::Menu)).is_empty(), "all closed");
}

#[test]
fn a_click_opens_a_submenu_at_once() {
  let mut ui = app();
  ui.click(item("File"));
  ui.click(item("Export"));
  assert!(ui.has(menu("Export")));
  assert!(ui.has(menu("File")), "the menu stays open");
  // Its greyed-out item does nothing, and nor does its own edge.
  assert!(ui.find(item("Off")).is_disabled());
  ui.click(item("Off"));
  assert!(ui.has(menu("Export")));
  ui.click(item("PDF"));
  ui.find(text("picked pdf"));
}

#[test]
fn the_pointer_can_cross_other_items_into_an_open_submenu() {
  let mut ui = app();
  ui.click(item("File"));
  ui.click(item("Recent"));
  // Down across the items below, quickly, then into the submenu.
  ui.hover(item("Export"));
  ui.advance(PASSING);
  assert!(ui.has(menu("Recent")));
  ui.hover(item("b"));
  ui.advance(REST);
  assert_eq!(lit(&ui), ["Recent", "b"]);
  // Back on its own item it stays open.
  ui.hover(item("Recent"));
  ui.advance(REST);
  assert!(ui.has(menu("Recent")));
  // Resting on another item swaps the submenus, or closes them.
  ui.hover(item("Export"));
  ui.advance(REST);
  assert!(!ui.has(menu("Recent")));
  assert!(ui.has(menu("Export")));
  ui.hover(item("Close"));
  ui.advance(REST);
  assert!(!ui.has(menu("Export")));
  assert_eq!(lit(&ui), ["Close"]);
}

#[test]
fn the_edge_of_an_open_submenu_keeps_it_open() {
  let mut ui = app();
  ui.click(item("File"));
  ui.click(item("Recent"));
  ui.hover(item("Export"));
  let sub = rect(&ui, menu("Recent"));
  ui.move_to((sub.x + 50.0, sub.y + 1.0), Default::default());
  ui.advance(REST);
  assert!(ui.has(menu("Recent")));
}

#[test]
fn a_submenu_with_no_items_is_greyed_out() {
  let mut ui = app();
  ui.click(item("File"));
  assert!(ui.find(item("Empty")).is_disabled());
  ui.hover(item("Empty"));
  ui.advance(REST);
  ui.click(item("Empty"));
  assert!(!ui.has(menu("Empty")));
  // The keys pass over it.
  keys(&mut ui, &[Escape]);
  ui.click(item("File"));
  keys(&mut ui, &[Down, Down]);
  assert_eq!(lit(&ui), ["Export"]);
}

#[test]
fn the_arrow_keys_open_and_close_submenus() {
  let mut ui = app();
  ui.click(item("File"));
  keys(&mut ui, &[Down, Right]);
  assert_eq!(lit(&ui), ["Recent", "a"], "its first item is lit");
  assert!(ui.find(menu("Recent")).is_focused());
  keys(&mut ui, &[Up]);
  assert_eq!(lit(&ui), ["Recent", "Older"], "round its own items");
  keys(&mut ui, &[Right]);
  assert_eq!(lit(&ui), ["Recent", "Older", "c"]);
  keys(&mut ui, &[Left]);
  assert_eq!(lit(&ui), ["Recent", "Older"]);
  assert!(ui.find(menu("Recent")).is_focused(), "focus goes back");
  keys(&mut ui, &[Home]);
  assert_eq!(lit(&ui), ["Recent", "a"]);
  keys(&mut ui, &[End, Enter, Enter]);
  ui.find(text("picked c"));
  assert!(ui.find_all(role(Role::Menu)).is_empty());
}

#[test]
fn escape_closes_one_menu_at_a_time_and_tab_closes_them_all() {
  let mut ui = app();
  ui.click(item("File"));
  keys(&mut ui, &[Down, Right, Escape]);
  assert!(!ui.has(menu("Recent")));
  assert_eq!(lit(&ui), ["Recent"]);
  keys(&mut ui, &[Escape]);
  assert!(!ui.has(menu("File")));
  ui.click(item("File"));
  keys(&mut ui, &[Down, Right, Tab]);
  assert!(ui.find_all(role(Role::Menu)).is_empty());
  // Opened again, it starts with no submenu open.
  ui.click(item("File"));
  assert_eq!(lit(&ui), ["New"]);
  assert!(!ui.has(menu("Recent")));
}

#[test]
fn right_and_left_still_go_along_the_bar() {
  let mut ui = app();
  ui.click(item("File"));
  ui.leave();
  keys(&mut ui, &[Right]);
  assert!(ui.has(menu("Edit")));
  keys(&mut ui, &[Left]);
  assert!(ui.has(menu("File")));
  // From inside a submenu, Right on an item that opens nothing goes on to
  // the next menu.
  keys(&mut ui, &[Down, Right, Right]);
  assert!(ui.has(menu("Edit")) && !ui.has(menu("Recent")));
}

#[test]
fn the_keys_go_on_from_where_the_pointer_is() {
  let mut ui = app();
  ui.click(item("File"));
  ui.hover(item("Recent"));
  ui.advance(REST);
  // Open, but the keys are still in the File menu.
  assert_eq!(lit(&ui), ["Recent"]);
  keys(&mut ui, &[Right]);
  assert_eq!(lit(&ui), ["Recent", "a"]);
  keys(&mut ui, &[Left]);
  ui.leave();
  ui.hover(item("Recent"));
  ui.advance(REST);
  keys(&mut ui, &[Down]);
  assert_eq!(lit(&ui), ["Export"]);
  assert!(!ui.has(menu("Recent")), "moving on closes it");
  ui.advance(REST);
  assert_eq!(lit(&ui), ["Export"], "nothing is left waiting");
}

#[test]
fn a_context_menu_has_submenus_too() {
  let mut ui = app();
  ui.right_click(text("picked "));
  keys(&mut ui, &[Down, Down, Right, Down, Enter]);
  ui.find(text("picked b"));
  ui.right_click(text("picked b"));
  ui.click(item("Export"));
  ui.click(item("PDF"));
  ui.find(text("picked pdf"));
  ui.right_click(text("picked pdf"));
  keys(&mut ui, &[Right, Left]);
  assert!(
    ui.has(menu("Context menu")),
    "with nothing to open or close"
  );
}

#[test]
fn a_submenu_opens_on_the_left_where_only_that_side_has_room() {
  let mut ui = app();
  let y = rect(&ui, text("picked ")).y + 1.0;
  // Near the window's right edge, so the menu is moved to fit against it.
  ui.pointer_down((780.0, y), PointerButton::Secondary, Default::default());
  ui.pointer_up(PointerButton::Secondary, Default::default());
  ui.click(item("Recent"));
  let (row, sub) = (rect(&ui, item("Recent")), rect(&ui, menu("Recent")));
  assert_eq!((sub.x + sub.width, sub.y), (row.x, row.y));
}

#[test]
fn right_to_left_it_opens_on_the_left_with_the_left_arrow() {
  let locale: Locale = "ar".parse().expect("a locale");
  let options = Options::default().in_locale(locale);
  let mut ui = TestUi::with_options(ui! { App {} }, options);
  ui.click(item("File"));
  keys(&mut ui, &[Down, Left]);
  assert_eq!(lit(&ui), ["Recent", "a"]);
  let (row, sub) = (rect(&ui, item("Recent")), rect(&ui, menu("Recent")));
  assert_eq!(sub.x + sub.width, row.x);
  keys(&mut ui, &[Right]);
  assert!(!ui.has(menu("Recent")));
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
fn the_system_menu_bar_gets_the_submenus() {
  fn submenu<'a>(
    menu: &'a MenuSpec,
    title: &str,
  ) -> &'a MenuSpec {
    menu
      .items
      .iter()
      .find_map(|i| match i {
        MenuItemSpec::Submenu(m) if m.title == title => Some(m),
        _ => None,
      })
      .expect("the submenu")
  }
  fn id(
    menu: &MenuSpec,
    name: &str,
  ) -> String {
    menu
      .items
      .iter()
      .find_map(|i| match i {
        MenuItemSpec::Command { id, label, .. } if label == name => {
          Some(id.clone())
        },
        _ => None,
      })
      .expect("the item")
  }
  let host = Rc::new(Host::default());
  set_native_menus(Some(host.clone()));
  let mut ui = app();
  let (model, choose) = host.last.borrow().clone().expect("menus given");
  let file = &model.menus[0];
  assert!(submenu(file, "Empty").items.is_empty());
  let recent = submenu(file, "Recent");
  for (menu, name) in [
    (recent, "a"),
    (submenu(recent, "Older"), "c"),
    (submenu(file, "Export"), "PDF"),
  ] {
    choose.call(id(menu, name));
    ui.update();
    ui.find(text(format!("picked {}", name.to_lowercase())));
  }
  set_native_menus(None);
}
