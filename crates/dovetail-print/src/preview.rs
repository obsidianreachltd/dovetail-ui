//! Drawing a page on the CPU (D0034), for the print preview and for
//! tests: the same commands a PDF and a printer get, drawn into pixels with
//! `dovetail-image`'s rasteriser and `dovetail-text`'s glyph rasteriser.

use dovetail_core::Color;
use dovetail_image::Rgba;
use dovetail_image::path::{self, Affine, Path, Point as PathPoint};
use dovetail_image::raster::{self, FillRule};

use crate::page::{Command, GlyphRun, Page, PrintImage};

/// How far, in pixels, a flattened curve may stray from the true one.
const TOLERANCE: f32 = 0.1;

/// A page drawn into pixels.
struct Target {
  width: usize,
  height: usize,
  /// Straight sRGB, from 0 to 1, with no alpha: paper is solid.
  rgb: Vec<[f32; 3]>,
}

impl Target {
  /// Paints `color` over the pixels in `bounds` (x, y, width, height)
  /// with `cover`, a coverage for each of them, times `clip`.
  fn paint(
    &mut self,
    bounds: (usize, usize, usize, usize),
    cover: &[f32],
    color: Color,
    clip: Option<&[f32]>,
  ) {
    let (bx, by, bw, bh) = bounds;
    for y in 0..bh {
      for x in 0..bw {
        let (px, py) = (bx + x, by + y);
        if px >= self.width || py >= self.height {
          continue;
        }
        let i = py * self.width + px;
        let mut a = cover[y * bw + x] * color.a;
        if let Some(clip) = clip {
          a *= clip[i];
        }
        if a <= 0.0 {
          continue;
        }
        let a = a.min(1.0);
        let d = &mut self.rgb[i];
        d[0] += (color.r - d[0]) * a;
        d[1] += (color.g - d[1]) * a;
        d[2] += (color.b - d[2]) * a;
      }
    }
  }
}

/// A box of pixels (x, y, width and height), and a coverage for each
/// pixel in it.
type Covered = ((usize, usize, usize, usize), Vec<f32>);

/// The pixels a set of polygons covers, as the box round them and a
/// coverage for each pixel in it. `None` when they cover none of the page.
fn cover(
  polygons: &[Vec<PathPoint>],
  rule: FillRule,
  width: usize,
  height: usize,
) -> Option<Covered> {
  let (mut x0, mut y0) = (f32::INFINITY, f32::INFINITY);
  let (mut x1, mut y1) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
  for p in polygons.iter().flatten() {
    x0 = x0.min(p.x);
    y0 = y0.min(p.y);
    x1 = x1.max(p.x);
    y1 = y1.max(p.y);
  }
  if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
    return None;
  }
  let bx = x0.floor().max(0.0) as usize;
  let by = y0.floor().max(0.0) as usize;
  let ex = (x1.ceil().max(0.0) as usize).min(width);
  let ey = (y1.ceil().max(0.0) as usize).min(height);
  if ex <= bx || ey <= by {
    return None;
  }
  let (bw, bh) = (ex - bx, ey - by);
  let moved: Vec<Vec<PathPoint>> = polygons
    .iter()
    .map(|poly| {
      poly
        .iter()
        .map(|p| PathPoint::new(p.x - bx as f32, p.y - by as f32))
        .collect()
    })
    .collect();
  Some(((bx, by, bw, bh), raster::fill(&moved, rule, bw, bh)))
}

/// A path as polygons in pixels.
fn polygons(
  path: &Path,
  transform: &Affine,
) -> Vec<Vec<PathPoint>> {
  path::flatten(path, transform, TOLERANCE)
    .into_iter()
    .map(|l| l.points)
    .collect()
}

#[derive(Clone)]
struct State {
  transform: Affine,
  clip: Option<Vec<f32>>,
}

/// Draws `page` at `scale` pixels a point, on white paper, and gives its
/// pixels.
pub fn draw_page(
  page: &Page,
  scale: f32,
) -> Rgba {
  let width = (page.size.width * scale).ceil().max(1.0) as usize;
  let height = (page.size.height * scale).ceil().max(1.0) as usize;
  let mut target = Target {
    width,
    height,
    rgb: vec![[1.0; 3]; width * height],
  };
  let mut state = State {
    transform: Affine::scale(scale, scale),
    clip: None,
  };
  let mut saved: Vec<State> = Vec::new();
  for c in &page.commands {
    match c {
      Command::Save => saved.push(state.clone()),
      Command::Restore => {
        if let Some(s) = saved.pop() {
          state = s;
        }
      },
      Command::Transform(t) => state.transform = t.then(state.transform),
      Command::Clip { path, rule } => {
        let mut mask = vec![0.0f32; width * height];
        if let Some((b, c)) =
          cover(&polygons(path, &state.transform), *rule, width, height)
        {
          for y in 0..b.3 {
            for x in 0..b.2 {
              mask[(b.1 + y) * width + b.0 + x] = c[y * b.2 + x];
            }
          }
        }
        if let Some(old) = &state.clip {
          for (m, o) in mask.iter_mut().zip(old) {
            *m *= o;
          }
        }
        state.clip = Some(mask);
      },
      Command::Fill { path, rule, color } => {
        if let Some((b, c)) =
          cover(&polygons(path, &state.transform), *rule, width, height)
        {
          target.paint(b, &c, *color, state.clip.as_deref());
        }
      },
      Command::Stroke { path, stroke, color } => {
        let lines = path::flatten(path, &state.transform, TOLERANCE);
        let mut s = *stroke;
        // Thin lines still show, as a printer draws them.
        s.width = (s.width * state.transform.length_scale()).max(0.5);
        let pieces = path::stroke(&lines, &s, TOLERANCE);
        if let Some((b, c)) = cover(&pieces, FillRule::NonZero, width, height) {
          target.paint(b, &c, *color, state.clip.as_deref());
        }
      },
      Command::Glyphs(run) => {
        draw_run(&mut target, run, &state);
      },
      Command::Image { image, rect, opacity } => {
        draw_image(&mut target, image, *rect, *opacity, &state);
      },
      Command::Link { .. } => {},
    }
  }
  let encode = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
  let mut pixels = Vec::with_capacity(width * height * 4);
  for p in &target.rgb {
    pixels.extend([
      encode(p[0]),
      encode(p[1]),
      encode(p[2]),
      255,
    ]);
  }
  Rgba::new(width as u32, height as u32, pixels)
    .expect("four bytes for each pixel")
}

/// Draws text. Text that is only moved and scaled is drawn with the glyph
/// rasteriser, as on the screen; text that is turned is filled as paths.
fn draw_run(
  target: &mut Target,
  run: &GlyphRun,
  state: &State,
) {
  let [a, b, c, d, e, f] = state.transform.0;
  let font = run.font.font();
  if b == 0.0 && c == 0.0 && a > 0.0 && (a - d).abs() < 1e-4 {
    let px = run.size * a;
    for g in &run.glyphs {
      let mut outline = font.outline(g.id);
      if run.slant != 0.0 {
        outline = outline.slanted(run.slant);
      }
      let mut bitmap =
        dovetail_text::rasterize(&outline, px / font.units_per_em(), 0.0);
      if run.embolden > 0.0 {
        bitmap = dovetail_text::embolden(&bitmap, run.embolden * px / 2.0);
      }
      if bitmap.width == 0 {
        continue;
      }
      let x =
        ((run.origin.x + g.x) * a + e).round() as i64 + i64::from(bitmap.left);
      let y =
        ((run.origin.y - g.y) * a + f).round() as i64 - i64::from(bitmap.top);
      if x + i64::from(bitmap.width) < 0 || y + i64::from(bitmap.height) < 0 {
        continue;
      }
      // Only the part on the page.
      let (sx, sy) = ((-x).max(0) as usize, (-y).max(0) as usize);
      let (bw, bh) = (bitmap.width as usize, bitmap.height as usize);
      if sx >= bw || sy >= bh {
        continue;
      }
      let w = bw - sx;
      let h = bh - sy;
      let mut cover = vec![0.0f32; w * h];
      for yy in 0..h {
        for xx in 0..w {
          cover[yy * w + xx] =
            f32::from(bitmap.coverage[(yy + sy) * bw + xx + sx]) / 255.0;
        }
      }
      target.paint(
        ((x.max(0)) as usize, (y.max(0)) as usize, w, h),
        &cover,
        run.color,
        state.clip.as_deref(),
      );
    }
  } else {
    for g in &run.glyphs {
      let polys = polygons(&run.glyph_path(g), &state.transform);
      if let Some((bounds, c)) =
        cover(&polys, FillRule::NonZero, target.width, target.height)
      {
        target.paint(bounds, &c, run.color, state.clip.as_deref());
      }
    }
  }
}

/// An image's pixel as a colour, `opacity` solid.
fn pixel_color(
  p: &[u8],
  opacity: f32,
) -> Color {
  let mut c = Color::TRANSPARENT;
  c.r = f32::from(p[0]) / 255.0;
  c.g = f32::from(p[1]) / 255.0;
  c.b = f32::from(p[2]) / 255.0;
  c.a = f32::from(p[3]) / 255.0 * opacity;
  c
}

/// Draws an image, through the inverse of the transform, sampling the
/// nearest pixel.
fn draw_image(
  target: &mut Target,
  image: &PrintImage,
  rect: dovetail_layout::Rect,
  opacity: f32,
  state: &State,
) {
  let rgba = image.rgba();
  let (iw, ih) = (rgba.width() as usize, rgba.height() as usize);
  if iw == 0 || ih == 0 {
    return;
  }
  // From the image's pixels to the target's.
  let to_target =
    Affine::scale(rect.width / iw as f32, rect.height / ih as f32)
      .then(Affine::translate(rect.x, rect.y))
      .then(state.transform);
  let [a, b, c, d, e, f] = to_target.0;
  let det = a * d - b * c;
  if det.abs() < 1e-12 {
    return;
  }
  let corners = [
    (0.0, 0.0),
    (iw as f32, 0.0),
    (0.0, ih as f32),
    (iw as f32, ih as f32),
  ]
  .map(|(x, y)| to_target.apply(PathPoint::new(x, y)));
  let x0 = corners
    .iter()
    .map(|p| p.x)
    .fold(f32::INFINITY, f32::min)
    .floor()
    .max(0.0) as usize;
  let y0 = corners
    .iter()
    .map(|p| p.y)
    .fold(f32::INFINITY, f32::min)
    .floor()
    .max(0.0) as usize;
  let x1 = (corners
    .iter()
    .map(|p| p.x)
    .fold(f32::NEG_INFINITY, f32::max)
    .ceil()
    .max(0.0) as usize)
    .min(target.width);
  let y1 = (corners
    .iter()
    .map(|p| p.y)
    .fold(f32::NEG_INFINITY, f32::max)
    .ceil()
    .max(0.0) as usize)
    .min(target.height);
  for py in y0..y1 {
    for px in x0..x1 {
      // The centre of the target's pixel, back in the image.
      let (tx, ty) = (px as f32 + 0.5 - e, py as f32 + 0.5 - f);
      let ix = (d * tx - c * ty) / det;
      let iy = (-b * tx + a * ty) / det;
      if ix < 0.0 || iy < 0.0 || ix >= iw as f32 || iy >= ih as f32 {
        continue;
      }
      let s = ((iy as usize) * iw + ix as usize) * 4;
      let p = &rgba.pixels()[s..s + 4];
      let color = pixel_color(p, opacity);
      target.paint((px, py, 1, 1), &[1.0], color, state.clip.as_deref());
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::canvas::{PageCanvas, rect_path};
  use dovetail_layout::Rect;

  #[test]
  fn fills_clips_and_images_land_where_drawn() {
    let red = pixel_color(&[255, 0, 0, 255], 1.0);
    let mut c = PageCanvas::new((20.0, 10.0).into());
    c.save();
    c.clip_rect(Rect::new(0.0, 0.0, 10.0, 10.0));
    c.fill(rect_path(Rect::new(5.0, 0.0, 10.0, 10.0)), red);
    c.restore();
    let image = PrintImage::from_rgba(
      Rgba::new(1, 1, vec![0, 0, 255, 255]).expect("four bytes for each pixel"),
    );
    c.image(&image, Rect::new(15.0, 5.0, 5.0, 5.0));
    let page = c.finish();
    let out = draw_page(&page, 1.0);
    let at = |x: usize, y: usize| {
      let i = (y * out.width() as usize + x) * 4;
      [
        out.pixels()[i],
        out.pixels()[i + 1],
        out.pixels()[i + 2],
      ]
    };
    assert_eq!(at(2, 5), [255, 255, 255], "left of the fill");
    assert_eq!(at(7, 5), [255, 0, 0], "inside the fill and the clip");
    assert_eq!(at(12, 5), [255, 255, 255], "clipped away");
    assert_eq!(at(17, 7), [0, 0, 255], "the image");
    assert_eq!(at(17, 2), [255, 255, 255], "above the image");
  }
}
