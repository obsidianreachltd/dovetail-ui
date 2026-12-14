//! Page setup: the paper, which way round it goes, and the margins, all in
//! points (a 72nd of an inch).

use dovetail_core::Size;
use dovetail_layout::Rect;
use dovetail_locale::{NumberFormat, format_locale, tr, uses_inches};

/// Points in an inch.
pub const POINTS_PER_INCH: f32 = 72.0;

/// `mm` millimetres in points.
pub fn mm(mm: f32) -> f32 {
  mm * POINTS_PER_INCH / 25.4
}

/// A size of paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paper {
  /// ISO A3, 297 × 420 mm.
  A3,
  /// ISO A4, 210 × 297 mm.
  A4,
  /// ISO A5, 148 × 210 mm.
  A5,
  /// US Letter, 8.5 × 11 inches.
  Letter,
  /// US Legal, 8.5 × 14 inches.
  Legal,
  /// US Tabloid, 11 × 17 inches.
  Tabloid,
  /// Any other size, in points, upright.
  Custom {
    /// The width in points.
    width: f32,
    /// The height in points.
    height: f32,
  },
}

impl Paper {
  /// The named sizes, for a list to choose from.
  pub const NAMED: [Paper; 6] = [
    Paper::A4,
    Paper::Letter,
    Paper::A3,
    Paper::A5,
    Paper::Legal,
    Paper::Tabloid,
  ];

  /// Its width and height in points, upright.
  pub fn size(self) -> Size {
    match self {
      Paper::A3 => Size::new(mm(297.0), mm(420.0)),
      Paper::A4 => Size::new(mm(210.0), mm(297.0)),
      Paper::A5 => Size::new(mm(148.0), mm(210.0)),
      Paper::Letter => Size::new(612.0, 792.0),
      Paper::Legal => Size::new(612.0, 1008.0),
      Paper::Tabloid => Size::new(792.0, 1224.0),
      Paper::Custom { width, height } => Size::new(width, height),
    }
  }

  /// Its name, such as "A4". A custom size is measured in millimetres,
  /// or in inches where the locale of the component that is building
  /// measures paper in them (M22), and written in its way. Standard names
  /// stay as they are in every language, as the systems' print dialogs
  /// show them: see `messages/en.ftl`.
  pub fn name(self) -> String {
    match self {
      Paper::A3 => "A3".into(),
      Paper::A4 => "A4".into(),
      Paper::A5 => "A5".into(),
      Paper::Letter => "Letter".into(),
      Paper::Legal => "Legal".into(),
      Paper::Tabloid => "Tabloid".into(),
      Paper::Custom { width, height } => {
        let locale = format_locale();
        let numbers = NumberFormat::new(locale);
        let (w, h) = (f64::from(width), f64::from(height));
        if uses_inches(locale) {
          let inches = |p: f64| numbers.decimal(p / 72.0, 2);
          tr!("paper-custom-in", width = inches(w), height = inches(h))
        } else {
          let mm = |p: f64| numbers.fixed(p * 25.4 / 72.0, 0);
          tr!("paper-custom-mm", width = mm(w), height = mm(h))
        }
      },
    }
  }

  /// The named size within a point of `width` × `height`, either way
  /// round, or a custom size.
  pub fn from_size(
    width: f32,
    height: f32,
  ) -> Paper {
    let (w, h) = (width.min(height), width.max(height));
    Paper::NAMED
      .into_iter()
      .find(|p| {
        let Size { width: pw, height: ph } = p.size();
        (pw - w).abs() <= 1.0 && (ph - h).abs() <= 1.0
      })
      .unwrap_or(Paper::Custom { width: w, height: h })
  }
}

/// Which way round the paper goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Orientation {
  /// Taller than wide.
  #[default]
  Portrait,
  /// Wider than tall.
  Landscape,
}

/// The space left empty round a page's content, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Margins {
  /// Above.
  pub top: f32,
  /// On the right.
  pub right: f32,
  /// Below.
  pub bottom: f32,
  /// On the left.
  pub left: f32,
}

impl Margins {
  /// The same margin on every side.
  pub fn all(points: f32) -> Margins {
    Margins {
      top: points,
      right: points,
      bottom: points,
      left: points,
    }
  }
}

impl Default for Margins {
  /// Half an inch on every side, which every printer can print inside.
  fn default() -> Margins {
    Margins::all(36.0)
  }
}

/// How pages are laid out: the paper, which way round, and the margins.
///
/// A4 on its side, with margins of 10 mm:
///
/// ```
/// use dovetail_print::{Margins, Orientation, PageSetup, Paper, mm};
///
/// let setup = PageSetup::new(Paper::A4)
///   .orientation(Orientation::Landscape)
///   .margins(Margins::all(mm(10.0)));
/// assert_eq!(setup.size().width, mm(297.0));
/// assert_eq!(setup.content().x, mm(10.0));
/// assert!((setup.content().width - mm(277.0)).abs() < 0.01);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PageSetup {
  /// The paper.
  pub paper: Paper,
  /// Which way round it goes.
  pub orientation: Orientation,
  /// The margins.
  pub margins: Margins,
}

impl Default for Paper {
  /// A4, the paper most of the world uses. The system's print dialog
  /// gives the user's own.
  fn default() -> Paper {
    Paper::A4
  }
}

impl PageSetup {
  /// A setup for `paper` upright, with the default margins.
  pub fn new(paper: Paper) -> PageSetup {
    PageSetup { paper, ..PageSetup::default() }
  }

  /// The same, turned to `orientation`.
  pub fn orientation(
    mut self,
    orientation: Orientation,
  ) -> PageSetup {
    self.orientation = orientation;
    self
  }

  /// The same, with `margins`.
  pub fn margins(
    mut self,
    margins: Margins,
  ) -> PageSetup {
    self.margins = margins;
    self
  }

  /// The page's width and height in points, turned as it is printed.
  pub fn size(&self) -> Size {
    let Size { width: w, height: h } = self.paper.size();
    match self.orientation {
      Orientation::Portrait => Size::new(w, h),
      Orientation::Landscape => Size::new(h, w),
    }
  }

  /// The area inside the margins, in points from the page's top-left
  /// corner. Never less than one point each way.
  pub fn content(&self) -> Rect {
    let Size { width: w, height: h } = self.size();
    let m = self.margins;
    Rect::new(
      m.left,
      m.top,
      (w - m.left - m.right).max(1.0),
      (h - m.top - m.bottom).max(1.0),
    )
  }
}

impl std::fmt::Display for Paper {
  /// Its name, as [`Paper::name`].
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.write_str(&self.name())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn custom_sizes_are_measured_as_the_locale_measures_paper() {
    let paper = Paper::Custom { width: 300.0, height: 450.0 };
    let name = |tag: &str| {
      let locale = dovetail_core::Locale::parse(tag).unwrap();
      dovetail_core::set_system_settings(dovetail_core::SystemSettings {
        format_locale: locale,
        ..dovetail_core::SystemSettings::default()
      });
      paper.name()
    };
    assert_eq!(name("en-US"), "4.17 × 6.25 in");
    assert_eq!(name("en-CA"), "4.17 × 6.25 in");
    assert_eq!(name("en-GB"), "106 × 159 mm");
    assert_eq!(name("de"), "106 × 159 mm");
    assert_eq!(name("fa-IR"), "۱۰۶ × ۱۵۹ mm");
  }

  #[test]
  fn sizes_turn_and_are_found_again() {
    let a4 = PageSetup::new(Paper::A4);
    let (w, h): (f32, f32) = (a4.size()).into();
    assert!((w - 595.28).abs() < 0.01 && (h - 841.89).abs() < 0.01);
    assert_eq!(a4.orientation(Orientation::Landscape).size(), (h, w).into());
    assert_eq!(Paper::from_size(842.0, 595.0), Paper::A4);
    assert_eq!(Paper::from_size(612.0, 792.0), Paper::Letter);
    assert_eq!(
      Paper::from_size(100.0, 50.0),
      Paper::Custom { width: 50.0, height: 100.0 }
    );
    let c = a4.margins(Margins::all(72.0)).content();
    assert_eq!((c.x, c.y), (72.0, 72.0));
    assert!((c.width - (w - 144.0)).abs() < 1e-3);
  }
}
