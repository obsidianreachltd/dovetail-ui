//! M26: text that wraps, styled pieces, paragraph styles, and the caret
//! and hit test across them, with fixed-pitch measuring (each character
//! 0.6 em wide, each line 1.25 em high).

use std::rc::Rc;

use dovetail_core::{
  BuildContext, Component, Element, ElementKind, FontWeight, Length,
  ParagraphStyle, RichText, SpanStyle, Style, TextAlign, TextCursor, TextSpan,
  Tree, View,
};
use dovetail_layout::{
  Content, FixedPitch, Layout, TextLines, TextStyle, cursor_geometry, lay_out,
};

/// 10-pixel text: 6 pixels a character, 12.5 a line.
const M: FixedPitch = FixedPitch { advance: 0.6, line: 1.25 };

fn style() -> TextStyle {
  TextStyle::from(10.0)
}

fn texts(
  lines: &TextLines,
  text: &str,
) -> Vec<String> {
  lines
    .lines
    .iter()
    .map(|l| text[l.range.clone()].to_owned())
    .collect()
}

#[test]
fn text_wraps_at_spaces_with_spaces_hanging() {
  let text = "the quick brown fox";
  // 60 pixels: ten characters.
  let l = lay_out(text, style(), None, Some(60.0), None, &M);
  assert_eq!(texts(&l, text), ["the quick ", "brown fox"]);
  assert_eq!(
    l.lines[0].width, 54.0,
    "the space at the end does not count"
  );
  assert_eq!(l.lines[1].y, 12.5);
  assert_eq!(l.height, 25.0);
  // Without wrapping, one line.
  let one = lay_out(text, style(), None, None, None, &M);
  assert_eq!(one.lines.len(), 1);
  assert!((one.width - 114.0).abs() < 1e-3);
}

#[test]
fn a_word_wider_than_the_line_breaks_between_letters() {
  let text = "abcdefghijkl xy";
  let l = lay_out(text, style(), None, Some(30.0), None, &M);
  assert_eq!(
    texts(&l, text),
    ["abcde", "fghij", "kl xy"],
    "kl xy is 30 wide"
  );
}

#[test]
fn line_breaks_start_paragraphs_and_hyphens_allow_breaks() {
  let text = "well-known\n\nend";
  let l = lay_out(text, style(), None, Some(36.0), None, &M);
  assert_eq!(texts(&l, text), ["well-", "known", "", "end"]);
  let paragraphs: Vec<usize> = l.lines.iter().map(|x| x.paragraph).collect();
  assert_eq!(paragraphs, [0, 0, 1, 2]);
  assert!(!l.lines[0].ends_paragraph && l.lines[1].ends_paragraph);
}

#[test]
fn spans_give_pieces_their_own_size_and_the_line_its_height() {
  let text = "small BIG small";
  let rich = RichText {
    spans: vec![TextSpan {
      start: 6,
      end: 9,
      style: SpanStyle {
        size: Some(20.0),
        weight: Some(FontWeight::BOLD),
        underline: true,
        ..SpanStyle::default()
      },
    }],
    paragraphs: Vec::new(),
  };
  let l = lay_out(text, style(), Some(&rich), None, None, &M);
  let line = &l.lines[0];
  let ranges: Vec<_> = line
    .pieces
    .iter()
    .map(|p| p.range.clone())
    .collect();
  assert_eq!(ranges, [0..6, 6..9, 9..15]);
  let big = &line.pieces[1];
  assert_eq!((big.x, big.width), (36.0, 36.0));
  assert_eq!(big.style.weight, FontWeight::BOLD);
  assert!(big.look.underline);
  assert_eq!(line.height, 25.0, "the tallest piece");
  assert_eq!(line.ascent, 16.0);
  assert_eq!(line.pieces[2].x, 72.0);
}

#[test]
fn paragraphs_line_up_indent_and_carry_marks() {
  let text = "left\nmiddle\nright\n- item";
  let p = |align, indent, marker: Option<&str>| ParagraphStyle {
    align,
    indent,
    space_before: 0.0,
    space_after: 2.0,
    marker: marker.map(Rc::from),
  };
  let rich = RichText {
    spans: Vec::new(),
    paragraphs: vec![
      p(TextAlign::Start, 0.0, None),
      p(TextAlign::Centre, 0.0, None),
      p(TextAlign::Right, 0.0, None),
      p(TextAlign::Start, 20.0, Some("•")),
    ],
  };
  let l = lay_out(text, style(), Some(&rich), Some(100.0), Some(100.0), &M);
  let xs: Vec<f32> = l.lines.iter().map(|x| x.x).collect();
  assert_eq!(xs, [0.0, 32.0, 70.0, 20.0]);
  let ys: Vec<f32> = l.lines.iter().map(|x| x.y).collect();
  assert_eq!(ys, [0.0, 14.5, 29.0, 43.5], "space after each paragraph");
  let mark = l.lines[3].marker.as_ref().expect("a bullet");
  assert_eq!(&*mark.text, "•");
  assert_eq!(mark.x, 9.0, "half a font size before the indent");
}

#[test]
fn right_to_left_text_lines_up_on_the_right_and_mixes_in_order() {
  // Hebrew, then a Latin word, in a right-to-left paragraph.
  let text = "שלום abc";
  let l = lay_out(text, style(), None, None, Some(100.0), &M);
  let line = &l.lines[0];
  assert!(line.rtl);
  assert_eq!(line.x + line.width, 100.0, "on the right");
  // The Latin word is on the left of the Hebrew one.
  let latin = line
    .pieces
    .iter()
    .find(|p| !p.rtl)
    .expect("ltr piece");
  let hebrew = line
    .pieces
    .iter()
    .find(|p| p.rtl && text[p.range.clone()].starts_with('ש'))
    .expect("rtl piece");
  assert!(latin.x < hebrew.x, "{:?}", line.pieces);
}

#[test]
fn the_caret_and_clicks_find_places_across_wrapped_lines() {
  let text = "the quick brown fox";
  let l = lay_out(text, style(), None, Some(60.0), None, &M);
  // Where the line wraps, the caret is at the start of the next line.
  assert_eq!(l.line_of(10), Some(1));
  assert_eq!(l.line_of(19), Some(1));
  assert_eq!(l.caret_x(1, 12, &M), Some(12.0));
  assert_eq!(l.caret_x(9, 0, &M), None, "no such line");
  assert_eq!(l.text(), text);
  // A click on the second line, between "b" and "r".
  assert_eq!(l.byte_at(7.0, 15.0, &M), 11);
  // A click past the end of the first line stops before its space.
  assert_eq!(l.byte_at(59.0, 2.0, &M), 9);
}

/// Shows the view it is given.
struct Show;

impl Component for Show {
  type Props = View;

  fn build(
    view: &View,
    _: &mut BuildContext<'_>,
  ) -> View {
    view.clone()
  }
}

#[test]
fn layout_wraps_text_in_an_element_that_asks_and_draws_its_selection() {
  let view: View = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(60.0),
      font_size: Some(10.0),
      wrap: Some(true),
      ..Style::default()
    })
    .text_cursor(TextCursor {
      caret: 4,
      anchor: 15,
      show_caret: true,
      composing: None,
    })
    .children([View::text("the quick brown fox")])
    .into();
  // The window's root is forced to the window's size: the box is inside.
  let view: View = Element::new(ElementKind::Column)
    .children([view])
    .into();
  let mut tree = Tree::new();
  tree.mount(View::component::<Show>(view));
  let mut layout = Layout::new();
  layout.update(&tree, 400.0, 300.0, &M);
  let text = layout
    .boxes()
    .iter()
    .find(|b| matches!(b.content, Content::Text { .. }))
    .expect("text");
  assert_eq!(text.rect.height, 25.0, "two lines");
  let cursor = TextCursor {
    caret: 4,
    anchor: 15,
    show_caret: true,
    composing: None,
  };
  let g = cursor_geometry(text, &cursor, &M);
  assert_eq!(g.selection.len(), 2, "one piece on each line");
  assert_eq!(g.selection[0].x, 24.0);
  assert_eq!(g.selection[1].width, 30.0);
  assert_eq!(g.caret.map(|c| (c.x, c.y)), Some((24.0, 0.0)));
}
