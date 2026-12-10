extern crate dovetail_core as dovetail;

use dovetail::{Callback, View};
use dovetail_macros::{component, ui};

#[component]
fn Pick(on_pick: Callback<u32>) -> View {
  let _ = on_pick;
  View::Empty
}

#[component]
fn Passes(on_done: Callback<()>) -> View {
  // A callback of the wrong type, passed on.
  ui! { Pick { on_pick: on_done } }
}

fn main() {
  // A closure that takes the wrong argument.
  let _ = ui! { Pick { on_pick: |text: &str| { let _ = text; } } };
}
