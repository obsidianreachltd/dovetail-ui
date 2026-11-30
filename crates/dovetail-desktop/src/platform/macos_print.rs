//! Printing on macOS (M24 prototype, D0013), through the Objective-C
//! runtime and PDFKit: a PDF that Dovetail wrote is opened as a
//! `PDFDocument`, and printed with its own print operation, which shows
//! the system's print dialog with its preview and page setup.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_void};

type Id = *mut c_void;
type Sel = *const c_void;

/// `kPDFPrintPageScaleNone`: print at the PDF's own size.
const SCALE_NONE: isize = 0;

#[link(name = "objc")]
unsafe extern "C" {
  fn objc_getClass(name: *const c_char) -> Id;
  fn sel_registerName(name: *const c_char) -> Sel;
  fn objc_msgSend();
}

#[link(name = "PDFKit", kind = "framework")]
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

/// Shows the system's print dialog for `pdf`, and prints it if the user
/// says to. Call it on the main thread while AppKit runs. False when
/// PDFKit cannot read the PDF, or the user cancelled.
pub(crate) fn print_pdf(pdf: &[u8]) -> bool {
  // SAFETY: `+[NSData dataWithBytes:length:]` copies the bytes; the
  // document is made with alloc and initWithData:, and released;
  // `+[NSPrintInfo sharedPrintInfo]` returns the shared print settings;
  // `printOperationForPrintInfo:scalingMode:autoRotate:` takes an object,
  // an NSInteger and a BOOL and returns an autoreleased operation;
  // `runOperation` shows the dialog and returns a BOOL. Each cast matches.
  unsafe {
    let data_with: unsafe extern "C" fn(Id, Sel, *const c_void, usize) -> Id =
      msg();
    let data = data_with(
      class(c"NSData"),
      sel(c"dataWithBytes:length:"),
      pdf.as_ptr().cast(),
      pdf.len(),
    );
    let send: unsafe extern "C" fn(Id, Sel) -> Id = msg();
    let send_with: unsafe extern "C" fn(Id, Sel, Id) -> Id = msg();
    let document_class = class(c"PDFDocument");
    if document_class.is_null() || data.is_null() {
      return false;
    }
    let document = send_with(
      send(document_class, sel(c"alloc")),
      sel(c"initWithData:"),
      data,
    );
    if document.is_null() {
      return false;
    }
    let info = send(class(c"NSPrintInfo"), sel(c"sharedPrintInfo"));
    let operation_for: unsafe extern "C" fn(Id, Sel, Id, isize, i8) -> Id =
      msg();
    let operation = operation_for(
      document,
      sel(c"printOperationForPrintInfo:scalingMode:autoRotate:"),
      info,
      SCALE_NONE,
      1,
    );
    let printed = if operation.is_null() {
      false
    } else {
      let run: unsafe extern "C" fn(Id, Sel) -> i8 = msg();
      run(operation, sel(c"runOperation")) != 0
    };
    send(document, sel(c"release"));
    printed
  }
}
