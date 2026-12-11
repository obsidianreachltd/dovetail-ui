//! Scrolling elements (`Style::scroll`): the wheel, limits, and keeping a
//! shown caret in view (M06). No GPU is needed.

use std::cell::Cell;

use dovetail_core::{
  BuildContext, Callback, Component, Edges, Element, ElementKind, Length,
  Signal, Style, TextCursor, Tree, View,
};
use dovetail_layout::{Content, FixedPitch, Layout};

thread_local! {
  static SCENE: Cell<Option<Signal<View>>> = const { Cell::new(None) };
}

/// Shows the view in its state; tests change the state.
struct Scene;

#[derive(PartialEq)]
struct SceneProps {
  first: View,
  share: Callback<Signal<View>>,
}

impl Component for Scene {
  type Props = SceneProps;

  fn build(
    props: &SceneProps,
    cx: &mut BuildContext<'_>,
  ) -> View {
    let first = props.first.clone();
    let view = cx.use_state(move || first);
    props.share.call(view);
    view.get()
  }
}

struct Window {
  tree: Tree,
  layout: Layout,
}

impl Window {
  fn new(view: View) -> Self {
    let mut tree = Tree::new();
    tree.mount(View::component::<Scene>(SceneProps {
      first: wrap(view),
      share: Callback::new(|s| SCENE.set(Some(s))),
    }));
    let mut w = Window { tree, layout: Layout::new() };
    w.update();
    w
  }

  fn show(
    &mut self,
    view: View,
  ) {
    SCENE.get().expect("scene").set(wrap(view));
    self.update();
  }

  fn update(&mut self) {
    self.tree.update();
    self
      .layout
      .update(&self.tree, 400.0, 300.0, &FixedPitch::default());
  }

  /// The x of the first text box, or of the first box inside the
  /// scrolling one.
  fn inner_x(&self) -> f32 {
    let boxes = self.layout.boxes();
    let outer = boxes
      .iter()
      .position(|b| matches!(&b.content, Content::Element(e) if e.style.scroll))
      .expect("a scrolling element");
    boxes[boxes[outer].children[0]].rect.x
  }
}

/// The window's root fills the window; the view goes inside it.
fn wrap(view: View) -> View {
  Element::new(ElementKind::Box)
    .children([view])
    .into()
}

/// A 100 × 28 scrolling box, with padding 4, around `child`.
fn scroller(
  child: View,
  cursor: Option<TextCursor>,
) -> View {
  let mut e = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(100.0),
      height: Length::Fixed(28.0),
      padding: Edges::all(4.0),
      clip: true,
      scroll: true,
      ..Style::default()
    })
    .children([child]);
  if let Some(cursor) = cursor {
    e = e.text_cursor(cursor);
  }
  e.into()
}

fn wide() -> View {
  Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(300.0),
      height: Length::Fixed(20.0),
      ..Style::default()
    })
    .into()
}

/// 30 characters: 252 pixels wide at the default size, 14, × 0.6.
const TEXT: &str = "abcdefghijklmnopqrstuvwxyz0123";

fn caret(
  at: usize,
  shown: bool,
) -> Option<TextCursor> {
  Some(TextCursor {
    caret: at,
    anchor: at,
    show_caret: shown,
    composing: None,
  })
}

#[test]
fn the_wheel_scrolls_within_the_content() {
  let mut w = Window::new(scroller(wide(), None));
  assert_eq!(w.inner_x(), 4.0);
  assert!(w.layout.scroll_by(50.0, 10.0, 40.0, 0.0));
  w.update();
  assert_eq!(w.inner_x(), 4.0 - 40.0);
  // The content is 300 wide in a 92-wide space: 208 at most.
  assert!(w.layout.scroll_by(50.0, 10.0, 1000.0, 0.0));
  w.update();
  assert_eq!(w.inner_x(), 4.0 - 208.0);
  assert!(
    !w.layout.scroll_by(50.0, 10.0, 10.0, 0.0),
    "already at the end"
  );
  assert!(
    !w.layout.scroll_by(50.0, 10.0, 0.0, 10.0),
    "nothing to scroll down"
  );
  assert!(!w.layout.scroll_by(300.0, 200.0, -10.0, 0.0), "not over it");
}

#[test]
fn a_shown_caret_is_kept_in_view() {
  let advance = 0.6 * dovetail_layout::DEFAULT_FONT_SIZE;
  // The caret at the end: the text moves left until the caret shows.
  let mut w = Window::new(scroller(View::text(TEXT), caret(30, true)));
  let caret_x = w.inner_x() + 30.0 * advance;
  assert!(
    caret_x + 1.0 <= 96.0 + 0.01 && caret_x >= 4.0,
    "the caret, at {caret_x}, is inside the content box"
  );
  // Back to the start: the text moves back.
  w.show(scroller(View::text(TEXT), caret(0, true)));
  assert_eq!(w.inner_x(), 4.0);
  // A caret that is not shown does not scroll.
  w.show(scroller(View::text(TEXT), caret(30, false)));
  assert_eq!(w.inner_x(), 4.0);
}

/// The area the text may draw into, from left to right.
fn text_clip(w: &Window) -> (f32, f32) {
  let text = w
    .layout
    .boxes()
    .iter()
    .find(|b| matches!(b.content, Content::Text { .. }))
    .expect("the text");
  (text.clip.x, text.clip.x + text.clip.width)
}

#[test]
fn text_wider_than_its_field_keeps_the_padding() {
  // The field is 100 wide, and its padding 4.
  let mut w = Window::new(scroller(View::text(TEXT), caret(0, true)));
  assert_eq!(text_clip(&w), (0.0, 96.0), "more text to the right");
  w.show(scroller(View::text(TEXT), caret(30, true)));
  assert_eq!(text_clip(&w), (4.0, 100.0), "more text to the left");
  w.show(scroller(View::text(TEXT), caret(15, true)));
  assert_eq!(text_clip(&w), (4.0, 96.0), "more text both ways");
  w.show(scroller(View::text(TEXT), caret(30, false)));
  assert_eq!(text_clip(&w), (4.0, 96.0), "and with no caret shown");
  // Text that fits, and what is not a text field, are left alone.
  w.show(scroller(View::text("abc"), caret(3, true)));
  assert_eq!(text_clip(&w), (0.0, 100.0));
  let w = Window::new(scroller(View::text(TEXT), None));
  assert_eq!(text_clip(&w), (0.0, 100.0));
}

#[test]
fn right_to_left_text_wider_than_its_field_keeps_the_padding() {
  let mut w = Window::new(scroller(View::text(TEXT), caret(0, true)));
  w.layout
    .set_direction(dovetail_core::LayoutDirection::RightToLeft);
  let show = |w: &mut Window, at| {
    w.show(scroller(View::text(TEXT), caret(at, true)));
    let (left, right) = text_clip(w);
    // Right to left, the field is at the window's right, 300 in.
    (left - 300.0, right - 300.0)
  };
  // The caret at the line's right end, then at its left.
  assert_eq!(show(&mut w, 30), (4.0, 100.0));
  assert_eq!(show(&mut w, 0), (0.0, 96.0));
}

#[test]
fn the_wheel_is_not_undone_until_the_caret_moves() {
  let mut w = Window::new(scroller(View::text(TEXT), caret(0, true)));
  assert!(w.layout.scroll_by(50.0, 10.0, 50.0, 0.0));
  w.update();
  assert_eq!(w.inner_x(), 4.0 - 50.0, "the caret is now out of view");
  w.update();
  assert_eq!(w.inner_x(), 4.0 - 50.0, "and stays so");
  w.show(scroller(View::text(TEXT), caret(1, true)));
  assert!(w.inner_x() >= 4.0 - 9.6, "moving the caret brings it back");
}

#[test]
fn the_wheel_passes_out_when_the_inner_element_is_at_its_end() {
  let inner = scroller(wide(), None);
  let outer: View = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(200.0),
      height: Length::Fixed(28.0),
      clip: true,
      scroll: true,
      ..Style::default()
    })
    .children([Element::new(ElementKind::Row)
      .children([inner, wide()])
      .into()])
    .into();
  let mut w = Window::new(outer);
  // The inner one goes first.
  assert!(w.layout.scroll_by(50.0, 10.0, 1000.0, 0.0));
  w.update();
  // The root is box 0, and the outer scrolling box is box 1.
  let outer_key = w.layout.boxes()[1].key.clone();
  assert_eq!(w.layout.scroll_offset(&outer_key), (0.0, 0.0));
  // At its end, the outer one scrolls.
  assert!(w.layout.scroll_by(50.0, 10.0, 30.0, 0.0));
  w.update();
  assert_eq!(w.layout.scroll_offset(&outer_key), (30.0, 0.0));
}

#[test]
fn an_element_that_takes_the_wheel_is_found_before_scrolling() {
  use dovetail_core::WheelEvent;
  let canvas: View = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(300.0),
      height: Length::Fixed(20.0),
      ..Style::default()
    })
    .on_wheel(Callback::new(|_: WheelEvent| {}))
    .into();
  let w = Window::new(scroller(canvas, None));
  let target = w
    .layout
    .wheel_target_at(50.0, 10.0)
    .expect("the canvas");
  let element = w.layout.element(&target).unwrap();
  assert!(element.on_wheel.is_some());
  assert!(
    w.layout.wheel_target_at(390.0, 290.0).is_none(),
    "not elsewhere"
  );
}

/// Five boxes, 40 wide, side by side: 200 wide in all.
fn five() -> View {
  let cell = || -> View {
    Element::new(ElementKind::Box)
      .style(Style {
        width: Length::Fixed(40.0),
        height: Length::Fixed(20.0),
        ..Style::default()
      })
      .into()
  };
  Element::new(ElementKind::Row)
    .children([cell(), cell(), cell(), cell(), cell()])
    .into()
}

#[test]
fn reveal_scrolls_just_enough_to_show_an_element() {
  // M35: windows reveal what takes focus, such as a tab past the
  // end of its bar.
  let mut w = Window::new(scroller(five(), None));
  let cell = |w: &Window, n: usize| {
    let boxes = w.layout.boxes();
    let outer = boxes
      .iter()
      .position(|b| matches!(&b.content, Content::Element(e) if e.style.scroll))
      .unwrap();
    let row = boxes[outer].children[0];
    boxes[boxes[row].children[n]].clone()
  };
  // The room is 92 wide, from 4 to 96: the third box ends at 124.
  assert!(!w.layout.reveal(&cell(&w, 1).key), "already in view");
  assert!(w.layout.reveal(&cell(&w, 2).key));
  w.update();
  let third = cell(&w, 2).rect;
  assert_eq!(third.x + third.width, 96.0, "just enough to show it");
  assert!(w.layout.reveal(&cell(&w, 4).key));
  w.update();
  assert_eq!(cell(&w, 4).rect.x + 40.0, 96.0);
  assert!(w.layout.reveal(&cell(&w, 0).key));
  w.update();
  assert_eq!(cell(&w, 0).rect.x, 4.0, "and back to the start");
}
