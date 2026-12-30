//! D0065: a trackpad pinch on macOS comes as the wheel with Ctrl, to an
//! element that takes the wheel, and scrolls nothing.

extern crate dovetail_core as dovetail;

use std::cell::RefCell;
use std::rc::Rc;

use dovetail::{
  Callback, Element, ElementKind, Length, Role, Style, View, WheelEvent,
  WheelSource, use_state,
};
use dovetail_controls::{Camera, NumberField};
use dovetail_macros::{component, ui};
use dovetail_testing::{Find, TestUi, role};

fn canvas() -> Find {
  role(Role::Canvas).label("Plan")
}

/// `view` at its own size: the window's root fills it.
fn in_window(view: View) -> View {
  Element::new(ElementKind::Column)
    .children([view])
    .into()
}

/// A canvas that keeps each wheel event it gets.
fn canvas_ui() -> (TestUi, Rc<RefCell<Vec<WheelEvent>>>) {
  let events = Rc::new(RefCell::new(Vec::new()));
  let seen = events.clone();
  let view: View = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(200.0),
      height: Length::Fixed(100.0),
      ..Style::default()
    })
    .role(Role::Canvas)
    .label("Plan")
    .on_wheel(Callback::new(move |e: WheelEvent| {
      seen.borrow_mut().push(e)
    }))
    .into();
  (TestUi::new(in_window(view)), events)
}

#[test]
fn a_pinch_is_the_wheel_with_ctrl_and_zooms_by_its_own_scale() {
  let (mut ui, events) = canvas_ui();
  for magnification in [0.5, 0.02, -0.02, -0.5] {
    assert!(ui.pinch(canvas(), magnification));
    let e = events.borrow_mut().pop().expect("a wheel event");
    assert!(e.modifiers.control);
    assert_eq!(e.source, WheelSource::Smooth);
    assert_eq!((e.x, e.y, e.dx), (100.0, 50.0, 0.0), "about the pointer");
    let factor = Camera::wheel_factor(e.dy);
    assert!(
      (factor - (1.0 + magnification)).abs() < 1e-4,
      "{magnification} zooms by {factor}"
    );
  }
}

#[test]
fn a_pinch_that_says_nothing_is_ignored_and_a_huge_one_is_held_back() {
  let (mut ui, events) = canvas_ui();
  for magnification in [0.0, f32::NAN, f32::INFINITY] {
    assert!(!ui.pinch(canvas(), magnification));
  }
  assert!(events.borrow().is_empty());
  // Smaller than nothing has no zoom factor of its own.
  assert!(ui.pinch(canvas(), -1.5));
  let factor = Camera::wheel_factor(events.borrow()[0].dy);
  assert!((factor - 0.1).abs() < 1e-4, "{factor}");
}

#[test]
fn a_pinch_does_not_scroll() {
  let content: View = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(80.0),
      height: Length::Fixed(300.0),
      ..Style::default()
    })
    .role(Role::Image)
    .label("Long")
    .into();
  let view: View = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(100.0),
      height: Length::Fixed(60.0),
      clip: true,
      scroll: true,
      ..Style::default()
    })
    .role(Role::Group)
    .label("Page")
    .children([content])
    .into();
  let mut ui = TestUi::new(in_window(view));
  let page = || role(Role::Group).label("Page");
  let top = |ui: &TestUi| ui.find(role(Role::Image).label("Long")).rect().y;
  let before = top(&ui);
  assert!(!ui.pinch(page(), -0.2));
  assert_eq!(top(&ui), before);
  assert!(ui.scroll(page(), 0.0, 20.0), "the wheel still does");
  assert_eq!(top(&ui), before - 20.0);
}

#[component]
fn Copies() -> View {
  let number = use_state(|| 5.0);
  ui! {
    NumberField { value: number.get(), on_change: move |v| number.set(v), min: 0.0, max: 10.0, label: "Copies" }
  }
}

#[test]
fn a_pinch_does_not_step_a_number() {
  let field = || role(Role::TextInput).label("Copies");
  let mut ui = TestUi::new(ui! { Copies {} });
  ui.click(field());
  let value = |ui: &TestUi| ui.find(field()).value().map(|v| v.to_string());
  let before = value(&ui);
  ui.pinch(field(), 0.2);
  assert_eq!(value(&ui), before);
  ui.scroll(field(), 0.0, -48.0);
  assert_ne!(value(&ui), before, "the wheel still does");
}
