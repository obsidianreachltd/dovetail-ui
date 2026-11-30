//! Platform pieces for `prototypes/print` (M24), whose report answers the
//! open questions in the M24 plan: drawing pages on a Windows printer with
//! GDI, and printing a PDF through PDFKit on macOS. The `unsafe` code they
//! need lives in `platform/` (D0013); this is its safe face. Linux prints
//! PDFs with `lp`, which the prototype runs itself.
//!
//! Not a lasting interface: M24's real one replaces it once D0034 is
//! decided.

use std::path::Path;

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

/// Prints `pages` on the Windows printer named `printer`, as a document
/// named `name`. With `output`, the printer writes to that file instead of
/// asking where. Windows only.
///
/// # Errors
///
/// When there is no such printer, or GDI refuses, and on other systems.
pub fn print_with_gdi(
  printer: &str,
  output: Option<&Path>,
  name: &str,
  pages: &[Vec<PageItem>],
) -> Result<Printed, String> {
  #[cfg(windows)]
  {
    crate::platform::windows_print::print(printer, output, name, pages)
  }
  #[cfg(not(windows))]
  {
    let _ = (printer, output, name, pages);
    Err("GDI is Windows'".into())
  }
}

/// Shows macOS's print dialog for a PDF and prints it. Call it on the main
/// thread while the event loop runs. macOS only: false elsewhere.
pub fn print_pdf_with_pdfkit(pdf: &[u8]) -> bool {
  #[cfg(target_os = "macos")]
  {
    crate::platform::macos_print::print_pdf(pdf)
  }
  #[cfg(not(target_os = "macos"))]
  {
    let _ = pdf;
    false
  }
}
