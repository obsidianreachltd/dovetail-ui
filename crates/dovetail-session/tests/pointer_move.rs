//! Moves with no button held reach the element that asks for them (D0054).

use std::cell::RefCell;
use std::rc::Rc;

use dovetail_core::{
  BuildContext, Callback, Component, CursorIcon, Element, ElementKind, Length,
  Modifiers, PointerButton, PointerEvent, PointerHandler, PointerKind, Signal,
  Style, View, use_state,
};
use dovetail_layout::FixedPitch;
use dovetail_session::{Session, SessionOptions};

const SIZE: (f32, f32) = (200.0, 100.0);
const NONE: Modifiers = Modifiers {
  shift: false,
  control: false,
  alt: false,
  meta: false,
};

type Log = Rc<RefCell<Vec<String>>>;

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

fn session_of(root: View) -> Session {
  let mut session = Session::new(
    root,
    Box::new(FixedPitch::default()),
    SessionOptions::default(),
  );
  session.update(Some(SIZE));
  session
}

fn session(view: impl Into<View>) -> Session {
  session_of(View::component::<Show>(ShowProps { view: view.into() }))
}

fn sized(
  width: f32,
  height: f32,
) -> Element {
  Element::new(ElementKind::Box).style(Style {
    width: Length::Fixed(width),
    height: Length::Fixed(height),
    ..Style::default()
  })
}

fn row(children: impl IntoIterator<Item = Element>) -> Element {
  Element::new(ElementKind::Row)
    .style(Style { gap: 0.0, ..Style::default() })
    .children(children.into_iter().map(View::from))
}

/// Notes `name` and the place of each event.
fn follow(
  log: &Log,
  name: &'static str,
) -> PointerHandler {
  let log = Rc::clone(log);
  PointerHandler::new(move |e: &PointerEvent| {
    assert_eq!(e.kind, PointerKind::Move);
    assert_eq!(e.clicks, 0, "no button is held");
    log
      .borrow_mut()
      .push(format!("{name} {},{}", e.x, e.y));
  })
}

fn move_to(
  s: &mut Session,
  at: (f32, f32),
) {
  s.set_pointer(at);
  s.pointer_moved(NONE);
}

fn take(log: &Log) -> Vec<String> {
  std::mem::take(&mut log.borrow_mut())
}

#[test]
fn moves_are_told_from_the_elements_corner() {
  let log = Log::default();
  let mut s = session(row([
    sized(50.0, 50.0),
    sized(50.0, 50.0).on_pointer_move(follow(&log, "b")),
  ]));
  move_to(&mut s, (20.0, 10.0));
  assert!(take(&log).is_empty(), "it is not under the pointer");
  move_to(&mut s, (60.0, 10.0));
  move_to(&mut s, (65.0, 12.0));
  assert_eq!(take(&log), ["b 10,10", "b 15,12"]);
  s.update(Some(SIZE));
  assert!(take(&log).is_empty(), "nothing moved");
  s.pointer_left();
  s.update(Some(SIZE));
  assert!(take(&log).is_empty());
  move_to(&mut s, (65.0, 12.0));
  assert_eq!(take(&log), ["b 15,12"], "it came back to the same place");
}

#[test]
fn only_the_nearest_element_that_asks_is_told() {
  let log = Log::default();
  let inner = sized(50.0, 50.0).on_pointer_move(follow(&log, "inner"));
  let plain = sized(50.0, 50.0);
  let mut s =
    session(row([inner, plain]).on_pointer_move(follow(&log, "outer")));
  move_to(&mut s, (10.0, 10.0));
  move_to(&mut s, (60.0, 10.0));
  assert_eq!(take(&log), ["inner 10,10", "outer 60,10"]);
}

#[test]
fn nothing_is_told_while_a_button_is_held() {
  for button in [
    PointerButton::Primary,
    PointerButton::Middle,
    PointerButton::Secondary,
  ] {
    let log = Log::default();
    let mut s = session(sized(100.0, 100.0).on_pointer_move(follow(&log, "a")));
    move_to(&mut s, (10.0, 10.0));
    s.press(NONE, button);
    take(&log);
    move_to(&mut s, (20.0, 20.0));
    s.update(Some(SIZE));
    assert!(take(&log).is_empty(), "{button:?} is held");
    s.release(NONE, button);
    assert_eq!(take(&log), ["a 20,20"], "told where it was let go");
    s.press(NONE, button);
    s.release(NONE, button);
    assert!(take(&log).is_empty(), "a click does not move it");
  }
}

/// `on_pointer` still gets only a press and what follows it.
#[test]
fn the_press_handler_gets_no_new_moves() {
  let (log, kinds) = (Log::default(), Log::default());
  let k = Rc::clone(&kinds);
  let mut s = session(
    sized(100.0, 100.0)
      .on_pointer_move(follow(&log, "a"))
      .on_pointer(PointerHandler::new(move |e| {
        k.borrow_mut().push(format!("{:?}", e.kind));
      })),
  );
  move_to(&mut s, (10.0, 10.0));
  assert!(take(&kinds).is_empty());
  s.press(NONE, PointerButton::Primary);
  move_to(&mut s, (20.0, 20.0));
  s.release(NONE, PointerButton::Primary);
  move_to(&mut s, (30.0, 30.0));
  assert_eq!(take(&kinds), ["Down", "Move", "Up"]);
  assert_eq!(take(&log), ["a 10,10", "a 20,20", "a 30,30"]);
}

#[test]
fn nothing_is_told_during_a_drag() {
  let log = Log::default();
  let mut s = session(sized(100.0, 100.0).on_pointer_move(follow(&log, "a")));
  move_to(&mut s, (10.0, 10.0));
  s.press(NONE, PointerButton::Primary);
  take(&log);
  // The drag takes the press; the window only learns where the pointer is.
  s.cancel_press();
  s.set_pointer((20.0, 20.0));
  s.update(Some(SIZE));
  assert!(take(&log).is_empty(), "the button is still down");
  s.release(NONE, PointerButton::Primary);
  assert_eq!(take(&log), ["a 20,20"]);
  // A drag from another window, over this one.
  s.set_drag_cursor(Some(CursorIcon::Grabbing));
  s.set_pointer((30.0, 30.0));
  s.update(Some(SIZE));
  assert!(take(&log).is_empty());
}

/// A gap that can change, then a box that follows the pointer.
struct Shifts;

#[derive(PartialEq)]
struct ShiftsProps {
  follow: PointerHandler,
  gap: Callback<Signal<f32>>,
}

impl Component for Shifts {
  type Props = ShiftsProps;

  fn build(
    props: &ShiftsProps,
    _: &mut BuildContext<'_>,
  ) -> View {
    let gap = use_state(|| 0.0f32);
    props.gap.call(gap);
    row([
      sized(gap.get(), 100.0),
      sized(100.0, 100.0).on_pointer_move(props.follow.clone()),
    ])
    .into()
  }
}

#[test]
fn a_still_pointer_is_told_when_the_element_moves_under_it() {
  let log = Log::default();
  let gap = Rc::new(RefCell::new(None));
  let g = Rc::clone(&gap);
  let mut s = session_of(View::component::<Shifts>(ShiftsProps {
    follow: follow(&log, "a"),
    gap: Callback::new(move |s| *g.borrow_mut() = Some(s)),
  }));
  let gap = gap.borrow().expect("built");
  move_to(&mut s, (40.0, 10.0));
  take(&log);
  gap.set(30.0);
  s.update(Some(SIZE));
  assert_eq!(take(&log), ["a 10,10"], "once, at its new place");
  gap.set(60.0);
  s.update(Some(SIZE));
  assert!(take(&log).is_empty(), "it is no longer under the pointer");
}
