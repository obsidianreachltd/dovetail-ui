//! M35 step 10: buttons filled, outlined or quiet; buttons, icon buttons
//! and fields as tall as the theme's controls at each density; filled
//! text fields; and tabs that stay inside their bar (B0021).

extern crate dovetail_core as dovetail;

use dovetail::{
  Color, Element, ElementKind, Length, NamedKey, Role, Style, View, use_state,
};
use dovetail_controls::{
  Button, ButtonKind, Column, IconButton, Tabs, Text, TextField,
};
use dovetail_image::icons;
use dovetail_macros::{component, ui};
use dovetail_testing::{Find, TestUi, role};
use dovetail_theme::{Density, Theme, ThemeData};

#[component]
fn Pieces(data: ThemeData) -> View {
  ui! {
    Theme {
      data: data,
      Column {
        Button { text: "Save", kind: ButtonKind::Filled }
        Button { text: "Open" }
        Button { text: "More", kind: ButtonKind::Quiet }
        IconButton { icon: icons::close(), label: "Close", tooltip: false }
        TextField { value: "text", label: "Name" }
      }
    }
  }
}

fn style(
  ui: &TestUi,
  search: Find,
) -> Style {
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
    .clone()
}

fn button(name: &str) -> Find {
  role(Role::Button).label(name)
}

#[test]
fn buttons_are_filled_outlined_or_quiet() {
  let theme = ThemeData::light();
  let ui = TestUi::new(ui! { Pieces { data: theme.clone() } });
  let save = style(&ui, button("Save"));
  assert_eq!(save.background, theme.colors.primary);
  assert_eq!(save.border.width, 0.0);
  let open = style(&ui, button("Open"));
  assert_eq!(open.background, Color::TRANSPARENT, "outlined by default");
  assert_eq!(open.border.width, 1.0);
  assert_eq!(open.border.color, theme.colors.outline);
  assert_eq!(open.text_color, Some(theme.colors.on_surface));
  let more = style(&ui, button("More"));
  assert_eq!(more.background, Color::TRANSPARENT);
  assert_eq!(more.border.width, 0.0);
}

#[test]
fn controls_are_as_tall_as_the_density_says() {
  for density in [Density::Comfortable, Density::Compact] {
    let theme = ThemeData::light().with_density(density);
    let control = theme.sizes().control;
    let ui = TestUi::new(ui! { Pieces { data: theme.clone() } });
    for name in ["Save", "Open", "More"] {
      let h = ui.find(button(name)).rect().height;
      assert!((h - control).abs() < 0.01, "{name}: {h} for {control}");
    }
    let close = ui.find(button("Close")).rect();
    assert!((close.height - control).abs() < 0.01, "{close:?}");
    assert!((close.width - control).abs() < 0.01, "a square");
    let field = ui
      .find(role(Role::TextInput).label("Name"))
      .rect();
    // The test measures text with a fixed pitch, and the padding is
    // worked out from the system's fonts, so allow a little.
    assert!(
      (field.height - control).abs() < 2.0,
      "{density:?}: a field {} high for {control}",
      field.height
    );
  }
}

#[test]
fn a_theme_can_fill_text_fields() {
  let mut theme = ThemeData::light();
  let ui = TestUi::new(ui! { Pieces { data: theme.clone() } });
  let field = style(&ui, role(Role::TextInput).label("Name"));
  assert_eq!(field.border.color, theme.colors.outline);
  theme.text_field.filled = true;
  let ui = TestUi::new(ui! { Pieces { data: theme.clone() } });
  let field = style(&ui, role(Role::TextInput).label("Name"));
  assert_eq!(field.background, theme.colors.surface_container_highest);
  assert_eq!(field.border.color, Color::TRANSPARENT);
}

#[component]
fn Narrow() -> View {
  let tab = use_state(|| 0usize);
  let tabs: View = ui! {
    Tabs {
      tabs: ["General", "Advanced", "Pickers", "Cursors", "Last"]
        .map(String::from)
        .to_vec(),
      selected: tab.get(),
      on_change: move |i| tab.set(i),
      Text { value: format!("panel {}", tab.get()) }
    }
  };
  // The window's root fills the window, so the narrow box goes inside.
  let narrow: View = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(220.0),
      ..Style::default()
    })
    .children([tabs])
    .into();
  Element::new(ElementKind::Box)
    .children([narrow])
    .into()
}

#[test]
fn tabs_that_do_not_fit_stay_in_their_bar_and_come_into_view() {
  // B0021.
  let mut ui = TestUi::new(ui! { Narrow {} });
  let bar = ui.find(role(Role::TabList)).rect();
  assert!(bar.width <= 220.0, "{bar:?}");
  let last = || role(Role::Tab).label("Last");
  assert!(
    ui.find(last()).rect().x >= bar.x + bar.width,
    "past the end at first"
  );
  // The bar clips what does not fit.
  let key = ui
    .find(role(Role::TabList))
    .node()
    .key
    .clone()
    .unwrap();
  let list = ui.layout().element(&key).unwrap().style.clone();
  assert!(list.clip && list.scroll);
  ui.click(role(Role::Tab).label("General"));
  ui.key(NamedKey::End);
  assert!(ui.has(dovetail_testing::text("panel 4")));
  let shown = ui.find(last()).rect();
  let bar = ui.find(role(Role::TabList)).rect();
  assert!(
    shown.x >= bar.x - 0.01
      && shown.x + shown.width <= bar.x + bar.width + 0.01,
    "the chosen tab is scrolled into view: {shown:?} in {bar:?}"
  );
}
