//! Drawing a page on the CPU for a print preview (M24 prototype, D0034),
//! with the text package's glyph rasteriser for every filled path and
//! glyph, to measure how long a busy page takes.

use dovetail_desktop::prototype_print::PathPart;
use dovetail_text::{Outline, Point, Segment, rasterize};

use crate::page::{Document, Item, Page};

/// A page drawn at `scale` pixels a point, as straight RGBA.
pub struct Picture {
  pub width: u32,
  pub height: u32,
  pub rgba: Vec<u8>,
}

impl Picture {
  /// Paints `coverage` (0 to 255) in `rgb`, its top-left at `(x, y)`.
  fn paint(
    &mut self,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    coverage: &[u8],
    rgb: [u8; 3],
  ) {
    for by in 0..height as i32 {
      let py = y + by;
      if py < 0 || py >= self.height as i32 {
        continue;
      }
      for bx in 0..width as i32 {
        let px = x + bx;
        if px < 0 || px >= self.width as i32 {
          continue;
        }
        let a = u32::from(coverage[(by * width as i32 + bx) as usize]);
        if a == 0 {
          continue;
        }
        let i = ((py as u32 * self.width + px as u32) * 4) as usize;
        for c in 0..3 {
          let d = u32::from(self.rgba[i + c]);
          self.rgba[i + c] =
            ((d * (255 - a) + u32::from(rgb[c]) * a) / 255) as u8;
        }
      }
    }
  }
}

/// A path as an outline in pixels, with y up as the rasteriser wants.
fn outline(
  path: &[PathPart],
  scale: f32,
) -> Outline {
  let p = |(x, y): (f32, f32)| Point { x: x * scale, y: -y * scale };
  let mut segments = Vec::new();
  let (mut start, mut at) = (None, Point { x: 0.0, y: 0.0 });
  for part in path {
    match *part {
      PathPart::Move(a) => {
        if let Some(s) = start.take() {
          segments.push(Segment::Line(at, s));
        }
        at = p(a);
        start = Some(at);
      },
      PathPart::Line(b) => {
        segments.push(Segment::Line(at, p(b)));
        at = p(b);
      },
      PathPart::Cubic(b, c, d) => {
        segments.push(Segment::Cubic(at, p(b), p(c), p(d)));
        at = p(d);
      },
      PathPart::Close => {
        if let Some(s) = start.take() {
          segments.push(Segment::Line(at, s));
          at = s;
        }
      },
    }
  }
  if let Some(s) = start {
    segments.push(Segment::Line(at, s));
  }
  let mut min = Point { x: f32::MAX, y: f32::MAX };
  let mut max = Point { x: f32::MIN, y: f32::MIN };
  for s in &segments {
    let points: &[Point] = match s {
      Segment::Line(a, b) => &[*a, *b],
      Segment::Quad(a, b, c) => &[*a, *b, *c],
      Segment::Cubic(a, b, c, d) => &[*a, *b, *c, *d],
    };
    for q in points {
      min = Point { x: min.x.min(q.x), y: min.y.min(q.y) };
      max = Point { x: max.x.max(q.x), y: max.y.max(q.y) };
    }
  }
  Outline { segments, bounds: (min, max) }
}

/// A straight stroke as a filled rectangle around it. Curved strokes are
/// left out of the prototype.
fn stroke_outline(
  path: &[PathPart],
  width: f32,
) -> Vec<PathPart> {
  let mut out = Vec::new();
  let mut at = (0.0, 0.0);
  for part in path {
    match *part {
      PathPart::Move(a) => at = a,
      PathPart::Line(b) => {
        let (dx, dy) = (b.0 - at.0, b.1 - at.1);
        let len = (dx * dx + dy * dy).sqrt().max(f32::EPSILON);
        let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
        out.extend([
          PathPart::Move((at.0 + nx, at.1 + ny)),
          PathPart::Line((b.0 + nx, b.1 + ny)),
          PathPart::Line((b.0 - nx, b.1 - ny)),
          PathPart::Line((at.0 - nx, at.1 - ny)),
          PathPart::Close,
        ]);
        at = b;
      },
      PathPart::Cubic(_, _, d) => at = d,
      PathPart::Close => {},
    }
  }
  out
}

/// Draws `page` at `scale` pixels a point.
pub fn draw(
  doc: &Document,
  page: &Page,
  scale: f32,
) -> Picture {
  let width = (doc.size.0 * scale).ceil() as u32;
  let height = (doc.size.1 * scale).ceil() as u32;
  let mut picture = Picture {
    width,
    height,
    rgba: vec![255; (width * height * 4) as usize],
  };
  let fill = |picture: &mut Picture, path: &[PathPart], rgb: [u8; 3]| {
    let b = rasterize(&outline(path, scale), 1.0, 0.0);
    picture.paint(b.left, -b.top, b.width, b.height, &b.coverage, rgb);
  };
  for item in &page.items {
    match item {
      Item::Fill { path, rgb } => fill(&mut picture, path, *rgb),
      Item::Stroke { path, width, rgb } => {
        fill(
          &mut picture,
          &stroke_outline(path, width.max(1.0 / scale)),
          *rgb,
        );
      },
      Item::Text(run) => {
        let Some(font) = doc.fonts[run.font].fonts.font(0) else {
          continue;
        };
        let s = run.size / font.units_per_em() * scale;
        for g in &run.glyphs {
          let b = rasterize(&font.outline(g.id), s, 0.0);
          let x = ((run.origin.0 + g.x) * scale).round() as i32 + b.left;
          let y = ((run.origin.1 - g.y) * scale).round() as i32 - b.top;
          picture.paint(x, y, b.width, b.height, &b.coverage, run.rgb);
        }
      },
      Item::Image {
        rect: (x, y, w, h),
        width: iw,
        height: ih,
        rgba,
      } => {
        let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
        for py in 0..ph {
          for px in 0..pw {
            let sx = (px * iw / pw.max(1)).min(iw - 1);
            let sy = (py * ih / ph.max(1)).min(ih - 1);
            let s = ((sy * iw + sx) * 4) as usize;
            let a = [rgba[s + 3]];
            let rgb = [rgba[s], rgba[s + 1], rgba[s + 2]];
            picture.paint(
              (x * scale) as i32 + px as i32,
              (y * scale) as i32 + py as i32,
              1,
              1,
              &a,
              rgb,
            );
          }
        }
      },
    }
  }
  picture
}
