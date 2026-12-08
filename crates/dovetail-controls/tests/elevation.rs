//! M35 step 9: floating things stand out by elevation. Tooltips, a
//! select's list and dialogs have a shadow and no line round them, and a
//! flat theme, such as high contrast, gives them a line and no shadow.

extern crate dovetail_core as dovetail;

use std::time::Duration;

use dovetail::{Role, Shadow, View};
use dovetail_controls::{Column, Dialog, DialogButton, IconButton, Select};
use dovetail_image::icons;
use dovetail_macros::{component, ui};
use dovetail_testing::{Find, TestUi, role};
use dovetail_theme::{Elevation, Theme, ThemeData};

fn data(flat: bool) -> ThemeData {
  if flat {
    ThemeData::light().high_contrast()
  } else {
    ThemeData::light()
  }
}

#[component]
fn Pieces(flat: bool) -> View {
  ui! {
    Theme {
      data: data(flat),
      Column {
        IconButton { icon: icons::close(), label: "Close" }
        Select {
          options: vec!["Apple".to_string(), "Banana".to_string()],
          label: "Fruit",
        }
      }
    }
  }
}

#[component]
fn Asking(flat: bool) -> View {
  ui! {
    Theme {
      data: data(flat),
      Dialog {
        title: "Save changes?",
        buttons: vec![DialogButton::new("Save", || {})],
        on_cancel: |()| {},
      }
    }
  }
}

/// The shadow and the width of the line round the element `search` finds.
fn raised(
  ui: &TestUi,
  search: Find,
) -> (Option<Shadow>, f32) {
  let key = ui
    .find(search)
    .node()
    .key
    .clone()
    .expect("an element");
  let style = &ui.layout().element(&key).expect("laid out").style;
  (style.shadow, style.border.width)
}

#[test]
fn a_tooltip_and_a_select_list_float_with_a_shadow() {
  let theme = ThemeData::light();
  let floating = theme.elevation_look(Elevation::Floating).shadow;
  assert!(floating.is_some());
  let mut ui = TestUi::new(ui! { Pieces { flat: false } });
  ui.hover(role(Role::Button).label("Close"));
  ui.advance(Duration::from_secs(1));
  assert_eq!(raised(&ui, role(Role::Tooltip)), (floating, 0.0));
  ui.leave();
  ui.click(role(Role::ComboBox).label("Fruit"));
  assert_eq!(raised(&ui, role(Role::ListBox)), (floating, 0.0));
  let key = ui.find(role(Role::ListBox)).node().key.clone();
  let style = &ui.layout().element(&key.unwrap()).unwrap().style;
  assert_eq!(style.background, theme.menu_look().background);
}

#[test]
fn a_dialog_floats_highest() {
  let theme = ThemeData::light();
  let dialog = theme.elevation_look(Elevation::Dialog).shadow;
  let floating = theme.elevation_look(Elevation::Floating).shadow;
  assert!(dialog.unwrap().blur > floating.unwrap().blur);
  let ui = TestUi::new(ui! { Asking { flat: false } });
  assert_eq!(raised(&ui, role(Role::Dialog)), (dialog, 0.0));
}

#[test]
fn a_flat_theme_draws_a_line_in_place_of_a_shadow() {
  let mut ui = TestUi::new(ui! { Pieces { flat: true } });
  ui.hover(role(Role::Button).label("Close"));
  ui.advance(Duration::from_secs(1));
  // A tooltip is filled with the text colour, so it needs no line.
  assert_eq!(raised(&ui, role(Role::Tooltip)).0, None);
  ui.leave();
  ui.click(role(Role::ComboBox).label("Fruit"));
  assert_eq!(raised(&ui, role(Role::ListBox)), (None, 1.0));
  let ui = TestUi::new(ui! { Asking { flat: true } });
  assert_eq!(raised(&ui, role(Role::Dialog)), (None, 1.0));
}
