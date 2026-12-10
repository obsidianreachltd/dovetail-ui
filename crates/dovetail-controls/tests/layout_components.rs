//! M37: `Row` and `Column` props, and `Spacer`, `Panel`, `Field` and
//! `Heading`. With `TestUi` in an 800 x 600 window: no window or GPU.

extern crate dovetail_core as dovetail;

use dovetail::{Justify, Length, Role};
use dovetail_controls::{Button, Column, Field, Heading, Panel, Row, Spacer};
use dovetail_macros::ui;
use dovetail_testing::{TestUi, role, text};

fn button(name: &str) -> dovetail_testing::Find {
  role(Role::Button).label(name)
}

#[test]
fn a_spacer_pushes_what_follows_to_the_end_of_a_padded_row() {
  let ui = TestUi::new(ui! {
    Row { width: Length::Fill, padding: 10.0,
      Button { text: "Start" }
      Spacer {}
      Button { text: "End" }
    }
  });
  let start = ui.find(button("Start")).rect();
  let end = ui.find(button("End")).rect();
  assert_eq!((start.x, start.y), (10.0, 10.0), "inside the padding");
  assert_eq!(end.x + end.width, 790.0, "at the end, inside the padding");
}

#[test]
fn a_spacer_with_a_size_is_that_big() {
  let ui = TestUi::new(ui! {
    Row { gap: 0.0,
      Button { text: "A" }
      Spacer { size: Some(30.0) }
      Button { text: "B" }
    }
  });
  let a = ui.find(button("A")).rect();
  let b = ui.find(button("B")).rect();
  assert_eq!(b.x, a.x + a.width + 30.0);
}

#[test]
fn a_column_justifies_its_children_and_grows() {
  let ui = TestUi::new(ui! {
    Column { height: Length::Fill, gap: 0.0,
      Column { grow: 1.0, justify: Justify::End,
        Button { text: "Low" }
      }
      Button { text: "Last" }
    }
  });
  let low = ui.find(button("Low")).rect();
  let last = ui.find(button("Last")).rect();
  assert_eq!(low.y + low.height, last.y, "at the end of what is left");
  assert_eq!(last.y + last.height, 600.0);
}

#[test]
fn a_scrolling_column_keeps_its_height_and_scrolls() {
  let mut ui = TestUi::new(ui! {
    Column { gap: 0.0,
      Column { height: 100.0, scroll: true,
        for i in 0..30 { Button { text: format!("Row {i}") } }
      }
      Button { text: "After" }
    }
  });
  assert_eq!(ui.find(button("After")).rect().y, 100.0);
  let before = ui.find(button("Row 0")).rect().y;
  assert!(
    ui.scroll(button("Row 0"), 0.0, 40.0),
    "the wheel scrolls it"
  );
  assert_eq!(ui.find(button("Row 0")).rect().y, before - 40.0);
}

#[test]
fn a_filling_panel_beside_a_fixed_one_stays_in_the_window() {
  let ui = TestUi::new(ui! {
    Row { width: Length::Fill, height: Length::Fill, padding: 16.0, gap: 16.0,
      Panel { title: "Plants", width: 260.0, height: Length::Fill,
        Button { text: "Add" }
      }
      Panel { title: "Details", width: Length::Fill, height: Length::Fill,
        Button { text: "Save" }
      }
    }
  });
  assert!(ui.has(role(Role::Heading).label("Plants")));
  assert!(ui.has(role(Role::Heading).label("Details")));
  let add = ui.find(button("Add")).rect();
  let save = ui.find(button("Save")).rect();
  assert!(add.x > 16.0, "inside the panel's padding");
  assert!(save.x > 16.0 + 260.0 + 16.0, "in the second panel");
  assert!(save.x + save.width < 784.0, "inside the window's padding");
}

#[test]
fn a_heading_is_bigger_than_body_text() {
  let ui = TestUi::new(ui! {
    Column {
      Heading { text: "Title" }
      "Body"
    }
  });
  let heading = ui.find(role(Role::Heading).label("Title")).rect();
  let body = ui.find(text("Body")).rect();
  assert!(heading.height > body.height);
}

#[test]
fn a_field_shows_its_label_above_its_control() {
  let ui = TestUi::new(ui! {
    Field { label: "Name",
      Button { text: "Choose" }
    }
  });
  let label = ui.find(text("Name")).rect();
  let control = ui.find(button("Choose")).rect();
  assert!(label.y + label.height <= control.y);
}
