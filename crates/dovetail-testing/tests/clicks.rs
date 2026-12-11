//! A click that would miss the element it is for fails the test, and a
//! theme that recolours one part leaves it the size it was.

use dovetail::prelude::*;
use dovetail::theme::{Theme, ThemeData};
use dovetail_core::{Element, ElementKind, Layer, Length, Role, Style};
use dovetail_testing::{Find, TestUi, role, text};

/// A button that counts its presses, inside a theme of its own.
#[component]
fn Themed() -> View {
  let count = use_state(|| 0);
  ui! {
    Column {
      Text { value: count.map(|n| format!("Pressed {n}")) }
      Theme {
        data: ThemeData::dark(),
        Button { text: "Delete", on_click: move |_| count.update(|n| *n += 1) }
      }
      Button { text: "Below" }
    }
  }
}

#[component]
fn Plain() -> View {
  ui! { Column { Button { text: "Delete" } } }
}

fn delete() -> Find {
  role(Role::Button).label("Delete")
}

#[test]
fn a_theme_with_none_around_it_does_not_stretch_a_button() {
  let mut ui = TestUi::new(ui! { Themed {} });
  let plain = TestUi::new(ui! { Plain {} })
    .find(delete())
    .rect();
  let themed = ui.find(delete()).rect();
  assert_eq!((themed.width, themed.height), (plain.width, plain.height));
  ui.click(delete());
  ui.find(text("Pressed 1"));
  ui.click(role(Role::Button).label("Below"));
}

#[component]
fn Rooted() -> View {
  ui! { Theme { data: ThemeData::light(), Button { text: "Delete" } } }
}

#[test]
fn a_theme_at_the_root_fills_the_window() {
  let ui = TestUi::new(ui! { Rooted {} });
  let root = ui.layout().boxes()[0].rect;
  assert_eq!((root.width, root.height), (800.0, 600.0));
}

/// A column of `children`.
fn boxed(
  style: Style,
  children: impl IntoIterator<Item = View>,
) -> View {
  Element::new(ElementKind::Column)
    .style(style)
    .children(children)
    .into()
}

/// Space 700 high, then a button, which is past the window's end.
fn far_down() -> [View; 2] {
  let space = Style {
    height: Length::Fixed(700.0),
    min_height: 700.0,
    ..Style::default()
  };
  [
    boxed(space, []),
    ui! { Button { text: "Delete" } },
  ]
}

#[component]
fn Outside() -> View {
  boxed(Style::default(), far_down())
}

#[test]
#[should_panic(expected = "outside the window, which is 800 by 600")]
fn a_click_outside_the_window_says_so() {
  TestUi::new(ui! { Outside {} }).click(delete());
}

#[component]
fn Covered() -> View {
  let over = Style {
    layer: Some(Layer::Fill),
    ..Style::default()
  };
  let backdrop: View = Element::new(ElementKind::Box)
    .style(over)
    .role(Role::Dialog)
    .label("Sure?")
    .into();
  boxed(
    Style::default(),
    [
      ui! { Button { text: "Delete" } },
      backdrop,
    ],
  )
}

#[test]
#[should_panic(expected = r#"would go to Dialog "Sure?""#)]
fn a_click_on_a_covered_element_says_what_is_there() {
  TestUi::new(ui! { Covered {} }).double_click(delete());
}

#[component]
fn Scrolled() -> View {
  let part = |height, scroll| Style {
    height: Length::Fixed(height),
    scroll,
    clip: scroll,
    ..Style::default()
  };
  boxed(
    part(600.0, false),
    [boxed(
      part(100.0, true),
      [
        boxed(Style { min_height: 300.0, ..Style::default() }, []),
        ui! { Button { text: "Delete" } },
      ],
    )],
  )
}

#[test]
#[should_panic(expected = "scrolled or cut off")]
fn a_click_on_an_element_scrolled_away_says_so() {
  TestUi::new(ui! { Scrolled {} }).right_click(delete());
}
