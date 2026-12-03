//! Measuring text in points, with the system's fonts, as it is printed.
//!
//! Dovetail does not hint glyphs, so text measured in points is the same
//! at any resolution (D0034): a page laid out once is right for the
//! preview, the PDF and the printer.

use dovetail_core::Size;
use dovetail_layout::{
  FontFamily, FontWeight, LineMetrics, Measure, TextStyle,
};
use dovetail_text::{Family, Fonts};

/// Measures text for pages, as `dovetail-render`'s measure does for the
/// screen: the system's fonts, chosen by weight, italic and family.
#[derive(Debug, Clone)]
pub struct PageMeasure {
  fonts: Fonts,
}

impl Default for PageMeasure {
  fn default() -> PageMeasure {
    PageMeasure { fonts: Fonts::system() }
  }
}

impl PageMeasure {
  /// Measures with `fonts` for regular text.
  pub fn with_fonts(fonts: Fonts) -> PageMeasure {
    PageMeasure { fonts }
  }

  /// The fonts for text of `style`.
  pub fn fonts_for(
    &self,
    style: TextStyle,
  ) -> Fonts {
    let family = match style.family {
      FontFamily::SansSerif => Family::SansSerif,
      FontFamily::Serif => Family::Serif,
      FontFamily::Monospace => Family::Monospace,
    };
    if style.weight == FontWeight::REGULAR
      && !style.italic
      && family == Family::SansSerif
    {
      self.fonts.clone()
    } else {
      Fonts::system_style(style.weight.0, style.italic, family)
    }
  }
}

impl Measure for PageMeasure {
  fn metrics(
    &self,
    font: TextStyle,
  ) -> LineMetrics {
    let m = self.fonts_for(font).line_metrics(font.size);
    LineMetrics {
      baseline: m.ascent,
      height: m.line_height(),
    }
  }

  fn text(
    &self,
    text: &str,
    font: TextStyle,
  ) -> Size {
    let fonts = self.fonts_for(font);
    let line_height = fonts.line_metrics(font.size).line_height();
    let widest = text
      .split('\n')
      .map(|l| fonts.shape(l, font.size).width)
      .fold(0.0, f32::max);
    Size::new(widest, line_height * text.split('\n').count() as f32)
  }

  fn caret_x(
    &self,
    line: &str,
    font: TextStyle,
    at: usize,
  ) -> f32 {
    self.fonts_for(font).caret_x(line, font.size, at)
  }

  fn byte_at(
    &self,
    line: &str,
    font: TextStyle,
    x: f32,
  ) -> usize {
    self.fonts_for(font).byte_at(line, font.size, x)
  }

  fn selection(
    &self,
    line: &str,
    font: TextStyle,
    from: usize,
    to: usize,
  ) -> Vec<(f32, f32)> {
    self
      .fonts_for(font)
      .selection(line, font.size, from, to)
  }

  fn is_rtl(
    &self,
    line: &str,
    font: TextStyle,
  ) -> bool {
    self.fonts_for(font).shape(line, font.size).rtl
  }

  fn graphemes(
    &self,
    line: &str,
    font: TextStyle,
  ) -> Vec<(usize, f32, f32)> {
    self
      .fonts_for(font)
      .shape(line, font.size)
      .clusters
      .iter()
      .map(|c| (c.start, c.left, c.right))
      .collect()
  }
}
