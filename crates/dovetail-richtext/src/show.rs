//! A document as the text and spans an element shows (M26).

use std::rc::Rc;

use dovetail::{
  Color, FontWeight, ParagraphStyle, RichText, SpanStyle, TextSpan,
};
use dovetail_theme::ThemeData;

use crate::model::{Block, RichDocument, RunStyle};

/// How a document looks: sizes, colours and spacing, from the theme.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
  /// Body text's size.
  pub size: f32,
  /// The size of each heading level, from 1.
  pub headings: [f32; 6],
  /// Links' colour.
  pub link: Color,
  /// How far each level of a list is indented.
  pub indent: f32,
  /// Space after each paragraph.
  pub paragraph_space: f32,
}

impl Look {
  /// The look from a theme's `rich_text_look`.
  pub fn from_theme(t: &ThemeData) -> Look {
    let r = t.rich_text_look();
    Look {
      size: r.size,
      headings: r.headings,
      link: r.link,
      indent: r.indent,
      paragraph_space: r.paragraph_space,
    }
  }
}

/// The bullet for a list nested `depth` deep.
pub fn bullet(depth: u8) -> &'static str {
  ["•", "◦", "▪"][usize::from(depth) % 3]
}

/// The span of style a run's style needs, or `None` for plain text.
fn span_style(
  style: &RunStyle,
  block: Block,
  look: &Look,
) -> Option<SpanStyle> {
  let heading = match block {
    Block::Heading(level) => {
      Some(look.headings[usize::from(level.clamp(1, 6)) - 1])
    },
    _ => None,
  };
  let plain = *style == RunStyle::default() && heading.is_none();
  if plain {
    return None;
  }
  Some(SpanStyle {
    size: style.size.or(heading),
    weight: (style.bold || heading.is_some()).then_some(FontWeight::BOLD),
    italic: style.italic,
    underline: style.underline || style.link.is_some(),
    strikethrough: style.strikethrough,
    color: style
      .color
      .or_else(|| style.link.as_ref().map(|_| look.link)),
    background: style.background,
    family: style.family,
    link: style.link.clone(),
  })
}

/// The text of `doc` with paragraphs joined by `\n`, and the spans and
/// paragraph styles that show its styles, headings and lists.
///
/// This shows a bold word as one span, and gives each paragraph a style:
///
/// ```
/// use dovetail_core::{Color, FontWeight};
/// use dovetail_richtext::{Look, RichDocument, show};
///
/// let look = Look {
///   size: 14.0,
///   headings: [28.0, 24.0, 20.0, 18.0, 16.0, 14.0],
///   link: Color::rgb(0.0, 0.3, 0.8),
///   indent: 24.0,
///   paragraph_space: 8.0,
/// };
/// let mut doc = RichDocument::plain("Hello world\nBye");
/// doc.restyle(6..11, |s| s.bold = true);
///
/// let (text, rich) = show(&doc, &look);
/// assert_eq!(text, "Hello world\nBye");
/// assert_eq!(rich.paragraphs.len(), 2);
/// assert_eq!(rich.spans.len(), 1);
/// assert_eq!((rich.spans[0].start, rich.spans[0].end), (6, 11));
/// assert_eq!(rich.spans[0].style.weight, Some(FontWeight::BOLD));
/// ```
pub fn show(
  doc: &RichDocument,
  look: &Look,
) -> (String, RichText) {
  let mut spans = Vec::new();
  let mut paragraphs = Vec::with_capacity(doc.paragraphs().len());
  let mut at = 0;
  // The number of the item at each depth of the numbered list going on.
  let mut numbers: Vec<u32> = Vec::new();
  for (i, p) in doc.paragraphs().iter().enumerate() {
    let block = p.format.block;
    let marker: Option<Rc<str>> = match block {
      Block::Bullet(d) => {
        numbers.truncate(usize::from(d));
        Some(Rc::from(bullet(d)))
      },
      Block::Numbered(d) => {
        let d = usize::from(d);
        numbers.resize(d + 1, 0);
        numbers.truncate(d + 1);
        numbers[d] += 1;
        Some(Rc::from(format!("{}.", numbers[d])))
      },
      _ => {
        numbers.clear();
        None
      },
    };
    let next_is_list = doc
      .paragraphs()
      .get(i + 1)
      .is_some_and(|n| n.format.block.depth().is_some());
    let in_list = block.depth().is_some();
    paragraphs.push(ParagraphStyle {
      align: p.format.align,
      indent: block
        .depth()
        .map_or(0.0, |d| look.indent * f32::from(d + 1)),
      space_before: match block {
        Block::Heading(_) if i > 0 => look.size * 0.6,
        _ => 0.0,
      },
      space_after: if in_list && next_is_list {
        look.paragraph_space * 0.3
      } else {
        look.paragraph_space
      },
      marker,
    });
    for run in &p.runs {
      let end = at + run.text.len();
      if let Some(style) = span_style(&run.style, block, look) {
        spans.push(TextSpan { start: at, end, style });
      }
      at = end;
    }
    // Headings' empty paragraphs still show their size, for the caret.
    if p.is_empty()
      && let Some(style) = span_style(&p.runs[0].style, block, look)
    {
      spans.push(TextSpan { start: at, end: at, style });
    }
    at += 1;
  }
  (doc.text(), RichText { spans, paragraphs })
}

impl From<&ThemeData> for Look {
  /// As [`Look::from_theme`].
  fn from(t: &ThemeData) -> Look {
    Look::from_theme(t)
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::model::RunStyle;

  fn look() -> Look {
    Look::from_theme(&ThemeData::light())
  }

  #[test]
  fn headings_lists_and_styles_become_spans_and_paragraph_styles() {
    let mut d = RichDocument::plain("Title\none\ntwo\nthree\nafter");
    d.reformat(0..1, |f| f.block = Block::Heading(1));
    d.reformat(6..13, |f| f.block = Block::Numbered(0));
    d.reformat(14..19, |f| f.block = Block::Bullet(1));
    d.restyle(6..9, |s| s.bold = true);
    d.restyle(10..13, |s| {
      s.link = Some(Rc::from("https://example.com"));
    });
    let (text, rich) = show(&d, &look());
    assert_eq!(text, "Title\none\ntwo\nthree\nafter");
    let marks: Vec<Option<&str>> = rich
      .paragraphs
      .iter()
      .map(|p| p.marker.as_deref())
      .collect();
    assert_eq!(
      marks,
      [
        None,
        Some("1."),
        Some("2."),
        Some("◦"),
        None
      ]
    );
    assert!(rich.paragraphs[3].indent > rich.paragraphs[1].indent);
    let title = rich.style_at(0).expect("the heading's span");
    assert_eq!(title.weight, Some(FontWeight::BOLD));
    assert!(title.size.unwrap() > look().size);
    assert_eq!(rich.style_at(6).unwrap().weight, Some(FontWeight::BOLD));
    let link = rich.style_at(10).expect("the link's span");
    assert!(link.underline);
    assert_eq!(link.color, Some(look().link));
    assert!(rich.style_at(20).is_none(), "plain text has no span");
  }

  #[test]
  fn a_numbered_list_starts_again_after_other_text() {
    let mut d = RichDocument::plain("a\nb\nx\nc");
    d.reformat(0..3, |f| f.block = Block::Numbered(0));
    d.reformat(6..7, |f| f.block = Block::Numbered(0));
    let (_, rich) = show(&d, &look());
    let marks: Vec<Option<&str>> = rich
      .paragraphs
      .iter()
      .map(|p| p.marker.as_deref())
      .collect();
    assert_eq!(marks, [Some("1."), Some("2."), None, Some("1.")]);
    let _ = RunStyle::default();
  }
}
