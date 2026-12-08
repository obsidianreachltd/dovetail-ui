//! M20 criterion 5: a painted element is compared with a saved picture,
//! and the difference is saved when it fails.
//!
//! These need a GPU adapter, so they do not run by default:
//! `cargo test -p dovetail-testing --features pictures -- --ignored`.
//! `DOVETAIL_UPDATE_PICTURES=1` saves the pictures in `tests/pictures/`
//! again.

#![cfg(feature = "pictures")]

use dovetail::prelude::*;
use dovetail_core::Role;
use dovetail_testing::{Options, TestUi, label, role};

#[component]
fn Counter(start: i32) -> View {
  let count = use_state(move || start);
  ui! {
    Column {
      Text { value: count.map(|n| format!("Count: {n}")) }
      Button { text: "Increment", on_click: move |_| count.update(|n| *n += 1) }
    }
  }
}

fn small(start: i32) -> TestUi {
  TestUi::with_options(
    ui! { Counter { start: start } },
    Options {
      size: (240.0, 120.0).into(),
      ..Options::default()
    },
  )
}

#[test]
#[ignore = "needs a GPU adapter"]
fn a_button_matches_its_saved_picture() {
  let ui = small(0);
  let button = ui.find(role(Role::Button).label("Increment"));
  ui.assert_picture(&button, "increment-button");
}

#[test]
#[ignore = "needs a GPU adapter"]
fn a_changed_picture_fails_and_saves_the_difference() {
  // The saved picture shows "Count: 0".
  let ui = small(0);
  let count = ui.find(role(Role::Label));
  ui.assert_picture(&count, "count-zero");
  // Saving pictures again would save the changed one over it.
  if std::env::var_os("DOVETAIL_UPDATE_PICTURES").is_some() {
    return;
  }

  // "Count: 1" is the same size, with one letter different.
  let ui = small(1);
  let count = ui.find(role(Role::Label));
  let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
    ui.assert_picture(&count, "count-zero");
  }))
  .expect_err("the picture changed");
  let message = failure
    .downcast_ref::<String>()
    .cloned()
    .unwrap_or_default();
  assert!(
    message.contains("pixels in the picture \"count-zero\" differ"),
    "{message}"
  );
  let saved = |end: &str| {
    message
      .split(' ')
      .map(|w| w.trim_end_matches([',', '.']))
      .find(|w| w.ends_with(end))
      .map(std::path::PathBuf::from)
      .unwrap_or_else(|| panic!("no {end} in: {message}"))
  };
  let now = saved("count-zero.png");
  let difference = saved("count-zero.difference.png");
  assert!(now.is_file(), "{}", now.display());
  assert!(difference.is_file(), "{}", difference.display());
  // Only the changed digit is red.
  let diff = dovetail::image::decode_rgba(
    &std::fs::read(&difference).expect("the difference"),
  )
  .expect("a PNG");
  let red = diff
    .colours()
    .iter()
    .filter(|p| **p == [255, 0, 0, 255])
    .count();
  assert!(red > 0 && red < diff.colours().len(), "{red} red pixels");
}

#[test]
#[ignore = "needs a GPU adapter"]
fn pictures_are_painted_at_the_windows_scale() {
  let one = small(0);
  let two = TestUi::with_options(
    ui! { Counter { start: 0 } },
    Options {
      size: (240.0, 120.0).into(),
      scale: 2.0,
      ..Options::default()
    },
  );
  // Each picture is the element's size times the scale, give or take a
  // pixel at each edge that is not on a whole pixel. An element at a
  // half pixel, as here, takes one more pixel at 1 than half its size at
  // 2, so the two pictures are compared with the element, not with each
  // other.
  for (ui, scale) in [(&one, 1.0), (&two, 2.0)] {
    let button = ui.find(label("Increment"));
    let r = button.rect();
    let picture = ui.picture(&button);
    let fits = |pixels: u32, length: f32| {
      let exact = length * scale;
      (exact.floor() as u32..=exact.ceil() as u32 + 1).contains(&pixels)
    };
    assert!(
      fits(picture.width(), r.width) && fits(picture.height(), r.height),
      "{} by {} at {scale}, for {} by {}",
      picture.width(),
      picture.height(),
      r.width,
      r.height
    );
  }
  let window = two.window_picture();
  assert_eq!((window.width(), window.height()), (480, 240));
}

/// A card round at the top and square at the bottom, with a soft shadow,
/// in a box with room for the shadow (D0042).
fn card(scale: f32) -> TestUi {
  use dovetail_core::{
    Corners, Edges, Element, ElementKind, Length, Shadow, Style,
  };
  let card: View = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(80.0),
      height: Length::Fixed(48.0),
      background: Color::WHITE,
      radius: Corners {
        bottom_left: 0.0,
        bottom_right: 0.0,
        ..Corners::all(12.0)
      },
      shadow: Some(
        Shadow::new(Color { a: 0.35, ..Color::BLACK }, 16.0).offset(0.0, 4.0),
      ),
      ..Style::default()
    })
    .into();
  let around: View = Element::new(ElementKind::Box)
    .role(Role::Group)
    .label("card")
    .style(Style {
      padding: Edges::all(24.0),
      background: Color::rgb(0.94, 0.95, 0.97),
      ..Style::default()
    })
    .children([card])
    .into();
  TestUi::with_options(
    around,
    Options {
      size: (160.0, 120.0).into(),
      scale,
      ..Options::default()
    },
  )
}

#[test]
#[ignore = "needs a GPU adapter"]
fn corners_and_a_shadow_match_their_pictures_at_each_scale() {
  for (scale, name) in [
    (1.0, "card-1x"),
    (1.5, "card-1_5x"),
    (2.0, "card-2x"),
  ] {
    let ui = card(scale);
    let around = ui.find(role(Role::Group).label("card"));
    ui.assert_picture(&around, name);
  }
}
