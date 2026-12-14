//! The rich text model (M26, D0031): paragraphs, each with a format and
//! runs of text that share a style.
//!
//! Places in a document are byte offsets into its text, the paragraphs
//! joined by `\n` (see [`RichDocument::text`]). Every change keeps at
//! least one paragraph, and at least one run in each, so typing into an
//! empty paragraph has a style to take.

use std::ops::Range;
use std::rc::Rc;

use dovetail::{CheckState, Color, FontFamily, TextAlign};

/// How a run of text looks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunStyle {
  /// Bold.
  pub bold: bool,
  /// Italic.
  pub italic: bool,
  /// Underlined.
  pub underline: bool,
  /// Struck through.
  pub strikethrough: bool,
  /// A size in logical pixels, or `None` for the paragraph's own.
  pub size: Option<f32>,
  /// A colour, or `None` for the text's own.
  pub color: Option<Color>,
  /// A colour behind it.
  pub background: Option<Color>,
  /// A family of fonts, or `None` for the text's own.
  pub family: Option<FontFamily>,
  /// Where it links to.
  pub link: Option<Rc<str>>,
}

/// What kind of block a paragraph is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Block {
  /// Ordinary text. The default.
  #[default]
  Body,
  /// A heading of level 1 (the largest) to 6.
  Heading(u8),
  /// An item of a list with bullets, nested this deep, from 0.
  Bullet(u8),
  /// An item of a numbered list, nested this deep, from 0.
  Numbered(u8),
}

impl Block {
  /// How deep a list item is nested, or `None` for other blocks.
  pub fn depth(self) -> Option<u8> {
    match self {
      Block::Bullet(d) | Block::Numbered(d) => Some(d),
      Block::Body | Block::Heading(_) => None,
    }
  }
}

/// How a paragraph is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ParagraphFormat {
  /// What kind of block it is.
  pub block: Block,
  /// Where its lines go across.
  pub align: TextAlign,
}

/// Text that shares one style.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
  /// The text, with no line breaks.
  pub text: String,
  /// How it looks.
  pub style: RunStyle,
}

/// A paragraph: a format and runs of text.
#[derive(Clone, Debug, PartialEq)]
pub struct Paragraph {
  /// How it is laid out.
  pub format: ParagraphFormat,
  /// Its text, in runs. Never empty: an empty paragraph has one empty run.
  pub runs: Vec<Run>,
}

impl Default for Paragraph {
  fn default() -> Self {
    Paragraph {
      format: ParagraphFormat::default(),
      runs: vec![Run::default()],
    }
  }
}

impl Paragraph {
  /// A paragraph of plain text in one style.
  pub fn plain(
    text: &str,
    style: RunStyle,
  ) -> Paragraph {
    Paragraph {
      format: ParagraphFormat::default(),
      runs: vec![Run { text: text.to_owned(), style }],
    }
  }

  /// Its text.
  pub fn text(&self) -> String {
    self
      .runs
      .iter()
      .map(|r| r.text.as_str())
      .collect()
  }

  /// Its length in bytes.
  pub fn len(&self) -> usize {
    self.runs.iter().map(|r| r.text.len()).sum()
  }

  /// True when it holds no text.
  pub fn is_empty(&self) -> bool {
    self.len() == 0
  }

  /// The style of the text just before byte `at`, or just after it at the
  /// start: what typing there takes.
  pub fn style_at(
    &self,
    at: usize,
  ) -> RunStyle {
    let mut start = 0;
    for run in &self.runs {
      let end = start + run.text.len();
      if at > start && at <= end || at == 0 {
        return run.style.clone();
      }
      start = end;
    }
    self
      .runs
      .last()
      .map(|r| r.style.clone())
      .unwrap_or_default()
  }

  /// Joins runs of the same style and drops empty ones, keeping one.
  fn tidy(&mut self) {
    let mut out: Vec<Run> = Vec::with_capacity(self.runs.len());
    for run in self.runs.drain(..) {
      match out.last_mut() {
        Some(last) if last.style == run.style => last.text.push_str(&run.text),
        _ if run.text.is_empty() => {},
        _ => out.push(run),
      }
    }
    if out.is_empty() {
      out.push(Run::default());
    }
    self.runs = out;
  }

  /// Splits the run that holds byte `at` there, and returns the index of
  /// the first run at or after it.
  fn split_at(
    &mut self,
    at: usize,
  ) -> usize {
    let mut start = 0;
    for i in 0..self.runs.len() {
      let len = self.runs[i].text.len();
      if at == start {
        return i;
      }
      if at < start + len {
        let rest = self.runs[i].text.split_off(at - start);
        let style = self.runs[i].style.clone();
        self.runs.insert(i + 1, Run { text: rest, style });
        return i + 1;
      }
      start += len;
    }
    self.runs.len()
  }

  /// The runs of bytes `range`, with their styles.
  fn slice(
    &self,
    range: Range<usize>,
  ) -> Vec<Run> {
    let mut out = Vec::new();
    let mut start = 0;
    for run in &self.runs {
      let end = start + run.text.len();
      let a = range.start.max(start);
      let b = range.end.min(end);
      if a < b {
        out.push(Run {
          text: run.text[a - start..b - start].to_owned(),
          style: run.style.clone(),
        });
      }
      start = end;
    }
    out
  }
}

/// The styles of a selection, as a formatting toolbar shows them.
#[derive(Clone, Debug, PartialEq)]
pub struct Styles {
  /// Bold.
  pub bold: CheckState,
  /// Italic.
  pub italic: CheckState,
  /// Underlined.
  pub underline: CheckState,
  /// Struck through.
  pub strikethrough: CheckState,
  /// The paragraphs' block, if every paragraph has the same one.
  pub block: Option<Block>,
  /// The paragraphs' alignment, if every paragraph has the same one.
  pub align: Option<TextAlign>,
  /// The link of the first run, if every run has the same one.
  pub link: Option<Rc<str>>,
  /// The colour of the first run, if every run has the same one.
  pub color: Option<Color>,
}

/// A rich text document: paragraphs of runs. There is always at least
/// one paragraph.
///
/// This types a second paragraph, makes the first a heading, and writes
/// the document as HTML:
///
/// ```
/// use dovetail_richtext::{Block, RichDocument, RunStyle};
///
/// let mut doc = RichDocument::plain("Notes");
/// let end = doc.len();
/// doc.insert(end, "\nBuy milk", &RunStyle::default());
/// assert_eq!(doc.paragraphs().len(), 2);
///
/// doc.reformat(0..0, |f| f.block = Block::Heading(1));
/// assert_eq!(doc.to_html(), "<h1>Notes</h1><p>Buy milk</p>");
///
/// doc.delete(0..6);
/// assert_eq!(doc.text(), "Buy milk");
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct RichDocument {
  /// The paragraphs, in order. Never empty.
  pub(crate) paragraphs: Vec<Paragraph>,
}

impl Default for RichDocument {
  fn default() -> Self {
    RichDocument { paragraphs: vec![Paragraph::default()] }
  }
}

impl RichDocument {
  /// An empty document.
  pub fn new() -> RichDocument {
    RichDocument::default()
  }

  /// A document of these paragraphs, or `None` when there are none.
  pub fn from_paragraphs(paragraphs: Vec<Paragraph>) -> Option<RichDocument> {
    (!paragraphs.is_empty()).then_some(RichDocument { paragraphs })
  }

  /// The paragraphs, in order.
  pub fn paragraphs(&self) -> &[Paragraph] {
    &self.paragraphs
  }

  /// The paragraphs, to change. Their number cannot change here.
  pub fn paragraphs_mut(&mut self) -> &mut [Paragraph] {
    &mut self.paragraphs
  }

  /// A document of plain text: a paragraph for each line.
  pub fn plain(text: &str) -> RichDocument {
    let mut doc = RichDocument::new();
    doc.insert(0, text, &RunStyle::default());
    doc
  }

  /// The text, with paragraphs joined by `\n`.
  pub fn text(&self) -> String {
    self
      .paragraphs
      .iter()
      .map(Paragraph::text)
      .collect::<Vec<_>>()
      .join("\n")
  }

  /// The length of the text in bytes.
  pub fn len(&self) -> usize {
    self
      .paragraphs
      .iter()
      .map(Paragraph::len)
      .sum::<usize>()
      + self.paragraphs.len()
      - 1
  }

  /// True when the document holds no text.
  pub fn is_empty(&self) -> bool {
    self.len() == 0
  }

  /// The paragraph that holds byte `at`, and the byte in it.
  pub fn locate(
    &self,
    at: usize,
  ) -> (usize, usize) {
    let mut start = 0;
    for (i, p) in self.paragraphs.iter().enumerate() {
      let end = start + p.len();
      if at <= end {
        return (i, at - start);
      }
      start = end + 1;
    }
    let last = self.paragraphs.len() - 1;
    (last, self.paragraphs[last].len())
  }

  /// The byte where paragraph `i` starts.
  pub fn paragraph_start(
    &self,
    i: usize,
  ) -> usize {
    self.paragraphs[..i]
      .iter()
      .map(|p| p.len() + 1)
      .sum()
  }

  /// The paragraphs that `range` touches.
  pub fn paragraphs_in(
    &self,
    range: Range<usize>,
  ) -> Range<usize> {
    let (a, _) = self.locate(range.start);
    let (b, _) = self.locate(range.end);
    a..b + 1
  }

  /// The style typing at byte `at` takes.
  pub fn style_at(
    &self,
    at: usize,
  ) -> RunStyle {
    let (p, o) = self.locate(at);
    self.paragraphs[p].style_at(o)
  }

  /// Puts `text` at byte `at` in `style`. Each `\n` in it starts a new
  /// paragraph, with the format of the one it was typed in. Returns the
  /// byte after it.
  pub fn insert(
    &mut self,
    at: usize,
    text: &str,
    style: &RunStyle,
  ) -> usize {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut piece = RichDocument {
      paragraphs: text
        .split('\n')
        .map(|line| Paragraph::plain(line, style.clone()))
        .collect(),
    };
    for p in &mut piece.paragraphs {
      p.tidy();
    }
    self.insert_document(at, &piece, true)
  }

  /// Puts another document's paragraphs at byte `at`, as pasting does.
  /// With `keep_format`, new paragraphs take the format of the one they
  /// are put into; otherwise they keep their own. Returns the byte after
  /// them.
  pub fn insert_document(
    &mut self,
    at: usize,
    other: &RichDocument,
    keep_format: bool,
  ) -> usize {
    let (p, o) = self.locate(at);
    let format = self.paragraphs[p].format;
    // The part after `at` goes to the end of the last new paragraph.
    let cut = self.paragraphs[p].split_at(o);
    let tail: Vec<Run> = self.paragraphs[p].runs.split_off(cut);
    let mut added = other.paragraphs.clone();
    let count = added.len();
    let last_len = added[count - 1].len();
    // The first new paragraph joins the one at `at`. Into an empty
    // paragraph, it brings its own format, as a pasted heading does.
    let first = added.remove(0);
    let was_empty = self.paragraphs[p]
      .runs
      .iter()
      .all(|r| r.text.is_empty())
      && tail.iter().all(|r| r.text.is_empty());
    if was_empty && !keep_format {
      self.paragraphs[p].format = first.format;
    }
    self.paragraphs[p].runs.extend(first.runs);
    let mut i = p;
    for mut para in added {
      if keep_format {
        para.format = format;
      }
      i += 1;
      self.paragraphs.insert(i, para);
    }
    let end_offset = if count == 1 {
      o + last_len
    } else {
      self.paragraphs[i].len()
    };
    self.paragraphs[i].runs.extend(tail);
    for para in &mut self.paragraphs[p..=i] {
      para.tidy();
    }
    self.paragraph_start(i) + end_offset
  }

  /// Takes bytes `range` out, joining the paragraphs at its ends.
  pub fn delete(
    &mut self,
    range: Range<usize>,
  ) {
    if range.start >= range.end {
      return;
    }
    let (pa, oa) = self.locate(range.start);
    let (pb, ob) = self.locate(range.end);
    let cut_b = self.paragraphs[pb].split_at(ob);
    let tail: Vec<Run> = self.paragraphs[pb].runs.split_off(cut_b);
    let cut_a = self.paragraphs[pa].split_at(oa);
    self.paragraphs[pa].runs.truncate(cut_a);
    if self.paragraphs[pa].runs.is_empty() {
      // Typing here takes the style of what was deleted.
      let style = tail
        .first()
        .map(|r| r.style.clone())
        .unwrap_or_default();
      self.paragraphs[pa]
        .runs
        .push(Run { text: String::new(), style });
    }
    self.paragraphs[pa].runs.extend(tail);
    self.paragraphs.drain(pa + 1..=pb);
    self.paragraphs[pa].tidy();
  }

  /// The part of the document in `range`, as a document of its own, as
  /// copying takes it.
  pub fn slice(
    &self,
    range: Range<usize>,
  ) -> RichDocument {
    let span = self.paragraphs_in(range.clone());
    let mut out = Vec::new();
    for i in span {
      let start = self.paragraph_start(i);
      let p = &self.paragraphs[i];
      let a = range.start.saturating_sub(start).min(p.len());
      let b = range.end.saturating_sub(start).min(p.len());
      let mut runs = p.slice(a..b);
      if runs.is_empty() {
        runs.push(Run {
          text: String::new(),
          style: p.style_at(a),
        });
      }
      out.push(Paragraph { format: p.format, runs });
    }
    if out.is_empty() {
      out.push(Paragraph::default());
    }
    RichDocument { paragraphs: out }
  }

  /// Changes the style of the text in `range` with `change`.
  pub fn restyle(
    &mut self,
    range: Range<usize>,
    change: impl Fn(&mut RunStyle),
  ) {
    if range.start >= range.end {
      return;
    }
    let span = self.paragraphs_in(range.clone());
    for i in span {
      let start = self.paragraph_start(i);
      let p = &mut self.paragraphs[i];
      let a = range.start.saturating_sub(start).min(p.len());
      let b = range.end.saturating_sub(start).min(p.len());
      if a >= b {
        continue;
      }
      // Runs end at both edges, so each is wholly in or out.
      p.split_at(b);
      p.split_at(a);
      let mut at = 0;
      for run in &mut p.runs {
        let end = at + run.text.len();
        if at >= a && end <= b && !run.text.is_empty() {
          change(&mut run.style);
        }
        at = end;
      }
      p.tidy();
    }
  }

  /// Changes the format of every paragraph `range` touches.
  pub fn reformat(
    &mut self,
    range: Range<usize>,
    change: impl Fn(&mut ParagraphFormat),
  ) {
    for i in self.paragraphs_in(range) {
      change(&mut self.paragraphs[i].format);
    }
  }

  /// Whether `on` holds for every run with text in `range`; at a caret
  /// with nothing selected, for the style typing there takes.
  pub fn state(
    &self,
    range: Range<usize>,
    on: impl Fn(&RunStyle) -> bool,
  ) -> CheckState {
    if range.start >= range.end {
      return if on(&self.style_at(range.start)) {
        CheckState::On
      } else {
        CheckState::Off
      };
    }
    let mut state: Option<CheckState> = None;
    for p in self.slice(range).paragraphs {
      for run in p.runs.iter().filter(|r| !r.text.is_empty()) {
        let v = on(&run.style);
        state = Some(match state {
          None if v => CheckState::On,
          None => CheckState::Off,
          Some(s) => s.with(v),
        });
      }
    }
    state.unwrap_or(CheckState::Off)
  }

  /// The styles of `range`, for a formatting toolbar.
  pub fn styles(
    &self,
    range: Range<usize>,
  ) -> Styles {
    let paragraphs = self.paragraphs_in(range.clone());
    let first = self.paragraphs[paragraphs.start].format;
    let same_block = self.paragraphs[paragraphs.clone()]
      .iter()
      .all(|p| p.format.block == first.block);
    let same_align = self.paragraphs[paragraphs]
      .iter()
      .all(|p| p.format.align == first.align);
    let runs: Vec<RunStyle> = if range.start >= range.end {
      vec![self.style_at(range.start)]
    } else {
      self
        .slice(range.clone())
        .paragraphs
        .into_iter()
        .flat_map(|p| p.runs)
        .filter(|r| !r.text.is_empty())
        .map(|r| r.style)
        .collect()
    };
    let same = |f: &dyn Fn(&RunStyle) -> Option<Color>| {
      let v = runs.first().and_then(f);
      runs
        .iter()
        .all(|r| f(r) == v)
        .then_some(v)
        .flatten()
    };
    Styles {
      bold: self.state(range.clone(), |s| s.bold),
      italic: self.state(range.clone(), |s| s.italic),
      underline: self.state(range.clone(), |s| s.underline),
      strikethrough: self.state(range, |s| s.strikethrough),
      block: same_block.then_some(first.block),
      align: same_align.then_some(first.align),
      link: {
        let v = runs.first().and_then(|r| r.link.clone());
        runs
          .iter()
          .all(|r| r.link == v)
          .then_some(v)
          .flatten()
      },
      color: same(&|r| r.color),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn bold() -> RunStyle {
    RunStyle { bold: true, ..RunStyle::default() }
  }

  #[test]
  fn text_goes_in_and_out_across_paragraphs() {
    let mut d = RichDocument::plain("hello world");
    assert_eq!(d.len(), 11);
    let end = d.insert(5, ",\nbig", &RunStyle::default());
    assert_eq!(d.text(), "hello,\nbig world");
    assert_eq!(end, 10);
    assert_eq!(d.paragraphs.len(), 2);
    assert_eq!(d.locate(7), (1, 0));
    assert_eq!(d.locate(6), (0, 6));
    d.delete(5..7);
    assert_eq!(d.text(), "hellobig world");
    assert_eq!(d.paragraphs.len(), 1);
    d.delete(0..d.len());
    assert!(d.is_empty());
    assert_eq!(d.paragraphs[0].runs.len(), 1, "one empty run stays");
  }

  #[test]
  fn styles_split_runs_and_join_them_again() {
    let mut d = RichDocument::plain("one two three");
    d.restyle(4..7, |s| s.bold = true);
    let runs: Vec<(&str, bool)> = d.paragraphs[0]
      .runs
      .iter()
      .map(|r| (r.text.as_str(), r.style.bold))
      .collect();
    assert_eq!(
      runs,
      [
        ("one ", false),
        ("two", true),
        (" three", false)
      ]
    );
    assert_eq!(d.state(4..7, |s| s.bold), CheckState::On);
    assert_eq!(d.state(0..7, |s| s.bold), CheckState::Mixed);
    assert_eq!(d.state(0..3, |s| s.bold), CheckState::Off);
    // Typing after "two" takes its style; at the start of "three", the
    // style before it.
    assert!(d.style_at(7).bold);
    assert!(!d.style_at(3).bold);
    d.restyle(0..d.len(), |s| s.bold = false);
    assert_eq!(d.paragraphs[0].runs.len(), 1, "joined again");
  }

  #[test]
  fn restyling_across_paragraphs_and_a_middle_run() {
    let mut d = RichDocument::plain("abcdef\nghijkl");
    d.restyle(2..4, |s| s.italic = true);
    d.restyle(3..10, |s| s.bold = true);
    let p0: Vec<(&str, bool, bool)> = d.paragraphs[0]
      .runs
      .iter()
      .map(|r| (r.text.as_str(), r.style.italic, r.style.bold))
      .collect();
    assert_eq!(
      p0,
      [
        ("ab", false, false),
        ("c", true, false),
        ("d", true, true),
        ("ef", false, true)
      ]
    );
    let p1: Vec<(&str, bool)> = d.paragraphs[1]
      .runs
      .iter()
      .map(|r| (r.text.as_str(), r.style.bold))
      .collect();
    assert_eq!(p1, [("ghi", true), ("jkl", false)]);
  }

  #[test]
  fn slices_and_pastes_keep_styles_and_formats() {
    let mut d = RichDocument::plain("title\nbody text");
    d.reformat(0..1, |f| f.block = Block::Heading(1));
    d.restyle(6..10, |s| *s = bold());
    let piece = d.slice(3..10);
    assert_eq!(piece.text(), "le\nbody");
    assert_eq!(piece.paragraphs[0].format.block, Block::Heading(1));
    assert!(piece.paragraphs[1].runs[0].style.bold);

    let mut e = RichDocument::plain("[]");
    let end = e.insert_document(1, &piece, false);
    assert_eq!(e.text(), "[le\nbody]");
    assert_eq!(end, 8);
    assert_eq!(e.paragraphs[1].format.block, Block::Body);
    assert!(e.paragraphs[1].runs[0].style.bold);
  }

  #[test]
  fn formats_apply_to_every_paragraph_touched() {
    let mut d = RichDocument::plain("a\nb\nc");
    d.reformat(2..4, |f| f.block = Block::Bullet(0));
    let blocks: Vec<Block> = d
      .paragraphs
      .iter()
      .map(|p| p.format.block)
      .collect();
    assert_eq!(
      blocks,
      [
        Block::Body,
        Block::Bullet(0),
        Block::Bullet(0)
      ]
    );
    let s = d.styles(0..5);
    assert_eq!(s.block, None, "the paragraphs differ");
    // A new paragraph typed in a list item is an item too.
    let at = d.insert(3, "\n", &RunStyle::default());
    assert_eq!(at, 4);
    assert_eq!(d.paragraphs[2].format.block, Block::Bullet(0));
  }
}
