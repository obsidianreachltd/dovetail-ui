//! The session chooses the pointer's shape (M32, D0040).

use std::cell::Cell;

use dovetail_core::{
  BuildContext, Callback, Component, CursorHandler, CursorIcon, Element,
  ElementKind, Length, Modifiers, PointerButton, PointerHandler, Signal, Style,
  View, use_state,
};
use dovetail_layout::FixedPitch;
use dovetail_session::{Session, SessionOptions};

/// Shows a fixed view.
struct Show;

#[derive(PartialEq)]
struct ShowProps {
  view: View,
}

impl Component for Show {
  type Props = ShowProps;

  fn build(
    props: &ShowProps,
    _: &mut BuildContext<'_>,
  ) -> View {
    props.view.clone()
  }
}

const SIZE: (f32, f32) = (200.0, 100.0);
const NONE: Modifiers = Modifiers {
  shift: false,
  control: false,
  alt: false,
  meta: false,
};

fn session_of(root: View) -> Session {
  let mut session = Session::new(
    root,
    Box::new(FixedPitch::default()),
    SessionOptions {
      title: "test".into(),
      ..Default::default()
    },
  );
  session.update(Some(SIZE));
  session
}

fn session(view: View) -> Session {
  session_of(View::component::<Show>(ShowProps { view }))
}

/// A box 50 wide and as high as the window.
fn cell() -> Element {
  Element::new(ElementKind::Box).style(Style {
    width: Length::Fixed(50.0),
    height: Length::Fill,
    ..Style::default()
  })
}

/// A row of boxes, each 50 wide, from the left.
fn row(cells: impl IntoIterator<Item = Element>) -> View {
  Element::new(ElementKind::Row)
    .style(Style {
      width: Length::Fill,
      height: Length::Fill,
      gap: 0.0,
      ..Style::default()
    })
    .children(cells.into_iter().map(View::from))
    .into()
}

/// Moves the pointer to `x`, half way down.
fn move_to(
  s: &mut Session,
  x: f32,
) {
  s.set_pointer((x, 50.0));
  s.pointer_moved(NONE);
}

#[test]
fn the_arrow_until_an_element_asks_and_nothing_outside() {
  let mut s = session(row([cell().cursor(CursorIcon::Text), cell()]));
  assert_eq!(s.cursor_icon(), None, "the pointer has not come in");
  move_to(&mut s, 75.0);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Default));
  move_to(&mut s, 25.0);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Text));
  s.pointer_left();
  assert_eq!(s.cursor_icon(), None);
}

#[test]
fn what_is_inside_takes_the_cursor_round_it_unless_it_asks_for_another() {
  let inner = |cursor: Option<CursorIcon>| {
    let e = cell().children([View::text("abc")]);
    match cursor {
      Some(c) => e.cursor(c),
      None => e,
    }
  };
  let mut s = session(
    Element::new(ElementKind::Row)
      .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        ..Style::default()
      })
      .cursor(CursorIcon::Crosshair)
      .children([
        inner(None).into(),
        inner(Some(CursorIcon::Pointer)).into(),
      ])
      .into(),
  );
  move_to(&mut s, 5.0);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Crosshair));
  move_to(&mut s, 75.0);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Pointer));
}

#[test]
fn a_held_element_keeps_its_cursor_wherever_the_pointer_goes() {
  let mut s = session(row([
    cell()
      .cursor(CursorIcon::ColResize)
      .on_pointer(PointerHandler::new(|_| {})),
    cell().cursor(CursorIcon::Text),
  ]));
  move_to(&mut s, 25.0);
  s.press(NONE, PointerButton::Primary);
  move_to(&mut s, 75.0);
  assert_eq!(
    s.cursor_icon(),
    Some(CursorIcon::ColResize),
    "the pointer ran ahead of the splitter"
  );
  s.release(NONE, PointerButton::Primary);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Text), "let go");
}

#[test]
fn busy_wins_over_disabled_and_disabled_over_what_is_asked() {
  let inside = || cell().cursor(CursorIcon::Text);
  let wrap = |e: Element| {
    Element::new(ElementKind::Row)
      .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        ..Style::default()
      })
      .children([e.into()])
  };
  let mut s = session(wrap(inside()).disabled(true).into());
  move_to(&mut s, 25.0);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Default), "disabled");

  let mut s = session(wrap(inside().disabled(true)).busy(true).into());
  move_to(&mut s, 25.0);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Progress), "busy");
}

#[test]
fn a_cursor_by_place_answers_where_it_can_and_follows_modifiers() {
  // A hand over the right half while Ctrl is held; the I-beam elsewhere.
  let link = CursorHandler::new(|q| {
    (q.x >= 25.0 && q.modifiers.control).then_some(CursorIcon::Pointer)
  });
  let mut s = session(row([cell().cursor(CursorIcon::Text).cursor_at(link)]));
  move_to(&mut s, 10.0);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Text));
  move_to(&mut s, 40.0);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Text), "no Ctrl yet");
  let ctrl = Modifiers { control: true, ..NONE };
  assert!(s.set_modifiers(ctrl), "Ctrl changes the cursor");
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Pointer));
  assert!(!s.set_modifiers(ctrl), "the same keys change nothing");
}

#[test]
fn a_cursor_by_place_is_told_the_text_under_the_pointer() {
  let seen = std::rc::Rc::new(Cell::new(None));
  let told = std::rc::Rc::clone(&seen);
  let handler = CursorHandler::new(move |q| {
    told.set(q.text_at);
    None
  });
  let mut s = session(row([cell()
    .cursor_at(handler)
    .children([View::text("abcdef")])]));
  move_to(&mut s, 1.0);
  assert_eq!(seen.get(), Some(0));
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Default), "no opinion");
}

#[test]
fn a_drag_shows_its_cursor_until_it_ends() {
  let mut s = session(row([cell().cursor(CursorIcon::Text)]));
  move_to(&mut s, 25.0);
  assert!(s.set_drag_cursor(Some(CursorIcon::Grabbing)));
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Grabbing));
  assert!(s.set_drag_cursor(None));
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Text));
}

#[test]
fn the_window_is_told_only_when_the_cursor_changes() {
  let mut s = session(row([cell().cursor(CursorIcon::Text), cell()]));
  move_to(&mut s, 10.0);
  assert_eq!(s.take_cursor_change(), Some(CursorIcon::Text));
  move_to(&mut s, 20.0);
  assert_eq!(s.take_cursor_change(), None, "still the I-beam");
  move_to(&mut s, 75.0);
  assert_eq!(s.take_cursor_change(), Some(CursorIcon::Default));
  s.pointer_left();
  assert_eq!(s.take_cursor_change(), None, "outside: nothing to set");
  move_to(&mut s, 75.0);
  assert_eq!(
    s.take_cursor_change(),
    Some(CursorIcon::Default),
    "given again after coming back"
  );
}

thread_local! {
  static BUSY: Cell<Option<Signal<bool>>> = const { Cell::new(None) };
}

/// A box that is busy while its signal says so.
struct Busy;

impl Component for Busy {
  type Props = ();

  fn build(
    _: &(),
    _: &mut BuildContext<'_>,
  ) -> View {
    let busy = use_state(|| false);
    BUSY.set(Some(busy));
    row([cell().busy(busy.get())])
  }
}

#[test]
fn the_cursor_is_chosen_again_after_layout() {
  let mut s = session_of(View::component::<Busy>(()));
  move_to(&mut s, 25.0);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Default));
  let busy = BUSY.get().expect("built");
  busy.set(true);
  s.update(Some(SIZE));
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Progress), "work started");
  busy.set(false);
  s.update(Some(SIZE));
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Default), "and ended");
}

#[test]
fn a_press_without_a_pointer_handler_keeps_the_cursor() {
  let pressed = std::rc::Rc::new(Cell::new(0));
  let p = std::rc::Rc::clone(&pressed);
  let mut s = session(row([cell()
    .cursor(CursorIcon::Pointer)
    .on_press(Callback::new(move |()| p.set(p.get() + 1)))]));
  move_to(&mut s, 25.0);
  s.press(NONE, PointerButton::Primary);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Pointer));
  s.release(NONE, PointerButton::Primary);
  assert_eq!(pressed.get(), 1);
}

#[test]
fn a_scroll_bar_shows_the_arrow_over_what_asks_for_another() {
  let tall = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fill,
      height: Length::Fixed(500.0),
      ..Style::default()
    })
    .cursor(CursorIcon::Text);
  let mut s = session(
    Element::new(ElementKind::Column)
      .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        scroll: true,
        ..Style::default()
      })
      .children([tall.into()])
      .into(),
  );
  move_to(&mut s, 100.0);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Text));
  move_to(&mut s, SIZE.0 - 2.0);
  assert_eq!(s.cursor_icon(), Some(CursorIcon::Default), "on the bar");
}

/// A cell with a press handler that writes what its pressed handler is
/// told into `told`.
fn pressable(told: std::rc::Rc<std::cell::RefCell<Vec<bool>>>) -> Element {
  cell()
    .on_press(Callback::new(|()| {}))
    .on_pressed(Callback::new(move |on| told.borrow_mut().push(on)))
}

#[test]
fn a_pressed_element_is_told_while_the_pointer_holds_it_over_it() {
  let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
  let mut s = session(row([pressable(told.clone()), cell()]));
  move_to(&mut s, 25.0);
  assert!(told.borrow().is_empty(), "not by hovering");
  s.press(NONE, PointerButton::Primary);
  assert_eq!(*told.borrow(), [true]);
  // Off it and back, with the button held.
  move_to(&mut s, 75.0);
  move_to(&mut s, 25.0);
  assert_eq!(*told.borrow(), [true, false, true]);
  s.release(NONE, PointerButton::Primary);
  assert_eq!(*told.borrow(), [true, false, true, false]);
  // The second button does not press it, and a press given up ends.
  s.press(NONE, PointerButton::Secondary);
  s.release(NONE, PointerButton::Secondary);
  assert_eq!(told.borrow().len(), 4);
  s.press(NONE, PointerButton::Primary);
  s.cancel_press();
  assert_eq!(*told.borrow(), [true, false, true, false, true, false]);
}
