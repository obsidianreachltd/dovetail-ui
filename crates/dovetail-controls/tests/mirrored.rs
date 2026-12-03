//! M22 step 7: controls in a right-to-left window. Rows run from the right,
//! Left and Right keep moving towards the side they name, the slider fills
//! from the right, icons that point are flipped, and canvases are not
//! mirrored. Found by role and label, with no window or GPU.

extern crate dovetail_core as dovetail;

use dovetail::{
  Date, Element, ElementKind, LayoutDirection, Length, Locale, NamedKey, Role,
  Style, View, use_state,
};
use dovetail_controls::{Calendar, Column, IconButton, Slider, Tabs, Text};
use dovetail_macros::{component, ui};
use dovetail_testing::{Options, TestUi, role, text};

fn arabic() -> Options {
  Options::default().in_locale(Locale::parse("ar").unwrap())
}

#[component]
fn ThreeTabs() -> View {
  let at = use_state(|| 1usize);
  ui! {
    Column {
      Tabs {
        tabs: vec!["One".to_owned(), "Two".to_owned(), "Three".to_owned()],
        selected: at.get(),
        on_change: move |i| at.set(i),
        Text { value: format!("tab {}", at.get()) }
      }
    }
  }
}

#[test]
fn tabs_run_from_the_right_and_the_arrows_follow_the_screen() {
  let mut ui = TestUi::with_options(ui! { ThreeTabs {} }, arabic());
  let one = ui.find(role(Role::Tab).text("One")).rect();
  let two = ui.find(role(Role::Tab).text("Two")).rect();
  let three = ui.find(role(Role::Tab).text("Three")).rect();
  assert!(
    one.x > two.x && two.x > three.x,
    "{one:?} {two:?} {three:?}"
  );

  // Left goes to the tab on the left, which is the next one.
  ui.focus(role(Role::Tab).text("Two"));
  ui.key(NamedKey::ArrowLeft);
  assert!(ui.has(text("tab 2")));
  // Right goes back to the right.
  ui.key(NamedKey::ArrowRight);
  assert!(ui.has(text("tab 1")));
}

#[component]
fn Volume() -> View {
  let value = use_state(|| 50.0f32);
  ui! {
    Column {
      Slider { value: value.get(), label: "Volume", on_change: move |v| value.set(v) }
      Text { value: format!("volume {}", value.get()) }
    }
  }
}

#[test]
fn a_slider_fills_from_the_right() {
  let mut ui = TestUi::with_options(ui! { Volume {} }, arabic());
  // Left moves the thumb left, which is up.
  ui.focus(role(Role::Slider).label("Volume"));
  ui.key(NamedKey::ArrowLeft);
  assert!(ui.has(text("volume 51")));
  ui.key(NamedKey::ArrowRight);
  ui.key(NamedKey::ArrowRight);
  assert!(ui.has(text("volume 49")));

  // A click near the left end is near the top of the range.
  let r = ui.find(role(Role::Slider).label("Volume")).rect();
  ui.click_at(dovetail::Point::new(r.x + 8.0, r.y + r.height / 2.0));
  assert!(ui.has(text("volume 100")));
}

#[component]
fn Days() -> View {
  let day = use_state(|| Date::new(2026, 12, 3).unwrap());
  ui! {
    Column {
      Calendar { value: Some(day.get()), on_change: move |d| day.set(d) }
      Text { value: format!("day {}", day.get().day()) }
    }
  }
}

#[test]
fn the_calendar_runs_from_the_right() {
  let mut ui = TestUi::with_options(ui! { Days {} }, arabic());
  // The weeks start on Saturday the 28th of November, at the right.
  // The 3rd of December is the sixth day, and the 4th, the next, is to
  // its left.
  let cells: Vec<_> = ui
    .access_tree()
    .nodes()
    .iter()
    .filter(|n| n.role() == Some(Role::GridCell))
    .filter_map(|n| n.bounds)
    .collect();
  let (third, fourth) = (cells[5], cells[6]);
  assert!(fourth.x < third.x, "{third:?} {fourth:?}");
  assert!(cells[0].x > third.x);

  ui.focus(role(Role::Grid));
  ui.key(NamedKey::ArrowLeft);
  ui.key(NamedKey::Enter);
  assert!(ui.has(text("day 4")));
}

#[test]
fn icons_that_point_are_flipped() {
  let ui = TestUi::with_options(
    ui! {
      IconButton { icon: dovetail_image::icons::undo(), label: "Undo" }
    },
    arabic(),
  );
  let undo = ui
    .layout()
    .boxes()
    .iter()
    .find_map(|b| match &b.content {
      dovetail_layout::Content::Picture { picture, .. } => {
        Some((picture.mirrors, b.direction))
      },
      _ => None,
    });
  assert_eq!(undo, Some((true, LayoutDirection::RightToLeft)));
  // A screen reader is told the button is right to left.
  let found = ui.find(role(Role::Button).label("Undo"));
  assert_eq!(found.node().direction, LayoutDirection::RightToLeft);
  assert!(!dovetail_image::icons::save().points());
}

#[component]
fn Board() -> View {
  let mark: View = Element::new(ElementKind::Box)
    .label("mark")
    .role(Role::Group)
    .style(Style {
      width: Length::Fixed(10.0),
      height: Length::Fixed(10.0),
      ..Style::default()
    })
    .into();
  Element::new(ElementKind::Box)
    .label("board")
    .role(Role::Group)
    .canvas(dovetail::host::CanvasSource::new(()))
    .style(Style {
      width: Length::Fixed(200.0),
      height: Length::Fixed(100.0),
      ..Style::default()
    })
    .children([mark])
    .into()
}

#[test]
fn a_canvas_is_not_mirrored() {
  let ui = TestUi::with_options(ui! { Column { Board {} } }, arabic());
  let board = ui.find(role(Role::Group).label("board")).rect();
  let mark = ui.find(role(Role::Group).label("mark")).rect();
  // The canvas moves to the right with the rest of the window...
  assert!(board.x > 0.0);
  // ...but what is inside it stays at its left.
  assert_eq!(mark.x, board.x);
}
