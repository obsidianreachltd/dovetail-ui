//! Printing for Dovetail UI (M24, decision D0034): pages drawn as
//! vectors, saved as PDF, printed through the system's dialog, and shown
//! in a preview.
//!
//! - [`PageSetup`] is the paper, which way round it goes, and the margins,
//!   in points (a 72nd of an inch).
//! - [`PageCanvas`] draws a page: paths, rectangles, shaped text, images,
//!   icons and links. What it draws is a [`Page`], a list of commands that
//!   is written to PDF, drawn on a printer and drawn in the preview, so
//!   the three agree.
//! - [`Pages`] is what an application prints: how many pages there are
//!   for a page setup, and the drawing of each. [`ViewPages`] lays out a
//!   view made with `ui!` on pages instead.
//! - [`write_pdf`] writes pages as a PDF with its fonts embedded, so text
//!   can be selected and searched.
//! - [`Printing`] defines Print, Page Setup and Save as PDF as commands.
//!   [`PrintDialogs`] shows its questions and the dialogs Dovetail draws
//!   itself where the system has none.
//! - [`PrintPreview`] shows pages as they will print.
//! - The system's print dialog is reached through a [`Printer`] that the
//!   desktop crate installs. Tests install [`testing::TestPrinter`], and
//!   read PDFs with [`testing::PdfReader`].
//!
//! Three pages, each with a bar across the top, written as a PDF:
//!
//! ```
//! use dovetail_layout::Rect;
//! use dovetail_print::{
//!   DrawnPages, PageCanvas, PageSetup, Paper, render, write_pdf,
//! };
//! use dovetail_theme::ThemeData;
//!
//! let ink = ThemeData::light().colors.primary;
//! let pages = DrawnPages::new(
//!   |_: &PageSetup| 3,
//!   move |_: usize, setup: &PageSetup, canvas: &mut PageCanvas| {
//!     let area = setup.content();
//!     canvas.fill_rect(Rect::new(area.x, area.y, area.width, 20.0), ink);
//!   },
//! );
//! let doc = render(&pages, &PageSetup::new(Paper::A4), "Report");
//! assert_eq!(doc.pages.len(), 3);
//! assert!(write_pdf(&doc).starts_with(b"%PDF"));
//! ```

// The macros refer to the core as `::dovetail`.
extern crate dovetail_core as dovetail;

dovetail_locale::messages!(complete);

mod canvas;
mod error;
mod host;
mod measure;
mod page;
mod pages;
mod pdf;
mod preview;
mod printing;
mod setup;
mod subset;
pub mod testing;
mod views;

pub use canvas::{
  PageCanvas, circle_path, line_path, rect_path, rounded_rect_path, stroke_of,
};
pub use error::{PdfError, PrintError};
pub use host::{PrintJob, PrintOutcome, Printer, printer, set_printer};
pub use measure::PageMeasure;
pub use page::{
  Command, Glyph, GlyphRun, Page, PrintDocument, PrintFont, PrintImage,
};
pub use pages::{Decoration, DrawnPages, Pages, ViewPages, render};
pub use pdf::{PdfOptions, write_pdf, write_pdf_to, write_pdf_with};
pub use preview::draw_page;
pub use printing::{PrintQuestion, Printing, lp_printers};
pub use setup::{Margins, Orientation, POINTS_PER_INCH, PageSetup, Paper, mm};
pub use subset::{Subset, embeddable, subset, whole_file};
pub use views::{PrintDialogs, PrintPreview};
