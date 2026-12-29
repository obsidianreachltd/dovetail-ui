//! Printing on macOS (M24, D0034): the pages written to PDF, opened with
//! PDFKit and printed with its print operation, which shows the system's
//! dialog with its preview; and page setup with `NSPageLayout`, through the
//! shared `NSPrintInfo`.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_void};

use dovetail_core::Callback;
use dovetail_print::{
  Margins, Orientation, PageSetup, Paper, PrintDocument, PrintJob,
  PrintOutcome, Printer, write_pdf,
};

type Id = *mut c_void;
type Sel = *const c_void;

/// `NSSize`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Size {
  width: f64,
  height: f64,
}

/// `NSModalResponseOK`.
const MODAL_OK: isize = 1;

#[link(name = "objc")]
unsafe extern "C" {
  fn objc_getClass(name: *const c_char) -> Id;
  fn sel_registerName(name: *const c_char) -> Sel;
  fn objc_msgSend();
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

fn class(name: &CStr) -> Id {
  // SAFETY: the name is a valid C string; an unknown class gives null.
  unsafe { objc_getClass(name.as_ptr()) }
}

fn sel(name: &CStr) -> Sel {
  // SAFETY: the name is a valid C string; selectors live for the process.
  unsafe { sel_registerName(name.as_ptr()) }
}

/// Casts `objc_msgSend` to a method's signature.
///
/// # Safety
///
/// `F` must be the signature of the method it sends.
unsafe fn msg<F: Copy>() -> F {
  // SAFETY: the caller's promise; F is a function pointer.
  unsafe { std::mem::transmute_copy(&(objc_msgSend as unsafe extern "C" fn())) }
}

/// The shared print settings.
fn shared_info() -> Id {
  // SAFETY: `+[NSPrintInfo sharedPrintInfo]` takes nothing and returns an
  // object.
  unsafe {
    let send: unsafe extern "C" fn(Id, Sel) -> Id = msg();
    send(class(c"NSPrintInfo"), sel(c"sharedPrintInfo"))
  }
}

/// Puts `setup` in the print settings `info`.
///
/// # Safety
///
/// `info` must be an `NSPrintInfo`.
unsafe fn set_info(
  info: Id,
  setup: &PageSetup,
) {
  let dovetail_core::Size { width: w, height: h } = setup.paper.size();
  // SAFETY: the caller's promise. `setPaperSize:` takes an NSSize,
  // `setOrientation:` an NSInteger, and the margin setters a CGFloat; the
  // casts match.
  unsafe {
    let set_size: unsafe extern "C" fn(Id, Sel, Size) = msg();
    set_size(
      info,
      sel(c"setPaperSize:"),
      Size {
        width: f64::from(w),
        height: f64::from(h),
      },
    );
    let set_int: unsafe extern "C" fn(Id, Sel, isize) = msg();
    set_int(
      info,
      sel(c"setOrientation:"),
      isize::from(setup.orientation == Orientation::Landscape),
    );
    let set_float: unsafe extern "C" fn(Id, Sel, f64) = msg();
    let m = setup.margins;
    set_float(info, sel(c"setTopMargin:"), f64::from(m.top));
    set_float(info, sel(c"setBottomMargin:"), f64::from(m.bottom));
    set_float(info, sel(c"setLeftMargin:"), f64::from(m.left));
    set_float(info, sel(c"setRightMargin:"), f64::from(m.right));
  }
}

/// The page setup in the print settings `info`.
///
/// # Safety
///
/// `info` must be an `NSPrintInfo`.
unsafe fn read_info(info: Id) -> PageSetup {
  // SAFETY: the caller's promise. `paperSize` returns an NSSize, which
  // comes back in registers on both arm64 and x86_64; `orientation` an
  // NSInteger; the margins CGFloats.
  unsafe {
    let get_size: unsafe extern "C" fn(Id, Sel) -> Size = msg();
    let size = get_size(info, sel(c"paperSize"));
    let get_int: unsafe extern "C" fn(Id, Sel) -> isize = msg();
    let landscape = get_int(info, sel(c"orientation")) == 1;
    let get_float: unsafe extern "C" fn(Id, Sel) -> f64 = msg();
    let margin = |name: &CStr| get_float(info, sel(name)) as f32;
    PageSetup {
      paper: Paper::from_size(size.width as f32, size.height as f32),
      orientation: if landscape {
        Orientation::Landscape
      } else {
        Orientation::Portrait
      },
      margins: Margins {
        top: margin(c"topMargin"),
        right: margin(c"rightMargin"),
        bottom: margin(c"bottomMargin"),
        left: margin(c"leftMargin"),
      },
    }
  }
}

/// The system's print dialog, through PDFKit, and page setup.
pub(crate) struct MacPrinter;

/// Prints `doc` without the dialog, on paper the size of its first page.
/// The system saves the job as a PDF in `output`. For checks by hand and
/// tests, on the main thread.
pub(crate) fn print_to_file(
  output: &std::path::Path,
  doc: &PrintDocument,
) -> Result<PrintOutcome, String> {
  let info = shared_info();
  let Some(first) = doc.pages.first() else {
    return Err("There are no pages to print.".into());
  };
  if !info.is_null() {
    let dovetail_core::Size { width: w, height: h } = first.size;
    let setup = PageSetup::new(Paper::from_size(w, h)).orientation(if w > h {
      Orientation::Landscape
    } else {
      Orientation::Portrait
    });
    // SAFETY: the shared settings are an NSPrintInfo.
    unsafe { set_info(info, &setup) };
  }
  super::macos_sheets::print_sheets(doc, Some(output))
    .map(|(pages, reduced)| PrintOutcome::printed(pages, reduced))
    .ok_or_else(|| "macOS could not print the pages.".into())
}

impl Printer for MacPrinter {
  fn page_setup(
    &self,
    setup: PageSetup,
    done: Callback<Option<PageSetup>>,
  ) -> bool {
    let info = shared_info();
    let layout_class = class(c"NSPageLayout");
    if info.is_null() || layout_class.is_null() {
      return false;
    }
    // SAFETY: `+[NSPageLayout pageLayout]` returns an autoreleased panel;
    // `runModalWithPrintInfo:` takes the shared settings and returns an
    // NSInteger. Both run on the main thread, where the UI thread is.
    let chosen = unsafe {
      set_info(info, &setup);
      let send: unsafe extern "C" fn(Id, Sel) -> Id = msg();
      let layout = send(layout_class, sel(c"pageLayout"));
      if layout.is_null() {
        return false;
      }
      let run: unsafe extern "C" fn(Id, Sel, Id) -> isize = msg();
      run(layout, sel(c"runModalWithPrintInfo:"), info) == MODAL_OK
    };
    // SAFETY: the shared settings are an NSPrintInfo.
    done.call(chosen.then(|| unsafe { read_info(info) }));
    true
  }

  fn print(
    &self,
    job: PrintJob,
    done: Callback<PrintOutcome>,
  ) -> bool {
    let info = shared_info();
    if !info.is_null() {
      // SAFETY: the shared settings are an NSPrintInfo.
      unsafe { set_info(info, &job.setup) };
    }
    let doc = job.document(&job.setup);
    // PDFKit prints pages the size of the paper as they are. Pages of
    // other sizes are placed on it one by one.
    let paper = job.setup.size();
    if doc.pages.iter().any(|p| !p.is_on(paper)) {
      done.call(match super::macos_sheets::print_sheets(&doc, None) {
        Some((pages, reduced)) => PrintOutcome::printed(pages, reduced),
        None => PrintOutcome::Cancelled,
      });
      return true;
    }
    let pdf = write_pdf(&doc);
    let printed = super::macos_print::print_pdf(&pdf);
    done.call(if printed {
      PrintOutcome::Printed(doc.pages.len())
    } else {
      PrintOutcome::Cancelled
    });
    true
  }
}
