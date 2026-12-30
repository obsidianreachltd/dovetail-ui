//! An element that asks is told when the pointer itself moves onto it, not
//! when it appears or moves under a still pointer (D0062).

use std::cell::RefCell;
use std::rc::Rc;

use dovetail_core::{
  BuildContext, Callback, Component, Element, ElementKind, Length, Modifiers,
  Signal, Style, View, use_state,
};
use dovetail_layout::FixedPitch;
use dovetail_session::{Session, SessionOptions};

const SIZE: (f32, f32) = (200.0, 100.0);

type Log = Rc<RefCell<Vec<&'static str>>>;

/// Two boxes, `a` and `b`, 50 wide and side by side inside `row`, after a
/// gap that can change.
struct Boxes;

#[derive(PartialEq)]
struct BoxesProps {
  told: Callback<&'static str>,
  gap: Callback<Signal<f32>>,
}

impl Component for Boxes {
  type Props = BoxesProps;

  fn build(
    props: &BoxesProps,
    _: &mut BuildContext<'_>,
  ) -> View {
    let gap = use_state(|| 0.0f32);
    props.gap.call(gap);
    let tell = |name: &'static str| {
      let told = props.told.clone();
      Callback::new(move |()| told.call(name))
    };
    let sized = |width: f32| {
      Element::new(ElementKind::Box).style(Style {
        width: Length::Fixed(width),
        height: Length::Fixed(50.0),
        ..Style::default()
      })
    };
    Element::new(ElementKind::Row)
      .style(Style { gap: 0.0, ..Style::default() })
      .on_pointer_enter(tell("row"))
      .children([
        sized(gap.get()).into(),
        sized(50.0).on_pointer_enter(tell("a")).into(),
        sized(50.0).on_pointer_enter(tell("b")).into(),
      ])
      .into()
  }
}

fn start() -> (Session, Log, Signal<f32>) {
  let log = Log::default();
  let gap = Rc::new(RefCell::new(None));
  let (l, g) = (Rc::clone(&log), Rc::clone(&gap));
  let mut session = Session::new(
    View::component::<Boxes>(BoxesProps {
      told: Callback::new(move |name| l.borrow_mut().push(name)),
      gap: Callback::new(move |s| *g.borrow_mut() = Some(s)),
    }),
    Box::new(FixedPitch::default()),
    SessionOptions::default(),
  );
  session.update(Some(SIZE));
  let gap = gap.borrow().expect("built");
  (session, log, gap)
}

fn move_to(
  s: &mut Session,
  x: f32,
) {
  s.set_pointer((x, 10.0));
  s.pointer_moved(Modifiers::default());
}

fn take(log: &Log) -> Vec<&'static str> {
  std::mem::take(&mut log.borrow_mut())
}

#[test]
fn it_is_told_once_each_time_the_pointer_comes() {
  let (mut s, log, _) = start();
  move_to(&mut s, 10.0);
  assert_eq!(take(&log), ["a", "row"], "nearest first");
  move_to(&mut s, 20.0);
  assert!(take(&log).is_empty(), "it was there already");
  move_to(&mut s, 60.0);
  assert_eq!(take(&log), ["b"]);
  move_to(&mut s, 20.0);
  assert_eq!(take(&log), ["a"]);
  s.pointer_left();
  assert!(take(&log).is_empty());
  move_to(&mut s, 20.0);
  assert_eq!(take(&log), ["a", "row"], "it came back into the window");
}

#[test]
fn an_element_put_under_a_still_pointer_is_told_when_it_moves() {
  let (mut s, log, gap) = start();
  move_to(&mut s, 60.0);
  take(&log);
  gap.set(50.0);
  s.update(Some(SIZE));
  assert!(take(&log).is_empty(), "the pointer did not move");
  move_to(&mut s, 60.0);
  assert!(take(&log).is_empty(), "a move to where it was is no move");
  move_to(&mut s, 61.0);
  assert_eq!(take(&log), ["a"]);
}

#[test]
fn one_that_went_and_came_back_is_told_again() {
  let (mut s, log, gap) = start();
  move_to(&mut s, 60.0);
  take(&log);
  for to in [50.0, 0.0] {
    gap.set(to);
    s.update(Some(SIZE));
  }
  assert!(take(&log).is_empty());
  move_to(&mut s, 61.0);
  assert_eq!(take(&log), ["b"]);
}
