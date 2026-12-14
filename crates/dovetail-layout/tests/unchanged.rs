//! An update with nothing changed since the last one does no work, and any
//! change still lays out again. No GPU is needed.

use std::cell::Cell;

use dovetail_core::{
  BuildContext, Component, Edges, Element, ElementKind, Length, Signal, Size,
  Style, TextCursor, Tree, View,
};
use dovetail_layout::{FixedPitch, Layout, Measure, TextStyle};

thread_local! {
  static SCENE: Cell<Option<Signal<View>>> = const { Cell::new(None) };
}

/// Shows the view in its state; tests change the state.
struct Scene;

impl Component for Scene {
  type Props = View;

  fn build(
    first: &View,
    cx: &mut BuildContext<'_>,
  ) -> View {
    let first = first.clone();
    let view = cx.use_state(move || first);
    SCENE.set(Some(view));
    view.get()
  }
}

/// Measures as `FixedPitch` does, and counts how often it is asked.
#[derive(Default)]
struct Counting {
  calls: Cell<usize>,
}

impl Measure for Counting {
  fn text(
    &self,
    text: &str,
    font: TextStyle,
  ) -> Size {
    self.calls.set(self.calls.get() + 1);
    FixedPitch::default().text(text, font)
  }
}

/// A scrolling field, 100 wide, holding text longer than it, with a shown
/// caret at `at`. Each update places the caret, which measures the text.
fn field(at: usize) -> View {
  let field = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(100.0),
      height: Length::Fixed(28.0),
      padding: Edges::all(4.0),
      clip: true,
      scroll: true,
      ..Style::default()
    })
    .text_cursor(TextCursor {
      caret: at,
      anchor: at,
      show_caret: true,
      composing: None,
    })
    .children([View::text(
      "abcdefghijklmnopqrstuvwxyz0123",
    )]);
  Element::new(ElementKind::Box)
    .children([field.into()])
    .into()
}

fn mounted(view: View) -> Tree {
  let mut tree = Tree::new();
  tree.mount(View::component::<Scene>(view));
  tree
}

/// Updates `layout` and says whether it measured anything.
fn measures(
  layout: &mut Layout,
  tree: &Tree,
  width: f32,
) -> bool {
  let counting = Counting::default();
  layout.update(tree, width, 300.0, &counting);
  counting.calls.get() > 0
}

/// The x of the text inside the field.
fn text_x(layout: &Layout) -> f32 {
  let boxes = layout.boxes();
  boxes[boxes.len() - 1].rect.x
}

#[test]
fn an_update_with_nothing_changed_does_no_work() {
  let tree = mounted(field(30));
  let mut layout = Layout::new();
  assert!(measures(&mut layout, &tree, 400.0));
  // The first update made the field's scroll state; the second settles it.
  measures(&mut layout, &tree, 400.0);
  let boxes = layout.boxes().len();
  let counting = Counting::default();
  let changes = layout.update(&tree, 400.0, 300.0, &counting);
  assert_eq!(counting.calls.get(), 0, "nothing was measured");
  assert_eq!(changes.damage_bounds(), None);
  assert_eq!(changes.stats.boxes, boxes);
  assert_eq!(changes.stats.reused, boxes);
  assert_eq!(changes.stats.laid_out, 0);
  assert_eq!(layout.boxes().len(), boxes, "the boxes are kept");
}

#[test]
fn a_change_to_the_tree_lays_out_again() {
  let mut tree = mounted(field(30));
  let mut layout = Layout::new();
  measures(&mut layout, &tree, 400.0);
  measures(&mut layout, &tree, 400.0);
  let scrolled = text_x(&layout);
  SCENE.get().expect("scene").set(field(0));
  tree.update();
  assert!(measures(&mut layout, &tree, 400.0));
  assert!(text_x(&layout) > scrolled, "the caret at the start shows");
}

#[test]
fn a_new_size_lays_out_again() {
  let tree = mounted(field(30));
  let mut layout = Layout::new();
  measures(&mut layout, &tree, 400.0);
  measures(&mut layout, &tree, 400.0);
  assert!(measures(&mut layout, &tree, 500.0));
  assert_eq!(layout.boxes()[0].rect.width, 500.0);
}

#[test]
fn scrolling_lays_out_again() {
  let tree = mounted(field(0));
  let mut layout = Layout::new();
  measures(&mut layout, &tree, 400.0);
  measures(&mut layout, &tree, 400.0);
  let before = text_x(&layout);
  assert!(layout.scroll_by(50.0, 10.0, 40.0, 0.0));
  layout.update(&tree, 400.0, 300.0, &FixedPitch::default());
  assert_eq!(text_x(&layout), before - 40.0);
}

#[test]
fn another_tree_lays_out_again() {
  let first = mounted(field(30));
  let second = mounted(field(0));
  let mut layout = Layout::new();
  measures(&mut layout, &first, 400.0);
  measures(&mut layout, &first, 400.0);
  assert!(measures(&mut layout, &second, 400.0));
}
