//! M37 "Done when" item 1 (D0047): a component passes a `Callback` it was
//! given to a child's `Callback` property as it is, and the child is not
//! built again for it. With `TestUi`: no window or GPU.

extern crate dovetail_core as dovetail;

use std::cell::Cell;

use dovetail::{Callback, Role, View, use_state};
use dovetail_controls::{Button, Column, Text};
use dovetail_macros::{component, ui};
use dovetail_testing::{TestUi, role, text};

thread_local! {
  static DONE_BUILDS: Cell<u32> = const { Cell::new(0) };
}

/// Passes `on_done` on to its button, as it was given.
#[component]
fn DoneButton(on_done: Callback<()>) -> View {
  DONE_BUILDS.set(DONE_BUILDS.get() + 1);
  ui! { Button { text: "Done", on_click: on_done } }
}

/// Makes its callback once, and has other state that builds it again.
#[component]
fn Task() -> View {
  let done = use_state(|| 0);
  let other = use_state(|| 0);
  let on_done =
    use_state(|| Callback::new(move |()| done.update(|n| *n += 1))).get();
  ui! {
    Column {
      DoneButton { on_done: on_done }
      Button { text: "Other", on_click: move |_| other.update(|n| *n += 1) }
      Text { value: format!("done {} other {}", done.get(), other.get()) }
    }
  }
}

#[test]
fn a_callback_given_to_a_component_is_passed_on_to_its_child() {
  let mut ui = TestUi::new(ui! { Task {} });
  ui.click(role(Role::Button).label("Done"));
  ui.click(role(Role::Button).label("Done"));
  assert!(ui.has(text("done 2 other 0")));
}

#[test]
fn a_child_given_the_same_callback_is_not_built_again() {
  DONE_BUILDS.set(0);
  let mut ui = TestUi::new(ui! { Task {} });
  let first = DONE_BUILDS.get();
  // The parent builds again; its child's callback is the same handler.
  ui.click(role(Role::Button).label("Other"));
  assert!(ui.has(text("done 0 other 1")));
  assert_eq!(DONE_BUILDS.get(), first, "the child was not built again");
}

#[test]
fn a_closure_kept_in_a_variable_is_taken_too() {
  #[component]
  fn Kept() -> View {
    let clicks = use_state(|| 0);
    let count = move |()| clicks.update(|n| *n += 1);
    ui! {
      Column {
        Button { text: "Count", on_click: count }
        Text { value: format!("clicks {}", clicks.get()) }
      }
    }
  }
  let mut ui = TestUi::new(ui! { Kept {} });
  ui.click(role(Role::Button).label("Count"));
  assert!(ui.has(text("clicks 1")));
}
