//! A dialog is found wherever it is in the view, even as the whole of it.

extern crate dovetail_core as dovetail;

use dovetail::{Callback, Role, View};
use dovetail_controls::{Column, Dialog, DialogButton, Text};
use dovetail_macros::ui;
use dovetail_testing::{TestUi, role};

fn dialog() -> View {
  ui! {
    Dialog {
      title: "Delete the file?",
      buttons: vec![DialogButton::new("Delete", || {})],
      on_cancel: Callback::new(|()| {}),
    }
  }
}

#[test]
fn a_dialog_that_is_the_whole_view_is_found() {
  let ui = TestUi::new(dialog());
  assert!(ui.has(role(Role::Dialog)), "{}", ui.describe());
  assert!(
    ui.has(role(Role::Button).label("Delete")),
    "{}",
    ui.describe()
  );
}

#[test]
fn a_dialog_beside_other_content_is_found() {
  let ui = TestUi::new(ui! { Column { Text { value: "x" } { dialog() } } });
  assert!(ui.has(role(Role::Dialog)), "{}", ui.describe());
  assert!(
    ui.has(role(Role::Button).label("Delete")),
    "{}",
    ui.describe()
  );
}
