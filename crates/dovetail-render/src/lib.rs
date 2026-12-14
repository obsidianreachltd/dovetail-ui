//! Rendering interfaces and GPU integration for Dovetail UI.
//!
//! This crate owns the GPU. It does not know about winit or any other
//! windowing library: a window is anything wgpu can draw into.
//!
//! - [`Gpu`] holds one GPU device and queue for the whole application. Every
//!   window shares it (decision D0009).
//! - [`WindowSurface`] is the part of one window that the GPU draws into.
//! - Drawing happens only when a frame is asked for (decision D0008).
//! - [`Painter`] paints laid-out boxes into a [`Canvas`] that keeps its
//!   pixels, repainting only damaged regions, and copies it to a window.
//!
//! If the GPU device is lost, [`Gpu::is_lost`] becomes true. Drop every
//! window surface, make a new GPU and new surfaces, and call
//! [`Gpu::replacing`]. Its documentation gives the steps. Painters and
//! canvases belong to one device too: make new ones.
//!
//! This paints a red box into a canvas with no window, and reads its
//! pixels back. It needs a GPU, so it is only built here, not run:
//!
//! ```no_run
//! # use dovetail_core::{BuildContext, Component};
//! # // Shows the view it is given.
//! # struct Show;
//! # impl Component for Show {
//! #   type Props = View;
//! #   fn build(view: &View, _: &mut BuildContext<'_>) -> View {
//! #     view.clone()
//! #   }
//! # }
//! use dovetail_core::{Color, Element, ElementKind, Style, Tree, View};
//! use dovetail_layout::{FixedPitch, Layout};
//! use dovetail_render::{Gpu, PaintInput, Painter};
//!
//! let red = Element::new(ElementKind::Box).style(Style {
//!   background: Color::rgb(1.0, 0.0, 0.0),
//!   ..Style::default()
//! });
//! let mut tree = Tree::new();
//! tree.mount(View::component::<Show>(red.into()));
//! let mut layout = Layout::new();
//! layout.update(&tree, 50.0, 50.0, &FixedPitch::default());
//!
//! let gpu = Gpu::headless().expect("a GPU");
//! let mut painter = Painter::new(&gpu);
//! let mut canvas = painter.canvas(&gpu, 50, 50);
//! painter.paint(&gpu, &mut canvas, &PaintInput::new(layout.boxes(), 1.0));
//!
//! let pixels = painter.read_pixels(&gpu, &canvas);
//! assert_eq!(pixels.at(25, 25), Some([255, 0, 0, 255]));
//! ```

use dovetail_layout::TextStyle;
mod block_on;
mod color;
pub mod font;
mod gpu;
mod paint;
mod surface;

pub use color::Color;
pub use gpu::{Gpu, GpuError, GpuGeneration};
pub use paint::{
  CANVAS_FORMAT, Canvas, CanvasFrame, CanvasPainter, FOCUS_RING, IMAGE_BUDGET,
  PaintInput, PaintStats, Painter, SELECTION, SELECTION_IDLE, canvas,
};
pub use surface::{FrameOutcome, PhysicalSize, WindowSurface};

/// Measures text the way the [`Painter`] draws it: with the system fonts
/// ([`dovetail_text::Fonts::system`]), or with the built-in stroke font
/// (D0012) when no font can be read.
///
/// Give it to [`dovetail_layout::Layout::update`], so text is laid out as
/// it will be drawn:
///
/// ```
/// use dovetail_layout::{Measure, TextStyle};
/// use dovetail_render::font_measure;
///
/// let measure = font_measure();
/// let font = TextStyle::from(14.0);
/// let one = measure.text("Hi", font);
/// let two = measure.text("Hi\nHi", font);
/// assert!(one.width > 0.0);
/// assert_eq!(two.width, one.width);
/// assert!(two.height > one.height);
/// ```
#[derive(Debug, Clone)]
pub struct TextMeasure {
  pub(crate) fonts: dovetail_text::Fonts,
}

impl TextMeasure {
  /// The fonts for text of this style: these fonts for regular text, and
  /// otherwise the system's fonts for the weight (M14), italic and family
  /// (M26).
  pub(crate) fn fonts_for(
    &self,
    font: TextStyle,
  ) -> dovetail_text::Fonts {
    let family = match font.family {
      dovetail_layout::FontFamily::SansSerif => {
        dovetail_text::Family::SansSerif
      },
      dovetail_layout::FontFamily::Serif => dovetail_text::Family::Serif,
      dovetail_layout::FontFamily::Monospace => {
        dovetail_text::Family::Monospace
      },
    };
    if font.weight == dovetail_layout::FontWeight::REGULAR
      && !font.italic
      && family == dovetail_text::Family::SansSerif
    {
      self.fonts.clone()
    } else {
      dovetail_text::Fonts::system_style(font.weight.0, font.italic, family)
    }
  }
}

impl dovetail_layout::Measure for TextMeasure {
  fn metrics(
    &self,
    font: TextStyle,
  ) -> dovetail_layout::LineMetrics {
    if self.fonts.is_empty() {
      return dovetail_layout::LineMetrics {
        baseline: 0.8 * font.size,
        height: font::LINE * font.size,
      };
    }
    let m = self.fonts_for(font).line_metrics(font.size);
    dovetail_layout::LineMetrics {
      baseline: m.ascent,
      height: m.line_height(),
    }
  }

  fn text(
    &self,
    text: &str,
    font: TextStyle,
  ) -> dovetail_core::Size {
    if self.fonts.is_empty() {
      let stroke = dovetail_layout::FixedPitch {
        advance: font::ADVANCE,
        line: font::LINE,
      };
      return stroke.text(text, font);
    }
    let fonts = self.fonts_for(font);
    // One line per `\n`; the widest line sets the width.
    let line_height = fonts.line_metrics(font.size).line_height();
    let widest = text
      .split('\n')
      .map(|l| fonts.shape(l, font.size).width)
      .fold(0.0, f32::max);
    dovetail_core::Size::new(
      widest,
      line_height * text.split('\n').count() as f32,
    )
  }

  fn caret_x(
    &self,
    line: &str,
    font: TextStyle,
    at: usize,
  ) -> f32 {
    if self.fonts.is_empty() {
      return self.text(&line[..at], font).width;
    }
    self.fonts_for(font).caret_x(line, font.size, at)
  }

  fn byte_at(
    &self,
    line: &str,
    font: TextStyle,
    x: f32,
  ) -> usize {
    if self.fonts.is_empty() {
      let advance = font::ADVANCE * font.size;
      let column = (x / advance).round().max(0.0) as usize;
      return line
        .char_indices()
        .nth(column)
        .map_or(line.len(), |(i, _)| i);
    }
    self.fonts_for(font).byte_at(line, font.size, x)
  }

  fn selection(
    &self,
    line: &str,
    font: TextStyle,
    from: usize,
    to: usize,
  ) -> Vec<(f32, f32)> {
    if self.fonts.is_empty() {
      let a = self.caret_x(line, font, from);
      let b = self.caret_x(line, font, to);
      return vec![(a, b)];
    }
    self
      .fonts_for(font)
      .selection(line, font.size, from, to)
  }

  fn is_rtl(
    &self,
    line: &str,
    font: TextStyle,
  ) -> bool {
    !self.fonts.is_empty() && self.fonts_for(font).shape(line, font.size).rtl
  }

  fn graphemes(
    &self,
    line: &str,
    font: TextStyle,
  ) -> Vec<(usize, f32, f32)> {
    if self.fonts.is_empty() {
      let advance = font::ADVANCE * font.size;
      return line
        .char_indices()
        .enumerate()
        .map(|(n, (i, _))| (i, n as f32 * advance, (n + 1) as f32 * advance))
        .collect();
    }
    self
      .fonts_for(font)
      .shape(line, font.size)
      .clusters
      .iter()
      .map(|c| (c.start, c.left, c.right))
      .collect()
  }
}

/// Measuring that matches what the [`Painter`] draws.
pub fn font_measure() -> TextMeasure {
  TextMeasure { fonts: dovetail_text::Fonts::system() }
}

/// wgpu itself, the exact version Dovetail uses, for canvases that draw
/// with it (M09).
pub use wgpu;
/// Facts about a GPU adapter, such as its name and backend.
pub use wgpu::AdapterInfo;
/// Traits from wgpu that a window must have to be drawn into.
pub use wgpu::DisplayAndWindowHandle;
/// How long [`Gpu::device`]'s `poll` waits, for example in measurements.
pub use wgpu::PollType;
/// The platform display connection that the GPU instance is made with.
pub use wgpu::wgt::WgpuHasDisplayHandle;
