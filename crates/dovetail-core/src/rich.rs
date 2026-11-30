//! Text with styles (M26, D0031): spans of style over an element's text,
//! and a style for each of its paragraphs.
//!
//! An element's `rich_text` applies to the text inside it. Paragraphs are
//! the parts of the text between `\n`s. Offsets are bytes into the text.

use std::rc::Rc;

use crate::element::{Color, FontWeight};

/// A family of fonts (M26). Dovetail chooses the system's fonts for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontFamily {
  /// The system's user-interface font. The default.
  #[default]
  SansSerif,
  /// Letters with serifs, as for long reading.
  Serif,
  /// Every letter the same width, as for code.
  Monospace,
}

/// How one span of text differs from the text around it. `None` and
/// `false` leave it as it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpanStyle {
  /// Font size in logical pixels.
  pub size: Option<f32>,
  /// How heavy it is.
  pub weight: Option<FontWeight>,
  /// Slanted.
  pub italic: bool,
  /// A line under it.
  pub underline: bool,
  /// A line through it.
  pub strikethrough: bool,
  /// Its colour.
  pub color: Option<Color>,
  /// A colour behind it.
  pub background: Option<Color>,
  /// Its family of fonts.
  pub family: Option<FontFamily>,
  /// Where it links to, which assistive tools are told.
  pub link: Option<Rc<str>>,
}

/// A span of style over bytes `start..end` of the text.
#[derive(Clone, Debug, PartialEq)]
pub struct TextSpan {
  /// The first byte.
  pub start: usize,
  /// The byte after the last.
  pub end: usize,
  /// How it looks.
  pub style: SpanStyle,
}

/// Where a paragraph's lines go across the box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlign {
  /// The side the paragraph starts on: the left for text that runs left
  /// to right, and the right for text that runs right to left. The
  /// default.
  #[default]
  Start,
  /// The other side.
  End,
  /// The left.
  Left,
  /// The middle.
  Centre,
  /// The right.
  Right,
}

/// How one paragraph is laid out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParagraphStyle {
  /// Where its lines go across.
  pub align: TextAlign,
  /// Space before its lines on the side it starts, in logical pixels.
  pub indent: f32,
  /// Space above it.
  pub space_before: f32,
  /// Space below it.
  pub space_after: f32,
  /// A mark shown in the indent before its first line, such as a bullet
  /// or a number.
  pub marker: Option<Rc<str>>,
}

/// Spans of style and paragraph styles for an element's text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RichText {
  /// Spans of style, which should not overlap. Where they do, the later
  /// one wins.
  pub spans: Vec<TextSpan>,
  /// A style for each paragraph, in order. Paragraphs past the end have
  /// the default style.
  pub paragraphs: Vec<ParagraphStyle>,
}

impl RichText {
  /// The style at byte `at`: the last span that holds it, or an empty
  /// span there, as an empty heading has.
  pub fn style_at(
    &self,
    at: usize,
  ) -> Option<&SpanStyle> {
    self
      .spans
      .iter()
      .rev()
      .find(|s| s.start <= at && at < s.end || s.start == at && s.end == at)
      .map(|s| &s.style)
  }
}

impl crate::element::Element {
  /// Gives the text inside the element spans of style and paragraph
  /// styles (M26).
  pub fn rich_text(
    mut self,
    rich: RichText,
  ) -> Self {
    self.rich_text = Some(Rc::new(rich));
    self
  }
}
