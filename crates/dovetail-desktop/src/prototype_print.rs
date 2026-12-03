//! Platform pieces for `prototypes/print` (M24), whose report answers the
//! open questions in the M24 plan: drawing pages on a Windows printer with
//! GDI, and printing a PDF through PDFKit on macOS. The `unsafe` code they
//! need lives in `platform/` (D0013); this is its safe face. Linux prints
//! PDFs with `lp`, which the prototype runs itself.
//!
//! Not a lasting interface: M24's real one replaces it once D0034 is
//! decided.

use std::path::Path;

pub use crate::platform::print_items::{PageItem, PathPart, Printed};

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
