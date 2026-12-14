//! Drawing a page: [`PageCanvas`] records what is drawn as a list of
//! commands, in points from the page's top-left corner with y down.

use dovetail_core::{Color, Corners, Fit, Picture};
use dovetail_core::{Point, Size};
use dovetail_image::path::{
  Affine, Cap, Join, Path, Point as PathPoint, Segment, Stroke,
};
use dovetail_image::raster::FillRule;
use dovetail_image::{Bitmap, Icon};
use dovetail_layout::{Rect, TextStyle};
use dovetail_text::Fonts;

use crate::measure::PageMeasure;
use crate::page::{Command, Glyph, GlyphRun, Page, PrintFont, PrintImage};

/// How far, in points, a flattened icon curve may stray from the true one.
const ICON_TOLERANCE: f32 = 0.01;

/// A rectangle as a path.
pub fn rect_path(r: Rect) -> Path {
  Path(vec![
    Segment::Move(PathPoint::new(r.x, r.y)),
    Segment::Line(PathPoint::new(r.x + r.width, r.y)),
    Segment::Line(PathPoint::new(r.x + r.width, r.y + r.height)),
    Segment::Line(PathPoint::new(r.x, r.y + r.height)),
    Segment::Close,
  ])
}

/// A rectangle with corners rounded by `radius` as a path: one radius for
/// every corner, or [`Corners`] for each its own (D0042).
pub fn rounded_rect_path(
  r: Rect,
  radius: impl Into<Corners>,
) -> Path {
  let most = (r.width / 2.0).min(r.height / 2.0).max(0.0);
  let c = radius.into();
  let fit = |v: f32| v.min(most).max(0.0);
  let (tl, tr, br, bl) = (
    fit(c.top_left),
    fit(c.top_right),
    fit(c.bottom_right),
    fit(c.bottom_left),
  );
  if tl.max(tr).max(br).max(bl) <= 0.0 {
    return rect_path(r);
  }
  // The control points of a quarter circle as a cubic curve are this far
  // from the corner.
  let k = |radius: f32| radius * (1.0 - 0.552_284_8);
  let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.width, r.y + r.height);
  let p = PathPoint::new;
  Path(vec![
    Segment::Move(p(x0 + tl, y0)),
    Segment::Line(p(x1 - tr, y0)),
    Segment::Cubic(p(x1 - k(tr), y0), p(x1, y0 + k(tr)), p(x1, y0 + tr)),
    Segment::Line(p(x1, y1 - br)),
    Segment::Cubic(p(x1, y1 - k(br)), p(x1 - k(br), y1), p(x1 - br, y1)),
    Segment::Line(p(x0 + bl, y1)),
    Segment::Cubic(p(x0 + k(bl), y1), p(x0, y1 - k(bl)), p(x0, y1 - bl)),
    Segment::Line(p(x0, y0 + tl)),
    Segment::Cubic(p(x0, y0 + k(tl)), p(x0 + k(tl), y0), p(x0 + tl, y0)),
    Segment::Close,
  ])
}

/// A circle as a path of four cubic curves.
pub fn circle_path(
  centre: impl Into<Point>,
  radius: f32,
) -> Path {
  let Point { x: cx, y: cy } = centre.into();
  let k = 0.552_284_8 * radius;
  Path(vec![
    Segment::Move(PathPoint::new(cx + radius, cy)),
    Segment::Cubic(
      PathPoint::new(cx + radius, cy + k),
      PathPoint::new(cx + k, cy + radius),
      PathPoint::new(cx, cy + radius),
    ),
    Segment::Cubic(
      PathPoint::new(cx - k, cy + radius),
      PathPoint::new(cx - radius, cy + k),
      PathPoint::new(cx - radius, cy),
    ),
    Segment::Cubic(
      PathPoint::new(cx - radius, cy - k),
      PathPoint::new(cx - k, cy - radius),
      PathPoint::new(cx, cy - radius),
    ),
    Segment::Cubic(
      PathPoint::new(cx + k, cy - radius),
      PathPoint::new(cx + radius, cy - k),
      PathPoint::new(cx + radius, cy),
    ),
    Segment::Close,
  ])
}

/// A straight line as a path.
pub fn line_path(
  from: impl Into<Point>,
  to: impl Into<Point>,
) -> Path {
  let from: Point = from.into();
  let to: Point = to.into();
  Path(vec![
    Segment::Move(PathPoint::new(from.x, from.y)),
    Segment::Line(PathPoint::new(to.x, to.y)),
  ])
}

/// A plain stroke `width` points wide, with square ends and pointed
/// corners.
pub fn stroke_of(width: f32) -> Stroke {
  Stroke {
    width,
    cap: Cap::Butt,
    join: Join::Miter,
    miter_limit: 4.0,
  }
}

/// Records what is drawn on one page.
///
/// Draw in points from the page's top-left corner, with y down. Text is
/// shaped with the system's fonts, as on the screen, and kept as text.
/// Colours come from the application, usually its theme.
///
/// A filled box, a line and a circle, in the theme's colours:
///
/// ```
/// use dovetail_layout::Rect;
/// use dovetail_print::{PageCanvas, PageSetup, circle_path};
/// use dovetail_theme::ThemeData;
///
/// let colors = ThemeData::light().colors;
/// let mut canvas = PageCanvas::new(PageSetup::default().size());
/// let bar = Rect::new(36.0, 36.0, 200.0, 40.0);
/// canvas.fill_rect(bar, colors.primary_container);
/// canvas.line((36.0, 90.0), (236.0, 90.0), 0.5, colors.outline);
/// canvas.stroke(circle_path((136.0, 160.0), 40.0), 1.0, colors.primary);
/// let page = canvas.finish();
/// assert_eq!(page.size, PageSetup::default().size());
/// assert_eq!(page.commands.len(), 3);
/// ```
#[derive(Debug)]
pub struct PageCanvas {
  size: (f32, f32),
  commands: Vec<Command>,
  measure: PageMeasure,
  /// The transform now, and the ones saved.
  transform: Affine,
  saved: Vec<Affine>,
}

impl PageCanvas {
  /// A blank page of `size` points.
  pub fn new(size: Size) -> PageCanvas {
    PageCanvas::with_measure(size, PageMeasure::default())
  }

  /// A blank page whose text is shaped with `measure`'s fonts.
  pub fn with_measure(
    size: Size,
    measure: PageMeasure,
  ) -> PageCanvas {
    PageCanvas {
      size: size.into(),
      commands: Vec::new(),
      measure,
      transform: Affine::IDENTITY,
      saved: Vec::new(),
    }
  }

  /// The page's width and height in points.
  pub fn size(&self) -> Size {
    self.size.into()
  }

  /// The measure text is shaped with, for laying text out to draw.
  pub fn measure(&self) -> &PageMeasure {
    &self.measure
  }

  /// Keeps the transform and clip, until [`PageCanvas::restore`].
  pub fn save(&mut self) {
    self.saved.push(self.transform);
    self.commands.push(Command::Save);
  }

  /// Goes back to the transform and clip of the last
  /// [`PageCanvas::save`]. Does nothing when nothing was saved.
  pub fn restore(&mut self) {
    if let Some(t) = self.saved.pop() {
      self.transform = t;
      self.commands.push(Command::Restore);
    }
  }

  /// Transforms what is drawn after, until the next restore.
  pub fn transform(
    &mut self,
    t: Affine,
  ) {
    self.transform = t.then(self.transform);
    self.commands.push(Command::Transform(t));
  }

  /// Moves what is drawn after by `x` across and `y` down.
  pub fn translate(
    &mut self,
    x: f32,
    y: f32,
  ) {
    if x != 0.0 || y != 0.0 {
      self.transform(Affine::translate(x, y));
    }
  }

  /// Draws only inside `path` from now on, until the next restore.
  pub fn clip(
    &mut self,
    path: Path,
  ) {
    self
      .commands
      .push(Command::Clip { path, rule: FillRule::NonZero });
  }

  /// Draws only inside `r` from now on, until the next restore.
  pub fn clip_rect(
    &mut self,
    r: Rect,
  ) {
    self.clip(rect_path(r));
  }

  /// Fills `path` with `color`, with the nonzero rule.
  pub fn fill(
    &mut self,
    path: Path,
    color: Color,
  ) {
    self.fill_with(path, FillRule::NonZero, color);
  }

  /// Fills `path` with `color`, with `rule`.
  pub fn fill_with(
    &mut self,
    path: Path,
    rule: FillRule,
    color: Color,
  ) {
    if color.a > 0.0 {
      self
        .commands
        .push(Command::Fill { path, rule, color });
    }
  }

  /// Strokes `path` with a line `width` points wide.
  pub fn stroke(
    &mut self,
    path: Path,
    width: f32,
    color: Color,
  ) {
    self.stroke_with(path, stroke_of(width), color);
  }

  /// Strokes `path` with `stroke`.
  pub fn stroke_with(
    &mut self,
    path: Path,
    stroke: Stroke,
    color: Color,
  ) {
    if color.a > 0.0 && stroke.width > 0.0 {
      self
        .commands
        .push(Command::Stroke { path, stroke, color });
    }
  }

  /// Fills a rectangle.
  pub fn fill_rect(
    &mut self,
    r: Rect,
    color: Color,
  ) {
    self.fill(rect_path(r), color);
  }

  /// A straight line `width` points wide.
  pub fn line(
    &mut self,
    from: impl Into<Point>,
    to: impl Into<Point>,
    width: f32,
    color: Color,
  ) {
    let from: Point = from.into();
    let to: Point = to.into();
    self.stroke(line_path(from, to), width, color);
  }

  /// A box with corners rounded by `radius`, one for all or [`Corners`]
  /// for each, filled with `fill`, with a border inside its edge when
  /// `border` gives one: its width and colour.
  pub fn rounded_rect(
    &mut self,
    r: Rect,
    radius: impl Into<Corners>,
    fill: Color,
    border: Option<(f32, Color)>,
  ) {
    let radius = radius.into();
    self.fill(rounded_rect_path(r, radius), fill);
    if let Some((width, color)) = border
      && width > 0.0
    {
      // The border is inside the edge, as on the screen.
      let half = width / 2.0;
      let inner = Rect::new(
        r.x + half,
        r.y + half,
        (r.width - width).max(0.0),
        (r.height - width).max(0.0),
      );
      self.stroke(rounded_rect_path(inner, radius.grown(-half)), width, color);
    }
  }

  /// Draws one line of `text` in `style`, its baseline starting at `at`,
  /// and gives its width. Text that runs right to left is shaped and put
  /// in order as on the screen.
  pub fn text(
    &mut self,
    text: &str,
    at: impl Into<Point>,
    style: TextStyle,
    color: Color,
  ) -> f32 {
    let at: Point = at.into();
    let fonts = self.measure.fonts_for(style);
    self.shaped(&fonts, text, style.size, at, color)
  }

  /// The width and height of `text` in `style`, one line for each `\n`.
  pub fn measure_text(
    &self,
    text: &str,
    style: TextStyle,
  ) -> Size {
    dovetail_layout::Measure::text(&self.measure, text, style)
  }

  /// Draws one line of `text` shaped with `fonts` at `size` points, its
  /// baseline starting at `at`, and gives its width.
  pub fn shaped(
    &mut self,
    fonts: &Fonts,
    text: &str,
    size: f32,
    at: impl Into<Point>,
    color: Color,
  ) -> f32 {
    let at: Point = at.into();
    let line = fonts.shape(text, size);
    let (slant, embolden) = (fonts.slant(), fonts.embolden());
    // One run for each stretch of glyphs from one font.
    let mut run: Option<(usize, GlyphRun)> = None;
    let mut last_cluster = usize::MAX;
    for g in &line.glyphs {
      let shows = if g.byte == last_cluster {
        String::new()
      } else {
        text
          .get(g.byte..g.byte_end)
          .unwrap_or("")
          .to_owned()
      };
      last_cluster = g.byte;
      if run.as_ref().is_none_or(|(f, _)| *f != g.font) {
        if let Some((_, done)) = run.take() {
          self.push_run(done);
        }
        let Some(font) = fonts.font(g.font) else {
          continue;
        };
        run = Some((
          g.font,
          GlyphRun {
            font: PrintFont::of(&font),
            size,
            origin: at,
            glyphs: Vec::new(),
            color,
            slant,
            embolden,
          },
        ));
      }
      if let Some((_, r)) = &mut run {
        r.glyphs
          .push(Glyph { id: g.glyph, x: g.x, y: g.y, text: shows });
      }
    }
    if let Some((_, done)) = run {
      self.push_run(done);
    }
    line.width
  }

  fn push_run(
    &mut self,
    run: GlyphRun,
  ) {
    if !run.glyphs.is_empty() && run.color.a > 0.0 {
      self.commands.push(Command::Glyphs(run));
    }
  }

  /// Draws glyphs already shaped.
  pub fn glyphs(
    &mut self,
    run: GlyphRun,
  ) {
    self.push_run(run);
  }

  /// Draws `image` stretched to fill `rect`.
  pub fn image(
    &mut self,
    image: &PrintImage,
    rect: Rect,
  ) {
    self.image_with_opacity(image, rect, 1.0);
  }

  /// Draws `image` stretched to fill `rect`, `opacity` solid.
  pub fn image_with_opacity(
    &mut self,
    image: &PrintImage,
    rect: Rect,
    opacity: f32,
  ) {
    if opacity > 0.0 && rect.width > 0.0 && rect.height > 0.0 {
      self.commands.push(Command::Image {
        image: image.clone(),
        rect,
        opacity,
      });
    }
  }

  /// Draws a decoded image into `rect` as `fit` says.
  pub fn bitmap(
    &mut self,
    bitmap: &Bitmap,
    rect: Rect,
    fit: Fit,
  ) {
    self.bitmap_with_opacity(bitmap, rect, fit, 1.0);
  }

  fn bitmap_with_opacity(
    &mut self,
    bitmap: &Bitmap,
    rect: Rect,
    fit: Fit,
    opacity: f32,
  ) {
    let natural = Size::new(bitmap.width() as f32, bitmap.height() as f32);
    let (Rect { x, y, width: w, height: h }, part) = fit.place(natural, rect);
    let image = PrintImage::from_bitmap(bitmap);
    if part == Rect::new(0.0, 0.0, 1.0, 1.0) {
      self.image_with_opacity(&image, Rect::new(x, y, w, h), opacity);
    } else {
      // Only part of the image shows: the whole is drawn, larger, and
      // clipped to the box.
      let (pw, ph) = (part.width.max(1e-6), part.height.max(1e-6));
      let whole =
        Rect::new(x - part.x / pw * w, y - part.y / ph * h, w / pw, h / ph);
      self.save();
      self.clip_rect(Rect::new(x, y, w, h));
      self.image_with_opacity(&image, whole, opacity);
      self.restore();
    }
  }

  /// Draws `icon` as vectors, kept in shape and centred in `rect`, in
  /// `color` unless it has colours of its own.
  pub fn icon(
    &mut self,
    icon: &Icon,
    rect: Rect,
    color: Color,
  ) {
    for outline in icon.outlines(rect.width, rect.height, ICON_TOLERANCE) {
      let mut c = match outline.color {
        Some([r, g, b, a]) => Color { r, g, b, a },
        None => color,
      };
      c.a *= outline.opacity
        * if outline.color.is_some() {
          color.a
        } else {
          1.0
        };
      let mut segs = Vec::new();
      for polygon in &outline.polygons {
        let mut points = polygon.iter();
        if let Some(first) = points.next() {
          segs.push(Segment::Move(PathPoint::new(
            first.x + rect.x,
            first.y + rect.y,
          )));
          segs.extend(points.map(|p| {
            Segment::Line(PathPoint::new(p.x + rect.x, p.y + rect.y))
          }));
          segs.push(Segment::Close);
        }
      }
      self.fill_with(Path(segs), outline.rule, c);
    }
  }

  /// Draws a picture from a view (M17): an image or an icon, in `rect`.
  /// `color` is the colour an icon without its own is drawn in, and
  /// `opacity` how solid it all is.
  pub fn picture(
    &mut self,
    picture: &Picture,
    rect: Rect,
    color: Color,
    opacity: f32,
  ) {
    if let Some(icon) = picture.source::<Icon>() {
      let color = Color {
        a: color.a * opacity,
        ..picture.color.unwrap_or(color)
      };
      self.icon(icon, rect, color);
    } else if let Some(bitmap) = picture.source::<Bitmap>() {
      self.bitmap_with_opacity(bitmap, rect, picture.fit, opacity);
    }
  }

  /// Makes `rect` a link to `url` in a PDF.
  pub fn link(
    &mut self,
    rect: Rect,
    url: impl Into<String>,
  ) {
    let corners = [
      (rect.x, rect.y),
      (rect.x + rect.width, rect.y),
      (rect.x, rect.y + rect.height),
      (rect.x + rect.width, rect.y + rect.height),
    ]
    .map(|(x, y)| self.transform.apply(PathPoint::new(x, y)));
    let x0 = corners
      .iter()
      .map(|p| p.x)
      .fold(f32::INFINITY, f32::min);
    let y0 = corners
      .iter()
      .map(|p| p.y)
      .fold(f32::INFINITY, f32::min);
    let x1 = corners
      .iter()
      .map(|p| p.x)
      .fold(f32::NEG_INFINITY, f32::max);
    let y1 = corners
      .iter()
      .map(|p| p.y)
      .fold(f32::NEG_INFINITY, f32::max);
    self.commands.push(Command::Link {
      rect: Rect::new(x0, y0, x1 - x0, y1 - y0),
      url: url.into(),
    });
  }

  /// The commands so far.
  pub fn commands(&self) -> &[Command] {
    &self.commands
  }

  /// The page drawn. Saves not restored are restored.
  pub fn finish(mut self) -> Page {
    while !self.saved.is_empty() {
      self.restore();
    }
    Page {
      size: self.size.into(),
      commands: self.commands,
    }
  }
}
