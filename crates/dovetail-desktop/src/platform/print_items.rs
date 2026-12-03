//! What `prototypes/print` draws on a Windows printer (M24): the pages as
//! paths and glyphs. Safe code, kept here beside the GDI code that draws
//! it, for the `prototypes` feature only.

/// One part of a path, in points from the page's top-left corner, with y
/// down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathPart {
  /// Starts a figure here.
  Move((f32, f32)),
  /// A straight line to here.
  Line((f32, f32)),
  /// A cubic curve with two control points, to the third point.
  Cubic((f32, f32), (f32, f32), (f32, f32)),
  /// Closes the figure.
  Close,
}

/// One thing drawn on a printed page.
#[derive(Clone, Debug, PartialEq)]
pub enum PageItem {
  /// A path filled with a colour, winding round non-zero.
  Fill {
    /// The path.
    path: Vec<PathPart>,
    /// Red, green and blue.
    rgb: [u8; 3],
  },
  /// A path stroked with a line `width` points wide.
  Stroke {
    /// The path.
    path: Vec<PathPart>,
    /// The line's width in points.
    width: f32,
    /// Red, green and blue.
    rgb: [u8; 3],
  },
  /// Glyphs of a font chosen by name, each a glyph index and its pen
  /// position in points from `origin`, along the baseline.
  Glyphs {
    /// The font's family name, for the system to find.
    face: String,
    /// The size in points.
    size: f32,
    /// The baseline's start, in points.
    origin: (f32, f32),
    /// Each glyph and its pen position.
    glyphs: Vec<(u16, f32)>,
    /// Red, green and blue.
    rgb: [u8; 3],
  },
}

/// What a printer said about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Printed {
  /// Its pixels an inch, across and down.
  pub dpi: (i32, i32),
  /// Where its printable area starts, in its pixels from the paper's
  /// corner.
  pub offset: (i32, i32),
  /// The printable area's size, in its pixels.
  pub printable: (i32, i32),
}
