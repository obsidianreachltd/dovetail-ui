//! A text box's lines (M26, D0031): where they break, where each piece of
//! each line goes, and in what style.
//!
//! Paragraphs are the parts of the text between `\n`s. A paragraph that
//! wraps breaks where Unicode allows (UAX #14), and inside a word only when
//! the word is wider than the line. Each line is split into pieces of one
//! style and one direction, put in visual order with the bidirectional
//! algorithm's levels, and lined up as its paragraph asks.
//!
//! Every reader of a text box (painting, the caret and selection, the
//! place under the pointer, and assistive tools) uses these lines.

use std::ops::Range;
use std::rc::Rc;

use dovetail_core::{
  Color, ParagraphStyle, RichText, SpanStyle, TextAlign, TextSpan,
};
use dovetail_text::{BidiLevels, grapheme_boundaries, line_breaks};

use crate::{LineMetrics, Measure, TextStyle};

/// How a piece of text looks, beyond its font.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PieceLook {
  /// Its colour, or `None` for the text box's own.
  pub color: Option<Color>,
  /// A colour behind it.
  pub background: Option<Color>,
  /// A line under it.
  pub underline: bool,
  /// A line through it.
  pub strikethrough: bool,
  /// Where it links to.
  pub link: Option<Rc<str>>,
}

/// A piece of one line: text of one style that runs one way.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
  /// Its bytes in the box's text.
  pub range: Range<usize>,
  /// Its left edge, from the box's left edge.
  pub x: f32,
  /// Its width.
  pub width: f32,
  /// Its font.
  pub style: TextStyle,
  /// The rest of its style.
  pub look: PieceLook,
  /// It runs right to left.
  pub rtl: bool,
}

/// A mark before a paragraph's first line, such as a bullet.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
  /// What it shows.
  pub text: Rc<str>,
  /// Its left edge, from the box's left edge.
  pub x: f32,
  /// Its font.
  pub style: TextStyle,
  /// Its colour, or `None` for the box's own.
  pub color: Option<Color>,
}

/// One line of a text box.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
  /// Its bytes in the box's text, without the `\n` after it.
  pub range: Range<usize>,
  /// Which paragraph it is in, from 0.
  pub paragraph: usize,
  /// The last line of its paragraph.
  pub ends_paragraph: bool,
  /// Its top, from the box's top.
  pub y: f32,
  /// Its height.
  pub height: f32,
  /// From its top to its baseline.
  pub ascent: f32,
  /// Its left edge, from the box's left edge.
  pub x: f32,
  /// Its width, without spaces at its end.
  pub width: f32,
  /// Its paragraph runs right to left.
  pub rtl: bool,
  /// Its pieces, left to right.
  pub pieces: Vec<Piece>,
  /// The paragraph's mark, on its first line.
  pub marker: Option<Marker>,
}

/// All the lines of a text box, and the text they were laid out from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLines {
  /// The text the lines show.
  text: std::rc::Rc<str>,
  /// The lines, top to bottom.
  pub lines: Vec<TextLine>,
  /// The width of the widest line, with its indent.
  pub width: f32,
  /// The height of them all.
  pub height: f32,
}

/// Each paragraph of `text` with the byte it starts at.
///
/// ```
/// use dovetail_layout::paragraphs;
///
/// let found: Vec<_> = paragraphs("ab\n\ncd").collect();
/// assert_eq!(found, [(0, "ab"), (3, ""), (4, "cd")]);
/// ```
pub fn paragraphs(text: &str) -> impl Iterator<Item = (usize, &str)> {
  let mut start = 0;
  text.split('\n').map(move |p| {
    let at = start;
    start += p.len() + 1;
    (at, p)
  })
}

/// The font and look of a span over the box's own style.
fn styled(
  base: TextStyle,
  span: Option<&SpanStyle>,
) -> (TextStyle, PieceLook) {
  let Some(s) = span else {
    return (base, PieceLook::default());
  };
  (
    TextStyle {
      size: s.size.unwrap_or(base.size),
      weight: s.weight.unwrap_or(base.weight),
      italic: base.italic || s.italic,
      family: s.family.unwrap_or(base.family),
    },
    PieceLook {
      color: s.color,
      background: s.background,
      underline: s.underline,
      strikethrough: s.strikethrough,
      link: s.link.clone(),
    },
  )
}

/// The style at byte `at` among `spans`: the last that holds it, or an
/// empty span there.
fn style_at(
  spans: &[TextSpan],
  at: usize,
) -> Option<&SpanStyle> {
  spans
    .iter()
    .rev()
    .find(|s| s.start <= at && at < s.end || s.start == at && s.end == at)
    .map(|s| &s.style)
}

/// The places in `range` where the style changes, with each part's style.
fn style_runs(
  range: Range<usize>,
  base: TextStyle,
  spans: &[TextSpan],
) -> Vec<(Range<usize>, TextStyle, PieceLook)> {
  if spans.is_empty() {
    return vec![(range, base, PieceLook::default())];
  }
  let mut cuts: Vec<usize> = vec![range.start, range.end];
  for s in spans {
    for at in [s.start, s.end] {
      if range.start < at && at < range.end {
        cuts.push(at);
      }
    }
  }
  cuts.sort_unstable();
  cuts.dedup();
  if cuts.len() == 1 {
    // An empty range: the style there.
    let (style, look) = styled(base, style_at(spans, range.start));
    return vec![(range, style, look)];
  }
  cuts
    .windows(2)
    .map(|w| {
      let (style, look) = styled(base, style_at(spans, w[0]));
      (w[0]..w[1], style, look)
    })
    .collect()
}

/// The width of `range` of `text`, measured in its styles.
fn width_of(
  text: &str,
  range: Range<usize>,
  runs: &[(Range<usize>, TextStyle, PieceLook)],
  measure: &dyn Measure,
) -> f32 {
  runs
    .iter()
    .filter_map(|(r, style, _)| {
      let a = r.start.max(range.start);
      let b = r.end.min(range.end);
      (a < b).then(|| measure.text(&text[a..b], *style).width)
    })
    .sum()
}

/// Where the lines of one paragraph end, as byte offsets into the whole
/// text, when it wraps to `room`.
fn wrap_paragraph(
  text: &str,
  start: usize,
  para: &str,
  room: f32,
  runs: &[(Range<usize>, TextStyle, PieceLook)],
  measure: &dyn Measure,
) -> Vec<usize> {
  let width = |a: usize, b: usize| width_of(text, a..b, runs, measure);
  // Spaces at a line's end hang past it.
  let trimmed = |a: usize, b: usize| {
    let t = text[a..b].trim_end_matches([' ', '\u{3000}', '\t']);
    a + t.len()
  };
  let mut ends = Vec::new();
  let mut line = start;
  let mut fits: Option<usize> = None;
  // Width so far, to the last place that fits.
  let opportunities: Vec<usize> = line_breaks(para)
    .into_iter()
    .map(|(at, _)| start + at)
    .collect();
  let mut i = 0;
  while i < opportunities.len() {
    let o = opportunities[i];
    let w = width(line, trimmed(line, o));
    if w <= room {
      fits = Some(o);
      i += 1;
      continue;
    }
    match fits.take() {
      Some(f) => {
        ends.push(f);
        line = f;
      },
      None => {
        // One word wider than the line: break it between graphemes.
        let word = &text[line..o];
        let bounds = grapheme_boundaries(word);
        let mut cut = None;
        for &g in bounds
          .iter()
          .filter(|&&g| g > 0 && g < word.len())
        {
          if width(line, line + g) <= room {
            cut = Some(line + g);
          } else {
            break;
          }
        }
        let cut = cut.unwrap_or_else(|| {
          line
            + bounds
              .iter()
              .copied()
              .find(|&g| g > 0)
              .unwrap_or(word.len())
        });
        if cut >= o {
          ends.push(o);
          line = o;
          i += 1;
        } else {
          ends.push(cut);
          line = cut;
        }
      },
    }
  }
  if ends.last() != Some(&(start + para.len())) {
    ends.push(start + para.len());
  }
  ends
}

/// One paragraph's lines, with bytes and heights from the paragraph's own
/// start and top, before they are lined up across the box. `spans` are
/// the paragraph's own, with bytes from its start.
fn lay_out_paragraph(
  para: &str,
  base: TextStyle,
  spans: &[TextSpan],
  ps: &ParagraphStyle,
  room: Option<f32>,
  measure: &dyn Measure,
) -> (Vec<TextLine>, f32) {
  let mut lines = Vec::new();
  let text = para;
  let start = 0;
  let range = 0..para.len();
  let runs = style_runs(range.clone(), base, spans);
  let levels = BidiLevels::new(para, None);
  let rtl = levels.is_rtl();
  // Each byte's level.
  let mut byte_level = vec![levels.paragraph; para.len() + 1];
  for ((i, c), &l) in para.char_indices().zip(&levels.levels) {
    byte_level[i..i + c.len_utf8()].fill(l);
  }
  let ends = match room {
    Some(room) => wrap_paragraph(text, start, para, room, &runs, measure),
    None => vec![range.end],
  };
  let mut y = ps.space_before;
  let mut line_start = start;
  for (k, &end) in ends.iter().enumerate() {
    let first = k == 0;
    let last = k + 1 == ends.len();
    let mut pieces: Vec<(Piece, u8)> = Vec::new();
    for (r, style, look) in &runs {
      let a = r.start.max(line_start);
      let b = r.end.min(end);
      let mut s = a;
      // Split at changes of direction, on whole characters.
      while s < b {
        let level = byte_level[s - start];
        let mut e = s;
        while e < b
          && (byte_level[e - start] == level || !text.is_char_boundary(e))
        {
          e += 1;
        }
        pieces.push((
          Piece {
            range: s..e,
            x: 0.0,
            width: measure.text(&text[s..e], *style).width,
            style: *style,
            look: look.clone(),
            rtl: level % 2 == 1,
          },
          level,
        ));
        s = e;
      }
    }
    if pieces.is_empty() {
      let (style, look) = styled(base, style_at(spans, line_start));
      pieces.push((
        Piece {
          range: line_start..line_start,
          x: 0.0,
          width: 0.0,
          style,
          look,
          rtl,
        },
        levels.paragraph,
      ));
    }
    // Visual order, by the pieces' levels (L2).
    let order = dovetail_text::visual_order(
      &pieces.iter().map(|(_, l)| *l).collect::<Vec<_>>(),
    );
    let mut placed: Vec<Piece> = order
      .into_iter()
      .map(|i| pieces[i].0.clone())
      .collect();
    let mut x = 0.0;
    for piece in &mut placed {
      piece.x = x;
      x += piece.width;
    }
    // Spaces at the end of a wrapped line do not count.
    let trimmed = if last {
      x
    } else {
      let t = text[line_start..end].trim_end_matches([' ', '\u{3000}', '\t']);
      width_of(text, line_start..line_start + t.len(), &runs, measure)
    };
    let (mut ascent, mut descent) = (0.0f32, 0.0f32);
    for piece in &placed {
      let LineMetrics { baseline: a, height: h } = measure.metrics(piece.style);
      ascent = ascent.max(a);
      descent = descent.max(h - a);
    }
    // The mark's place is set once the box's width is known; until then
    // its `x` holds its width.
    let marker = (first && ps.marker.is_some()).then(|| {
      let text: Rc<str> = ps.marker.clone().unwrap_or_else(|| Rc::from(""));
      let (style, look) = styled(base, style_at(spans, 0));
      Marker {
        x: measure.text(&text, style).width,
        text,
        style,
        color: look.color,
      }
    });
    lines.push(TextLine {
      range: line_start..end,
      paragraph: 0,
      ends_paragraph: last,
      y,
      height: ascent + descent,
      ascent,
      x: 0.0,
      width: trimmed,
      rtl,
      pieces: placed,
      marker,
    });
    y += ascent + descent;
    line_start = end;
  }
  y += ps.space_after;
  (lines, y)
}

/// A paragraph's laid-out lines, kept by a hash of all they depend on.
type Laid = Rc<(Vec<TextLine>, f32)>;

thread_local! {
  /// Paragraphs laid out lately (M26): only a paragraph that changed is
  /// laid out again, so typing in a long document stays quick.
  static PARAGRAPHS: std::cell::RefCell<std::collections::HashMap<u64, Laid>> =
    std::cell::RefCell::new(std::collections::HashMap::new());
}

/// How many paragraphs are kept before the cache starts again.
const PARAGRAPHS_KEPT: usize = 50_000;

/// A hash of everything a paragraph's lines depend on.
fn paragraph_key(
  para: &str,
  base: TextStyle,
  spans: &[TextSpan],
  ps: &ParagraphStyle,
  room: Option<f32>,
  measure: &dyn Measure,
) -> u64 {
  use std::hash::{Hash, Hasher};
  let mut h = std::collections::hash_map::DefaultHasher::new();
  para.hash(&mut h);
  hash_style(base, &mut h);
  for s in spans {
    s.start.hash(&mut h);
    s.end.hash(&mut h);
    hash_span(&s.style, &mut h);
  }
  ps.align.hash(&mut h);
  for v in [
    ps.indent,
    ps.space_before,
    ps.space_after,
  ] {
    v.to_bits().hash(&mut h);
  }
  ps.marker.hash(&mut h);
  room.map(f32::to_bits).hash(&mut h);
  // The measuring: where it is, and what it gives for a sample, so another
  // measure at the same place is not mistaken for it.
  (std::ptr::from_ref(measure).cast::<()>() as usize).hash(&mut h);
  measure
    .text("Mg", base)
    .width
    .to_bits()
    .hash(&mut h);
  measure
    .metrics(base)
    .height
    .to_bits()
    .hash(&mut h);
  h.finish()
}

/// Hashes a font.
pub(crate) fn hash_style(
  s: TextStyle,
  h: &mut impl std::hash::Hasher,
) {
  use std::hash::Hash;
  s.size.to_bits().hash(h);
  s.weight.hash(h);
  s.italic.hash(h);
  s.family.hash(h);
}

/// Hashes a span's style.
pub(crate) fn hash_span(
  s: &SpanStyle,
  h: &mut impl std::hash::Hasher,
) {
  use std::hash::Hash;
  s.size.map(f32::to_bits).hash(h);
  s.weight.hash(h);
  s.italic.hash(h);
  s.underline.hash(h);
  s.strikethrough.hash(h);
  for c in [s.color, s.background] {
    c.map(|c| [c.r, c.g, c.b, c.a].map(f32::to_bits))
      .hash(h);
  }
  s.family.hash(h);
  s.link.hash(h);
}

/// Each paragraph's spans, with bytes from its start. A span across
/// paragraphs is cut into each; an empty span goes to the paragraph that
/// holds it.
fn spans_by_paragraph(
  starts: &[(usize, usize)],
  rich: Option<&RichText>,
) -> Vec<Vec<TextSpan>> {
  let mut out = vec![Vec::new(); starts.len()];
  let Some(rich) = rich else {
    return out;
  };
  for span in &rich.spans {
    // The first paragraph that ends at or after the span's start.
    let first = starts.partition_point(|&(_, end)| end < span.start);
    for (i, &(start, end)) in starts.iter().enumerate().skip(first) {
      if start > span.end || (start == span.end && span.start != span.end) {
        break;
      }
      let a = span.start.max(start);
      let b = span.end.min(end);
      if a < b || (span.start == span.end && a == b) {
        out[i].push(TextSpan {
          start: a - start,
          end: b - start,
          style: span.style.clone(),
        });
      }
      if span.start == span.end {
        break;
      }
    }
  }
  out
}

/// Lays out `text`: each paragraph wraps to `wrap_width` when given, and
/// lines up across `box_width` when given (otherwise across the widest
/// line). Paragraphs that have not changed since they were last laid out
/// are reused.
///
/// This wraps text to 45 pixels, where each character is 6 pixels wide:
///
/// ```
/// use dovetail_layout::{FixedPitch, TextStyle, lay_out};
///
/// let text = "one two three";
/// let lines = lay_out(
///   text,
///   TextStyle::from(10.0),
///   None,
///   Some(45.0),
///   None,
///   &FixedPitch::default(),
/// );
/// let shown: Vec<_> =
///   lines.lines.iter().map(|l| text[l.range.clone()].trim()).collect();
/// assert_eq!(shown, ["one two", "three"]);
/// assert_eq!(lines.height, 25.0);
/// assert_eq!(lines.line_of(9), Some(1));
/// ```
pub fn lay_out(
  text: impl Into<std::rc::Rc<str>>,
  base: TextStyle,
  rich: Option<&RichText>,
  wrap_width: Option<f32>,
  box_width: Option<f32>,
  measure: &dyn Measure,
) -> TextLines {
  let shared: std::rc::Rc<str> = text.into();
  let text: &str = &shared;
  let mut lines: Vec<TextLine> = Vec::new();
  let mut y = 0.0f32;
  let default_style = ParagraphStyle::default();
  let starts: Vec<(usize, usize)> = paragraphs(text)
    .map(|(start, p)| (start, start + p.len()))
    .collect();
  let spans = spans_by_paragraph(&starts, rich);
  for (p, (start, para)) in paragraphs(text).enumerate() {
    let ps = rich
      .and_then(|r| r.paragraphs.get(p))
      .unwrap_or(&default_style);
    let room = wrap_width.map(|w| (w - ps.indent).max(1.0));
    let key = paragraph_key(para, base, &spans[p], ps, room, measure);
    let laid = PARAGRAPHS.with_borrow(|c| c.get(&key).cloned());
    let laid = match laid {
      Some(l) => l,
      None => {
        let l: Laid =
          Rc::new(lay_out_paragraph(para, base, &spans[p], ps, room, measure));
        PARAGRAPHS.with_borrow_mut(|c| {
          if c.len() >= PARAGRAPHS_KEPT {
            c.clear();
          }
          c.insert(key, Rc::clone(&l));
        });
        l
      },
    };
    for line in &laid.0 {
      let mut line = line.clone();
      line.range = line.range.start + start..line.range.end + start;
      line.paragraph = p;
      line.y += y;
      for piece in &mut line.pieces {
        piece.range = piece.range.start + start..piece.range.end + start;
      }
      lines.push(line);
    }
    y += laid.1;
  }
  let indents: Vec<f32> = lines
    .iter()
    .map(|l| {
      rich
        .and_then(|r| r.paragraphs.get(l.paragraph))
        .map_or(0.0, |p| p.indent)
    })
    .collect();
  let widest = lines
    .iter()
    .zip(&indents)
    .map(|(l, i)| l.width + i)
    .fold(0.0, f32::max);
  let across = box_width.unwrap_or(widest);
  for (line, &indent) in lines.iter_mut().zip(&indents) {
    let align = rich
      .and_then(|r| r.paragraphs.get(line.paragraph))
      .map_or(TextAlign::Start, |p| p.align);
    let room = (across - indent - line.width).max(0.0);
    // The side the indent is on: the start.
    let before = if line.rtl { 0.0 } else { indent };
    line.x = match (align, line.rtl) {
      (TextAlign::Centre, _) => before + room / 2.0,
      (TextAlign::Left, _)
      | (TextAlign::Start, false)
      | (TextAlign::End, true) => before,
      (TextAlign::Right, _)
      | (TextAlign::Start, true)
      | (TextAlign::End, false) => before + room,
    };
    if let Some(m) = &mut line.marker {
      let (width, gap) = (m.x, m.style.size * 0.5);
      m.x = if line.rtl {
        across - indent + gap
      } else {
        (indent - gap - width).max(0.0)
      };
    }
    shift(line);
  }
  TextLines {
    text: std::rc::Rc::clone(&shared),
    lines,
    width: widest,
    height: y,
  }
}

/// Moves a line's pieces by its `x`, so they are from the box's left edge.
fn shift(line: &mut TextLine) {
  for piece in &mut line.pieces {
    piece.x += line.x;
  }
}

impl TextLines {
  /// The text the lines show.
  pub fn text(&self) -> &str {
    &self.text
  }

  /// The line the caret before byte `at` is on: the line that holds it,
  /// or, where a line wraps, the line it starts.
  pub fn line_of(
    &self,
    at: usize,
  ) -> Option<usize> {
    self
      .lines
      .iter()
      .position(|l| l.range.start <= at && at < l.range.end)
      .or_else(|| {
        self
          .lines
          .iter()
          .position(|l| l.range.end == at && l.ends_paragraph)
      })
      .or_else(|| (!self.lines.is_empty()).then(|| self.lines.len() - 1))
  }

  /// How far from the box's left edge the caret before byte `at` goes,
  /// on line `line`, or `None` when there is no such line.
  pub fn caret_x(
    &self,
    line: usize,
    at: usize,
    measure: &dyn Measure,
  ) -> Option<f32> {
    let text = &*self.text;
    let l = self.lines.get(line)?;
    // Between two pieces, the caret goes at the end of the one before it
    // in the text, as it did before the line had pieces: where text runs
    // one way meets text that runs the other, that is the side it was
    // typed on.
    let piece = l
      .pieces
      .iter()
      .find(|p| p.range.start < at && at < p.range.end)
      .or_else(|| {
        l.pieces
          .iter()
          .find(|p| p.range.end == at && p.range.start < at)
      })
      .or_else(|| l.pieces.iter().find(|p| p.range.start == at));
    Some(match piece {
      Some(p) => {
        let t = &text[p.range.clone()];
        p.x + measure.caret_x(t, p.style, at - p.range.start)
      },
      None => {
        if l.rtl {
          l.x
        } else {
          l.x + l.width
        }
      },
    })
  }

  /// The pieces of line `line` that bytes `from..to` cover, as left and
  /// right edges from the box's left edge, or `None` when there is no
  /// such line.
  pub fn selection(
    &self,
    line: usize,
    from: usize,
    to: usize,
    measure: &dyn Measure,
  ) -> Option<Vec<(f32, f32)>> {
    let text = &*self.text;
    let mut out = Vec::new();
    for p in &self.lines.get(line)?.pieces {
      let a = from.max(p.range.start);
      let b = to.min(p.range.end);
      if a >= b {
        continue;
      }
      let t = &text[p.range.clone()];
      for (x0, x1) in
        measure.selection(t, p.style, a - p.range.start, b - p.range.start)
      {
        out.push((p.x + x0, p.x + x1));
      }
    }
    Some(out)
  }

  /// The byte nearest the point (`x`, `y`) from the box's top-left corner:
  /// where a click there puts the caret.
  pub fn byte_at(
    &self,
    x: f32,
    y: f32,
    measure: &dyn Measure,
  ) -> usize {
    let Some(line) = self
      .lines
      .iter()
      .position(|l| y < l.y + l.height)
      .or_else(|| (!self.lines.is_empty()).then(|| self.lines.len() - 1))
    else {
      return 0;
    };
    self.byte_in_line(line, x, measure).unwrap_or(0)
  }

  /// The byte of line `line` nearest to `x` from the box's left edge, or
  /// `None` when there is no such line.
  pub fn byte_in_line(
    &self,
    line: usize,
    x: f32,
    measure: &dyn Measure,
  ) -> Option<usize> {
    let text = &*self.text;
    let l = self.lines.get(line)?;
    let Some(first) = l.pieces.first() else {
      return Some(l.range.start);
    };
    let last = l.pieces.last().unwrap_or(first);
    let piece = if x < first.x {
      first
    } else if x >= last.x + last.width {
      last
    } else {
      l.pieces
        .iter()
        .find(|p| x < p.x + p.width)
        .unwrap_or(last)
    };
    let t = &text[piece.range.clone()];
    let at = piece.range.start + measure.byte_at(t, piece.style, x - piece.x);
    // A wrapped line's caret cannot go past its spaces into the next one.
    if !l.ends_paragraph && at >= l.range.end && l.range.end > l.range.start {
      let trimmed =
        text[l.range.clone()].trim_end_matches([' ', '\u{3000}', '\t']);
      return Some((l.range.start + trimmed.len()).min(l.range.end));
    }
    Some(at.clamp(l.range.start, l.range.end))
  }
}
