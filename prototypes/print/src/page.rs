//! Pages as a list of things to draw, in points from the top-left corner
//! with y down (M24 prototype): paths, shaped text and images. The same
//! list is written to PDF, sent to a Windows printer, and drawn in the
//! preview.

use std::rc::Rc;

use dovetail_desktop::prototype_print::PathPart;
use dovetail_text::{Fonts, Segment};

/// A font file the pages use.
pub struct FontFile {
  pub bytes: Vec<u8>,
  pub family: String,
  /// Its shaping, which also gives its outlines.
  pub fonts: Fonts,
}

/// One glyph of a run: its number, pen position along the run, height
/// above the baseline (marks), and the text it shows.
#[derive(Clone, Debug)]
pub struct Glyph {
  pub id: u16,
  pub x: f32,
  pub y: f32,
  pub text: String,
}

/// Shaped text in one font.
#[derive(Clone, Debug)]
pub struct Run {
  pub font: usize,
  pub size: f32,
  pub origin: (f32, f32),
  pub glyphs: Vec<Glyph>,
  pub rgb: [u8; 3],
}

/// One thing on a page.
#[derive(Clone, Debug)]
pub enum Item {
  Fill {
    path: Vec<PathPart>,
    rgb: [u8; 3],
  },
  Stroke {
    path: Vec<PathPart>,
    width: f32,
    rgb: [u8; 3],
  },
  Text(Run),
  Image {
    rect: (f32, f32, f32, f32),
    width: u32,
    height: u32,
    rgba: Rc<Vec<u8>>,
  },
}

pub struct Page {
  pub items: Vec<Item>,
}

/// A document: its page size in points, its fonts and its pages.
pub struct Document {
  pub size: (f32, f32),
  pub fonts: Vec<FontFile>,
  pub pages: Vec<Page>,
}

impl Document {
  /// Shapes `text` in font `font` at `size` points, starting at `origin`
  /// on the baseline. Glyphs the font does not have are left out.
  pub fn text(
    &self,
    font: usize,
    text: &str,
    size: f32,
    origin: (f32, f32),
    rgb: [u8; 3],
  ) -> Item {
    let line = self.fonts[font].fonts.shape(text, size);
    let mut seen_bytes = usize::MAX;
    let glyphs = line
      .glyphs
      .iter()
      .filter(|g| g.font == 0)
      .map(|g| {
        // The text of a cluster goes with its first glyph only.
        let t = if g.byte == seen_bytes {
          String::new()
        } else {
          text[g.byte..g.byte_end].to_owned()
        };
        seen_bytes = g.byte;
        Glyph { id: g.glyph, x: g.x, y: g.y, text: t }
      })
      .collect();
    Item::Text(Run { font, size, origin, glyphs, rgb })
  }

  /// A glyph's outline as a path, in points on the page.
  pub fn glyph_path(
    &self,
    run: &Run,
    glyph: &Glyph,
  ) -> Vec<PathPart> {
    let Some(font) = self.fonts[run.font].fonts.font(0) else {
      return Vec::new();
    };
    let scale = run.size / font.units_per_em();
    let (ox, oy) = (run.origin.0 + glyph.x, run.origin.1 - glyph.y);
    let at = |p: dovetail_text::Point| (ox + p.x * scale, oy - p.y * scale);
    let outline = font.outline(glyph.id);
    let mut path = Vec::new();
    let mut last: Option<(f32, f32)> = None;
    for segment in &outline.segments {
      let start = match segment {
        Segment::Line(a, _) | Segment::Quad(a, ..) | Segment::Cubic(a, ..) => {
          at(*a)
        },
      };
      if last != Some(start) {
        if last.is_some() {
          path.push(PathPart::Close);
        }
        path.push(PathPart::Move(start));
      }
      let end = match *segment {
        Segment::Line(_, b) => {
          path.push(PathPart::Line(at(b)));
          at(b)
        },
        Segment::Quad(a, b, c) => {
          // A quadratic curve as a cubic one.
          let (a, b, c) = (at(a), at(b), at(c));
          let lerp = |p: (f32, f32), q: (f32, f32)| {
            (p.0 + (q.0 - p.0) * 2.0 / 3.0, p.1 + (q.1 - p.1) * 2.0 / 3.0)
          };
          path.push(PathPart::Cubic(lerp(a, b), lerp(c, b), c));
          c
        },
        Segment::Cubic(_, b, c, d) => {
          path.push(PathPart::Cubic(at(b), at(c), at(d)));
          at(d)
        },
      };
      last = Some(end);
    }
    if last.is_some() {
      path.push(PathPart::Close);
    }
    path
  }
}

/// A rectangle as a path.
pub fn rect(
  x: f32,
  y: f32,
  w: f32,
  h: f32,
) -> Vec<PathPart> {
  vec![
    PathPart::Move((x, y)),
    PathPart::Line((x + w, y)),
    PathPart::Line((x + w, y + h)),
    PathPart::Line((x, y + h)),
    PathPart::Close,
  ]
}

/// A circle as four cubic curves.
pub fn circle(
  cx: f32,
  cy: f32,
  r: f32,
) -> Vec<PathPart> {
  let k = 0.552_284_8 * r;
  vec![
    PathPart::Move((cx + r, cy)),
    PathPart::Cubic((cx + r, cy + k), (cx + k, cy + r), (cx, cy + r)),
    PathPart::Cubic((cx - k, cy + r), (cx - r, cy + k), (cx - r, cy)),
    PathPart::Cubic((cx - r, cy - k), (cx - k, cy - r), (cx, cy - r)),
    PathPart::Cubic((cx + k, cy - r), (cx + r, cy - k), (cx + r, cy)),
    PathPart::Close,
  ]
}

/// A line from one point to another.
pub fn line(
  a: (f32, f32),
  b: (f32, f32),
) -> Vec<PathPart> {
  vec![PathPart::Move(a), PathPart::Line(b)]
}
