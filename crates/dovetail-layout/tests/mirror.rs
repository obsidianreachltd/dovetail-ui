//! Right-to-left layout (M22): each box's children are mirrored across it,
//! scrolling starts at the right, and an element or a component can choose
//! its own direction. No GPU is needed.

use dovetail_core::{
  Axis, BuildContext, Component, Edges, Element, ElementKind, LayoutDirection,
  Length, Rect, Style, Tree, View, provide_context,
};
use dovetail_layout::{Content, FixedPitch, Layout, LayoutBox};

/// A box of `width` × 20, named by its width.
fn block(width: f32) -> View {
  Element::new(ElementKind::Box)
    .label(format!("{width}"))
    .style(Style {
      width: Length::Fixed(width),
      height: Length::Fixed(20.0),
      ..Style::default()
    })
    .into()
}

/// A row 400 wide with 10 of padding on the left, holding boxes 50 and
/// 30 wide.
fn row() -> Element {
  Element::new(ElementKind::Row)
    .style(Style {
      width: Length::Fixed(400.0),
      padding: Edges { left: 10.0, ..Edges::default() },
      gap: 5.0,
      ..Style::default()
    })
    .children([block(50.0), block(30.0)])
}

/// Shows the view it is given.
struct Root;

impl Component for Root {
  type Props = View;

  fn build(
    view: &View,
    _: &mut BuildContext<'_>,
  ) -> View {
    view.clone()
  }
}

/// Shows the view it is given, right to left, as `Localised` does in
/// Arabic.
struct RightToLeft;

impl Component for RightToLeft {
  type Props = View;

  fn build(
    view: &View,
    _: &mut BuildContext<'_>,
  ) -> View {
    provide_context(LayoutDirection::RightToLeft);
    view.clone()
  }
}

fn laid_out(
  view: View,
  direction: LayoutDirection,
) -> Layout {
  let mut tree = Tree::new();
  tree.mount(View::component::<Root>(view));
  tree.update();
  let mut layout = Layout::new();
  layout.set_direction(direction);
  layout.update(&tree, 400.0, 300.0, &FixedPitch::default());
  layout
}

/// Where the box labelled `label` is.
fn rect(
  layout: &Layout,
  label: &str,
) -> Rect {
  find(layout, label).rect
}

fn find<'a>(
  layout: &'a Layout,
  label: &str,
) -> &'a LayoutBox {
  layout
    .boxes()
    .iter()
    .find(|b| {
      matches!(&b.content, Content::Element(e)
        if e.label.as_deref() == Some(label))
    })
    .unwrap_or_else(|| panic!("no box labelled {label}"))
}

#[test]
fn a_row_runs_from_the_right_with_its_padding_there() {
  let ltr = laid_out(row().into(), LayoutDirection::LeftToRight);
  assert_eq!(rect(&ltr, "50").x, 10.0);
  assert_eq!(rect(&ltr, "30").x, 65.0);

  let rtl = laid_out(row().into(), LayoutDirection::RightToLeft);
  // The first box is at the right, inside the padding, now on the right.
  assert_eq!(rect(&rtl, "50").x, 400.0 - 10.0 - 50.0);
  assert_eq!(rect(&rtl, "30").x, 400.0 - 10.0 - 50.0 - 5.0 - 30.0);
  assert_eq!(rect(&rtl, "50").y, rect(&ltr, "50").y);
  assert_eq!(find(&rtl, "50").direction, LayoutDirection::RightToLeft);
}

#[test]
fn alignment_to_the_start_is_on_the_right() {
  let column: View = Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fixed(300.0),
      ..Style::default()
    })
    .children([block(40.0)])
    .into();
  let rtl = laid_out(column, LayoutDirection::RightToLeft);
  // The column is at the window's right, and the box at the column's.
  assert_eq!(rect(&rtl, "40").x, 400.0 - 40.0);
}

#[test]
fn an_element_can_keep_left_to_right() {
  let kept: View = Element::new(ElementKind::Row)
    .label("kept")
    .style(Style {
      width: Length::Fixed(200.0),
      ..Style::default()
    })
    .children([block(50.0), block(30.0)])
    .keep_left_to_right()
    .into();
  let outer: View = Element::new(ElementKind::Row)
    .style(Style {
      width: Length::Fixed(400.0),
      ..Style::default()
    })
    .children([kept])
    .into();
  let rtl = laid_out(outer, LayoutDirection::RightToLeft);
  // The element moves to the right with the rest...
  assert_eq!(rect(&rtl, "kept").x, 200.0);
  // ...but what is inside it runs from its left.
  assert_eq!(rect(&rtl, "50").x, 200.0);
  assert_eq!(rect(&rtl, "30").x, 250.0);
  assert_eq!(find(&rtl, "kept").direction, LayoutDirection::LeftToRight);
}

#[test]
fn a_component_can_give_the_direction() {
  let view = View::component::<RightToLeft>(row().into());
  let layout = laid_out(view, LayoutDirection::LeftToRight);
  assert_eq!(rect(&layout, "50").x, 340.0);
}

/// A 200 × 100 scrolling box around a child of `width` × `height`.
fn scroller(
  width: f32,
  height: f32,
) -> View {
  let child: View = Element::new(ElementKind::Box)
    .label("content")
    .style(Style {
      width: Length::Fixed(width),
      height: Length::Fixed(height),
      ..Style::default()
    })
    .into();
  let scroller: View = Element::new(ElementKind::Box)
    .label("scroller")
    .style(Style {
      width: Length::Fixed(200.0),
      height: Length::Fixed(100.0),
      clip: true,
      scroll: true,
      ..Style::default()
    })
    .children([child])
    .into();
  Element::new(ElementKind::Box)
    .children([scroller])
    .into()
}

#[test]
fn scrolling_starts_at_the_right_and_follows_the_pointer() {
  let mut tree = Tree::new();
  tree.mount(View::component::<Root>(scroller(600.0, 300.0)));
  tree.update();
  let mut layout = Layout::new();
  layout.set_direction(LayoutDirection::RightToLeft);
  let measure = FixedPitch::default();
  layout.update(&tree, 400.0, 300.0, &measure);

  // The scroller is at the right of the window, and the content's right
  // edge lines up with its right edge.
  let view = rect(&layout, "scroller");
  assert_eq!(view.x, 200.0);
  let content = rect(&layout, "content");
  assert_eq!(content.x + content.width, view.x + view.width);

  // Measured from the left, it is scrolled as far as it goes.
  let key = find(&layout, "scroller").key.clone();
  let (offset, max) = layout.scroll_extent(&key).unwrap();
  assert_eq!((offset.x, max.x), (400.0, 400.0));

  // The vertical bar is on the left, and the thumb across at the right.
  let bars = layout.scrollbars();
  let vertical = bars
    .iter()
    .find(|b| b.axis == Axis::Vertical)
    .unwrap();
  assert_eq!(vertical.track.x, view.x);
  let across = bars
    .iter()
    .find(|b| b.axis == Axis::Horizontal)
    .unwrap();
  let ends = (
    across.thumb.x + across.thumb.width,
    across.track.x + across.track.width,
  );
  assert!((ends.0 - ends.1).abs() < 0.01, "{ends:?}");

  // The wheel towards the left shows more of the left: the content moves
  // right, as it does under the pointer in any window.
  assert!(layout.scroll_by(250.0, 50.0, -50.0, 0.0));
  layout.update(&tree, 400.0, 300.0, &measure);
  assert_eq!(rect(&layout, "content").x, content.x + 50.0);
  assert_eq!(layout.scroll_extent(&key).unwrap().0.x, 350.0);

  // Scrolling to the left end, measured from the left, shows it.
  assert!(layout.scroll_to(&key, Some(0.0), None));
  layout.update(&tree, 400.0, 300.0, &measure);
  assert_eq!(rect(&layout, "content").x, view.x);
}
