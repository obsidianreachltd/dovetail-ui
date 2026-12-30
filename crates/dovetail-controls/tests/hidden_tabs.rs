//! Tabs that do not fit in their bar (D0060): a button at the bar's end
//! lists them, and choosing one shows it and brings it into view.

extern crate dovetail_core as dovetail;

use dovetail::{
  Element, ElementKind, KeyEvent, Length, Locale, Modifiers, NamedKey, Role,
  Style, View, use_state,
};
use dovetail_controls::Tabs;
use dovetail_macros::{component, ui};
use dovetail_testing::{Find, Options, TestUi, role, text};

/// `count` tabs called Tab 1 and on, in a bar that fills the window.
#[component]
fn Pages(count: usize) -> View {
  let at = use_state(|| 0usize);
  let tabs: View = ui! {
    Tabs {
      tabs: (1..=count).map(|n| format!("Tab {n}")).collect::<Vec<_>>(),
      selected: at.get(),
      on_change: move |i| at.set(i),
      { format!("page {}", at.get() + 1) }
    }
  };
  Element::new(ElementKind::Box)
    .style(Style { width: Length::Fill, ..Style::default() })
    .children([tabs])
    .into()
}

fn start(count: usize) -> TestUi {
  start_in(count, Options::default())
}

fn start_in(
  count: usize,
  options: Options,
) -> TestUi {
  let mut ui = TestUi::with_options(ui! { Pages { count: count } }, options);
  ui.set_size((320.0, 600.0));
  ui
}

fn tab(n: usize) -> Find {
  role(Role::Tab).label(format!("Tab {n}"))
}

fn button() -> Find {
  role(Role::Button).label("Hidden tabs")
}

fn menu() -> Find {
  role(Role::Menu).label("Hidden tabs")
}

/// The titles in the open list.
fn listed(ui: &TestUi) -> Vec<String> {
  ui.find_all(role(Role::MenuItem))
    .iter()
    .map(|i| i.label().expect("named").to_owned())
    .collect()
}

/// Tab `n` is wholly inside the part of the bar that shows tabs.
fn in_view(
  ui: &TestUi,
  n: usize,
) -> bool {
  let bar = ui.find(role(Role::TabList)).rect();
  let tab = ui.find(tab(n)).rect();
  tab.x >= bar.x - 0.01 && tab.x + tab.width <= bar.x + bar.width + 0.01
}

fn focused(ui: &TestUi) -> Option<String> {
  ui.focused()
    .and_then(|f| f.label().map(str::to_owned))
}

#[test]
fn tabs_that_fit_have_no_button() {
  let mut ui = start(3);
  assert!(!ui.has(button()));
  // It comes when the bar gets too narrow, and goes again.
  ui.set_size((120.0, 600.0));
  assert!(ui.has(button()));
  ui.click(button());
  assert!(ui.has(menu()));
  ui.set_size((320.0, 600.0));
  assert!(!ui.has(button()));
  assert!(!ui.has(menu()));
  // An open list does not come back with it.
  ui.set_size((120.0, 600.0));
  assert!(!ui.has(menu()));
}

#[test]
fn the_list_has_the_tabs_that_are_not_wholly_in_view() {
  let mut ui = start(12);
  ui.click(button());
  let hidden: Vec<String> = (1..=12)
    .filter(|&n| !in_view(&ui, n))
    .map(|n| format!("Tab {n}"))
    .collect();
  assert!(hidden.len() > 2 && hidden.len() < 12, "{hidden:?}");
  assert_eq!(listed(&ui), hidden);
}

#[test]
fn choosing_a_hidden_tab_shows_it_and_brings_it_into_view() {
  let mut ui = start(12);
  assert!(!in_view(&ui, 9));
  ui.click(button());
  ui.click(role(Role::MenuItem).label("Tab 9"));
  assert!(ui.has(text("page 9")));
  assert!(!ui.has(menu()));
  assert!(in_view(&ui, 9));
  assert_eq!(focused(&ui).as_deref(), Some("Tab 9"));
  // Now the first tabs are the hidden ones.
  assert!(!in_view(&ui, 1));
  ui.click(button());
  assert!(listed(&ui).contains(&"Tab 1".to_owned()));
}

#[test]
fn the_list_works_from_the_keyboard() {
  let mut ui = start(30);
  ui.focus(button());
  ui.key(NamedKey::Enter);
  assert!(ui.has(menu()));
  ui.key(NamedKey::Escape);
  assert!(!ui.has(menu()));
  assert_eq!(focused(&ui).as_deref(), Some("Hidden tabs"));

  ui.key(NamedKey::Enter);
  // Round from the first row to the last, past the rows in view.
  ui.key(NamedKey::ArrowUp);
  let list = ui.find(menu()).rect();
  let last = ui
    .find(role(Role::MenuItem).label("Tab 30"))
    .rect();
  assert!(
    last.y >= list.y && last.y + last.height <= list.y + list.height,
    "{last:?} in {list:?}"
  );
  ui.key(NamedKey::ArrowUp);
  ui.key(NamedKey::Enter);
  assert!(ui.has(text("page 29")));
  assert!(in_view(&ui, 29));

  // A letter goes to the next title that starts with it.
  ui.focus(button());
  ui.key(NamedKey::Enter);
  let second = listed(&ui)[1].clone();
  ui.press(KeyEvent::character('t'));
  ui.key(NamedKey::Enter);
  assert_eq!(focused(&ui), Some(second));
}

#[test]
fn a_click_elsewhere_closes_the_list() {
  let mut ui = start(12);
  ui.click(button());
  ui.click_at((300.0, 590.0));
  assert!(!ui.has(menu()));
  assert!(ui.has(text("page 1")));
}

#[test]
fn the_user_can_scroll_away_from_the_chosen_tab_and_back() {
  let mut ui = start(12);
  assert!(ui.scroll(role(Role::TabList), 5000.0, 0.0));
  assert!(in_view(&ui, 12) && !in_view(&ui, 1));
  // It stays there when something else is built again.
  ui.hover(tab(12));
  assert!(in_view(&ui, 12) && !in_view(&ui, 1));
  // The chosen tab is in the list too, and comes back.
  ui.click(button());
  ui.click(role(Role::MenuItem).label("Tab 1"));
  assert!(in_view(&ui, 1));
}

#[test]
fn right_to_left_the_button_is_on_the_left() {
  let arabic = Options::default().in_locale(Locale::parse("ar").unwrap());
  let mut ui = start_in(12, arabic);
  let button = || role(Role::Button).label("علامات التبويب المخفية");
  let bar = ui.find(role(Role::TabList)).rect();
  assert!(ui.find(button()).rect().x < bar.x);
  assert!(in_view(&ui, 1) && !in_view(&ui, 9));
  ui.click(button());
  assert!(!listed(&ui).contains(&"Tab 1".to_owned()));
  ui.click(role(Role::MenuItem).label("Tab 9"));
  assert!(ui.has(text("page 9")));
  assert!(in_view(&ui, 9));
}

#[test]
fn a_list_opened_under_a_still_pointer_keeps_its_first_row() {
  let mut ui = start(12);
  ui.focus(button());
  ui.key(NamedKey::Enter);
  let rows = listed(&ui);
  let third = || role(Role::MenuItem).label(rows[2].clone());
  let at = ui.find(third()).centre();
  ui.key(NamedKey::Escape);
  ui.move_to(at, Modifiers::default());
  ui.key(NamedKey::Enter);
  assert_eq!(ui.find(third()).centre(), at, "it opened under the pointer");
  ui.key(NamedKey::Enter);
  assert_eq!(focused(&ui).as_ref(), Some(&rows[0]));
}
