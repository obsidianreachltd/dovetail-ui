//! M35 step 13, D0044: scroll bars that hide fade in while the content
//! scrolls and out a second after, widen smoothly under the pointer, and
//! change at once with less motion. Bars the system always shows stay
//! shown.

use std::time::Duration;

use dovetail_core::host::{TestClock, set_clock};
use dovetail_core::{
  BuildContext, Component, Element, ElementKind, Length, Modifiers, Style,
  SystemSettings, View, WheelSource,
};
use dovetail_layout::FixedPitch;
use dovetail_session::{Session, SessionOptions};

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

/// A scrolling box, which as the window's root fills it, with 300 pixels
/// of content: a vertical bar along its right edge.
fn session(
  overlay: bool,
  reduce_motion: bool,
) -> Session {
  let content: View = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(80.0),
      height: Length::Fixed(300.0),
      ..Style::default()
    })
    .into();
  let view: View = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(100.0),
      height: Length::Fixed(60.0),
      clip: true,
      scroll: true,
      ..Style::default()
    })
    .children([content])
    .into();
  let system = SystemSettings {
    overlay_scrollbars: overlay,
    reduce_motion,
    ..SystemSettings::default()
  };
  let mut session = Session::new(
    View::component::<Show>(ShowProps { view }),
    Box::new(FixedPitch::default()),
    SessionOptions {
      title: "test".into(),
      settings: system.into(),
      ..Default::default()
    },
  );
  session.update(Some((200.0, 100.0)));
  session
}

/// The middle of the bar's track, while it is shown.
fn on_bar(session: &Session) -> (f32, f32) {
  let track = session.scrollbars()[0].bar.track;
  (track.x + track.width / 2.0, track.y + 10.0)
}

/// How far the one bar is shown and how wide, or `None` with no bar.
fn bar(session: &Session) -> Option<(f32, f32)> {
  let bars = session.scrollbars();
  assert!(bars.len() <= 1);
  bars.first().map(|b| (b.shown, b.wide))
}

fn wheel(session: &mut Session) {
  session.set_pointer((50.0, 30.0));
  assert!(session.wheel(0.0, 20.0, WheelSource::Smooth, Modifiers::default()));
}

#[test]
fn bars_that_hide_fade_in_while_scrolling_and_out_after() {
  let clock = TestClock::install();
  let mut s = session(true, false);
  assert_eq!(bar(&s), None, "hidden at first");
  wheel(&mut s);
  // At once, the bar has only begun to fade in.
  let shown = bar(&s).map_or(0.0, |b| b.0);
  assert!(shown < 0.5, "{shown}");
  assert!(s.next_deadline().is_some(), "drawn again as it fades");
  clock.advance(Duration::from_millis(60));
  assert!(s.tick(dovetail_core::now()), "still moving");
  let (half, _) = bar(&s).unwrap();
  assert!(half > shown && half < 1.0, "{half}");
  clock.advance(Duration::from_millis(100));
  s.tick(dovetail_core::now());
  assert_eq!(bar(&s), Some((1.0, 0.0)), "shown and thin");
  // A second after scrolling stops it fades out.
  clock.advance(Duration::from_millis(900));
  assert!(s.tick(dovetail_core::now()), "it starts to hide");
  clock.advance(Duration::from_millis(60));
  s.tick(dovetail_core::now());
  let (fading, _) = bar(&s).expect("fading out");
  assert!(fading < 1.0, "{fading}");
  clock.advance(Duration::from_millis(200));
  s.tick(dovetail_core::now());
  assert_eq!(bar(&s), None, "hidden again");
  assert!(!s.tick(dovetail_core::now()), "nothing left to draw");
  set_clock(None);
}

#[test]
fn a_bar_widens_smoothly_under_the_pointer() {
  let clock = TestClock::install();
  let mut s = session(false, false);
  assert_eq!(bar(&s), Some((1.0, 0.0)), "always shown, and thin");
  s.set_pointer(on_bar(&s));
  s.pointer_moved(Modifiers::default());
  let (_, wide) = bar(&s).unwrap();
  assert!(wide < 0.5, "{wide}");
  clock.advance(Duration::from_millis(60));
  s.tick(dovetail_core::now());
  let (_, half) = bar(&s).unwrap();
  assert!(half > wide && half < 1.0, "{half}");
  clock.advance(Duration::from_millis(100));
  s.tick(dovetail_core::now());
  assert_eq!(bar(&s), Some((1.0, 1.0)), "wide");
  // Away from the bar it narrows again.
  s.set_pointer((20.0, 20.0));
  s.pointer_moved(Modifiers::default());
  clock.advance(Duration::from_millis(200));
  s.tick(dovetail_core::now());
  assert_eq!(bar(&s), Some((1.0, 0.0)), "thin again");
  set_clock(None);
}

#[test]
fn less_motion_changes_bars_at_once() {
  let _clock = TestClock::install();
  let mut s = session(true, true);
  wheel(&mut s);
  assert_eq!(bar(&s), Some((1.0, 0.0)), "shown at once");
  s.set_pointer(on_bar(&s));
  s.pointer_moved(Modifiers::default());
  assert_eq!(bar(&s), Some((1.0, 1.0)), "wide at once");
  assert!(!s.tick(dovetail_core::now()), "nothing moving");
  set_clock(None);
}
