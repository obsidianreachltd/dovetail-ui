//! A dialog's text wraps, so all of it can be read.

extern crate dovetail_core as dovetail;

use dovetail::{Callback, Role, View};
use dovetail_controls::{Dialog, DialogButton};
use dovetail_image::Icon;
use dovetail_layout::{Content, Rect};
use dovetail_macros::ui;
use dovetail_testing::{Options, TestUi, role};

const LONG: &str = "A reason that is much too long to go on one line of a \
                    dialog, so it should go on to the next one.";

fn dialog(
  title: &str,
  message: &str,
  icon: Option<Icon>,
) -> View {
  ui! {
    Dialog {
      title: title,
      message: message,
      icon: icon,
      buttons: vec![DialogButton::new("OK", || {})],
      on_cancel: Callback::new(|()| {}),
    }
  }
}

/// The dialog's rectangle, once all the text is seen to be inside it.
#[track_caller]
fn all_inside(ui: &TestUi) -> Rect {
  let panel = ui.find(role(Role::Dialog)).rect();
  for b in ui.layout().boxes() {
    if let Content::Text { text, .. } = &b.content {
      let r = b.rect;
      assert!(
        r.x >= panel.x
          && r.x + r.width <= panel.x + panel.width
          && r.y + r.height <= panel.y + panel.height,
        "{text:?} at {r:?} is outside the dialog at {panel:?}"
      );
    }
  }
  panel
}

#[test]
fn a_long_message_goes_on_to_the_next_line_in_a_taller_dialog() {
  let short = all_inside(&TestUi::new(dialog("Oh no", "Short.", None)));
  let long = all_inside(&TestUi::new(dialog("Oh no", LONG, None)));
  assert!(long.height > short.height);
  assert!(long.width <= 520.0);
}

#[test]
fn a_path_with_no_spaces_stays_inside() {
  let path = "/a_folder_with_a_long_name".repeat(8);
  all_inside(&TestUi::new(dialog("Oh no", &path, None)));
}

#[test]
fn a_long_title_wraps_with_and_without_an_icon() {
  all_inside(&TestUi::new(dialog(LONG, "", None)));
  let icon = || Some(dovetail_image::icons::warning());
  all_inside(&TestUi::new(dialog(LONG, "", icon())));
  // A short title stays on one line beside its icon.
  let plain = all_inside(&TestUi::new(dialog("Oh no", "", None)));
  let short = all_inside(&TestUi::new(dialog("Oh no", "", icon())));
  assert_eq!(short.width, plain.width);
  assert!(short.height < plain.height + 10.0, "{short:?} {plain:?}");
}

#[test]
fn it_fits_a_narrow_window() {
  let narrow = Options {
    size: (340.0, 600.0).into(),
    ..Options::default()
  };
  let icon = Some(dovetail_image::icons::warning());
  let panel =
    all_inside(&TestUi::with_options(dialog(LONG, LONG, icon), narrow));
  assert!(panel.width <= 340.0);
}
