//! A printed page as a list of drawing commands, in points from the
//! page's top-left corner with y down (D0034). The same list is written to
//! PDF, drawn on a printer and drawn in the preview.
//!
//! Nothing here is an `Rc`, so a document can be written on a task's
//! thread.

use dovetail_core::{Point, Size};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use dovetail_core::Color;
use dovetail_image::path::{Affine, Path, Stroke};
use dovetail_image::raster::FillRule;
use dovetail_layout::Rect;
use dovetail_text::{Font, WeakFont};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn next_id() -> u64 {
  NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// A font that printed text uses, shared by every page.
#[derive(Clone, Debug)]
pub struct PrintFont {
  font: Font,
  id: u64,
}

impl PartialEq for PrintFont {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    self.id == other.id
  }
}

thread_local! {
  /// The print font made for each font the text package gave, so the same
  /// font is one font in a PDF.
  static MADE: RefCell<Vec<(WeakFont, PrintFont)>> =
    const { RefCell::new(Vec::new()) };
}

impl PrintFont {
  /// A print font for a font file read by `dovetail-text`.
  pub fn new(font: Font) -> PrintFont {
    PrintFont { font, id: next_id() }
  }

  /// The print font for a font from [`dovetail_text::Fonts`]: the same one
  /// each time for the same font.
  pub fn of(font: &Font) -> PrintFont {
    MADE.with_borrow_mut(|made| {
      made.retain(|(weak, _)| weak.upgrade().is_some());
      if let Some((_, print)) = made
        .iter()
        .find(|(weak, _)| weak.upgrade().is_some_and(|f| f.same_as(font)))
      {
        return print.clone();
      }
      let print = PrintFont::new(font.clone());
      made.push((font.downgrade(), print.clone()));
      print
    })
  }

  /// The font.
  pub fn font(&self) -> &Font {
    &self.font
  }

  /// A number that tells fonts apart in one program.
  pub fn id(&self) -> u64 {
    self.id
  }
}

/// One glyph of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
  /// The glyph's number in its font.
  pub id: u16,
  /// Its pen position, in points from the run's origin along the baseline.
  pub x: f32,
  /// How far above the baseline it sits, in points: marks are raised or
  /// lowered onto their letter.
  pub y: f32,
  /// The text it shows, for selecting and searching a PDF. Empty for the
  /// glyphs after the first in a cluster.
  pub text: String,
}

/// Glyphs of one font, shaped by `dovetail-text`.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphRun {
  /// The font.
  pub font: PrintFont,
  /// The size in points.
  pub size: f32,
  /// Where the baseline starts, in points.
  pub origin: Point,
  /// The glyphs, left to right as shown.
  pub glyphs: Vec<Glyph>,
  /// The colour.
  pub color: Color,
  /// How far glyphs lean, as a share of their height: synthetic italic.
  pub slant: f32,
  /// How much glyphs are thickened, as a share of the size: synthetic
  /// bold.
  pub embolden: f32,
}

impl GlyphRun {
  /// The outline of glyph `g` as a path in points on the page, with the
  /// run's slant. Synthetic bold is not in it: it is a stroke round it.
  pub fn glyph_path(
    &self,
    g: &Glyph,
  ) -> Path {
    use dovetail_image::path::{Point as PathPoint, Segment as PathSegment};
    use dovetail_text::Segment;
    let font = self.font.font();
    let scale = self.size / font.units_per_em();
    let (ox, oy) = (self.origin.x + g.x, self.origin.y - g.y);
    let slant = self.slant;
    let at = |p: dovetail_text::Point| {
      PathPoint::new(ox + (p.x + p.y * slant) * scale, oy - p.y * scale)
    };
    let mut segs = Vec::new();
    let mut last: Option<PathPoint> = None;
    for segment in &font.outline(g.id).segments {
      let start = match segment {
        Segment::Line(a, _) | Segment::Quad(a, ..) | Segment::Cubic(a, ..) => {
          at(*a)
        },
      };
      if last != Some(start) {
        if last.is_some() {
          segs.push(PathSegment::Close);
        }
        segs.push(PathSegment::Move(start));
      }
      let end = match *segment {
        Segment::Line(_, b) => {
          segs.push(PathSegment::Line(at(b)));
          at(b)
        },
        Segment::Quad(_, b, c) => {
          segs.push(PathSegment::Quad(at(b), at(c)));
          at(c)
        },
        Segment::Cubic(_, b, c, d) => {
          segs.push(PathSegment::Cubic(at(b), at(c), at(d)));
          at(d)
        },
      };
      last = Some(end);
    }
    if last.is_some() {
      segs.push(PathSegment::Close);
    }
    Path(segs)
  }
}

/// An image to print: its pixels, and the JPEG file it came from, which a
/// PDF keeps as it is. Cheap to clone.
#[derive(Clone, Debug)]
pub struct PrintImage {
  rgba: Arc<dovetail_image::Rgba>,
  jpeg: Option<Arc<[u8]>>,
  id: u64,
}

impl PartialEq for PrintImage {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    self.id == other.id
  }
}

impl PrintImage {
  /// An image of straight sRGB pixels.
  pub fn from_rgba(rgba: dovetail_image::Rgba) -> PrintImage {
    PrintImage {
      rgba: Arc::new(rgba),
      jpeg: None,
      id: next_id(),
    }
  }

  /// A decoded image, at its own size even when that is too large for the
  /// GPU. One that large is printed from its file, as
  /// [`PrintImage::decode`] does.
  pub fn from_bitmap(bitmap: &dovetail_image::Bitmap) -> PrintImage {
    thread_local! {
      static MADE: RefCell<HashMap<u64, (dovetail_image::WeakBitmap, PrintImage)>> =
        RefCell::new(HashMap::new());
    }
    MADE.with_borrow_mut(|made| {
      if let Some((weak, image)) = made.get(&bitmap.id())
        && weak.is_alive()
      {
        return image.clone();
      }
      made.retain(|_, (weak, _)| weak.is_alive());
      let image = bitmap
        .file()
        .and_then(|file| PrintImage::decode(file).ok())
        .unwrap_or_else(|| PrintImage::from_rgba(bitmap.to_full_rgba()));
      made.insert(bitmap.id(), (bitmap.downgrade(), image.clone()));
      image
    })
  }

  /// An image from a PNG, JPEG or GIF file. A JPEG file is kept as it is,
  /// so a PDF holds it without decoding or compressing it again, unless it
  /// says it is to be turned when shown, which a PDF would not do.
  ///
  /// # Errors
  ///
  /// When the file cannot be decoded.
  pub fn decode(data: &[u8]) -> Result<PrintImage, dovetail_image::Error> {
    let rgba = dovetail_image::decode_rgba(data)?;
    let jpeg =
      dovetail_image::is_upright_jpeg(data).then(|| Arc::<[u8]>::from(data));
    Ok(PrintImage {
      rgba: Arc::new(rgba),
      jpeg,
      id: next_id(),
    })
  }

  /// Its pixels, straight sRGB.
  pub fn rgba(&self) -> &dovetail_image::Rgba {
    &self.rgba
  }

  /// The JPEG file it came from, if it did.
  pub fn jpeg(&self) -> Option<&[u8]> {
    self.jpeg.as_deref()
  }

  /// Its width and height in pixels.
  pub fn size(&self) -> (u32, u32) {
    (self.rgba.width(), self.rgba.height())
  }

  /// A number that tells images apart in one program.
  pub fn id(&self) -> u64 {
    self.id
  }
}

/// One drawing command.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
  /// Keeps the transform and the clip, for [`Command::Restore`].
  Save,
  /// Goes back to the transform and clip of the matching save.
  Restore,
  /// Transforms what comes after, inside the current save.
  Transform(Affine),
  /// Draws only inside `path` from now on, inside the current save.
  Clip {
    /// The area.
    path: Path,
    /// Which parts of it are inside.
    rule: FillRule,
  },
  /// Fills a path.
  Fill {
    /// The path.
    path: Path,
    /// Which parts of it are inside.
    rule: FillRule,
    /// The colour.
    color: Color,
  },
  /// Strokes a path.
  Stroke {
    /// The path.
    path: Path,
    /// The line's width and ends.
    stroke: Stroke,
    /// The colour.
    color: Color,
  },
  /// Draws shaped text.
  Glyphs(GlyphRun),
  /// Draws an image into a rectangle, stretched to fill it.
  Image {
    /// The image.
    image: PrintImage,
    /// Where, in points.
    rect: Rect,
    /// How solid it is, from 0 to 1.
    opacity: f32,
  },
  /// Makes an area a link, in a PDF. It is placed where the current
  /// transform puts it, as a rectangle round it.
  Link {
    /// The area, already transformed to the page.
    rect: Rect,
    /// Where it links to.
    url: String,
  },
}

/// One printed page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
  /// Its width and height in points.
  pub size: Size,
  /// What is drawn on it, in order.
  pub commands: Vec<Command>,
}

/// Sizes within a point of each other are the same paper: systems round
/// them.
const SAME: f32 = 1.0;

/// `paper` turned the way round that `page` goes.
fn turned(
  paper: Size,
  page: Size,
) -> Size {
  if (paper.width > paper.height) == (page.width > page.height) {
    paper
  } else {
    Size::new(paper.height, paper.width)
  }
}

impl Page {
  /// Whether the page is the size of `paper`, either way round.
  pub fn is_on(
    &self,
    paper: Size,
  ) -> bool {
    let paper = turned(paper, self.size);
    (self.size.width - paper.width).abs() <= SAME
      && (self.size.height - paper.height).abs() <= SAME
  }

  /// How much smaller the page must be to fit on `paper`, turned the way
  /// round the page goes: 1 when it fits as it is.
  pub fn scale_to_fit(
    &self,
    paper: Size,
  ) -> f32 {
    let (page, paper) = (self.size, turned(paper, self.size));
    if page.width <= paper.width + SAME && page.height <= paper.height + SAME {
      return 1.0;
    }
    (paper.width / page.width).min(paper.height / page.height)
  }

  /// The page in the middle of `paper`, turned the way round the page
  /// goes, and made smaller if it is larger than the paper. A page the
  /// size of the paper is as it was.
  pub fn fitted_to(
    self,
    paper: Size,
  ) -> Page {
    if self.is_on(paper) {
      return self;
    }
    let scale = self.scale_to_fit(paper);
    let Size { width: w, height: h } = self.size;
    let paper = turned(paper, self.size);
    let (x, y) = (
      (paper.width - w * scale) / 2.0,
      (paper.height - h * scale) / 2.0,
    );
    let mut commands = vec![
      Command::Save,
      Command::Transform(Affine([scale, 0.0, 0.0, scale, x, y])),
      // What lay outside the page was not drawn, so it still is not.
      Command::Clip {
        path: crate::canvas::rect_path(Rect::new(0.0, 0.0, w, h)),
        rule: FillRule::NonZero,
      },
    ];
    commands.extend(self.commands.into_iter().map(|c| match c {
      // A link's area is on the page, whatever the transform.
      Command::Link { rect: r, url } => Command::Link {
        rect: Rect::new(
          x + r.x * scale,
          y + r.y * scale,
          r.width * scale,
          r.height * scale,
        ),
        url,
      },
      c => c,
    }));
    commands.push(Command::Restore);
    Page { size: paper, commands }
  }

  /// The text on the page, run by run, for tests and for reading aloud.
  pub fn text(&self) -> String {
    let mut out = String::new();
    for c in &self.commands {
      if let Command::Glyphs(run) = c {
        if !out.is_empty() && !out.ends_with('\n') {
          out.push(' ');
        }
        for g in &run.glyphs {
          out.push_str(&g.text);
        }
      }
    }
    out
  }
}

/// A whole document to print or save: its title, its author and its
/// pages.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrintDocument {
  /// The title, which a PDF reader shows and a printer's queue lists.
  pub title: String,
  /// Who made it, if anyone is named.
  pub author: Option<String>,
  /// The pages.
  pub pages: Vec<Page>,
}

impl PrintDocument {
  /// The document with every page on `paper`, for a printer that prints a
  /// job on one size of paper, and which pages, from 0, were made smaller
  /// to fit it. Each page keeps the way round it goes.
  pub fn fitted_to(
    mut self,
    paper: Size,
  ) -> (PrintDocument, Vec<usize>) {
    let reduced = self.larger_than(paper);
    self.pages = self
      .pages
      .into_iter()
      .map(|p| p.fitted_to(paper))
      .collect();
    (self, reduced)
  }

  /// The pages, from 0, that do not fit on `paper` either way round.
  pub fn larger_than(
    &self,
    paper: Size,
  ) -> Vec<usize> {
    let larger = |p: &Page| p.scale_to_fit(paper) < 1.0;
    (0..self.pages.len())
      .filter(|&i| larger(&self.pages[i]))
      .collect()
  }
}
