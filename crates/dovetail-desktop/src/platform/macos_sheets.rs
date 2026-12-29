//! Printing pages of different sizes on macOS (M24, D0056).
//!
//! macOS prints a job on one size of paper, and PDFKit either cuts off
//! what is larger or makes every page a little smaller. So pages of
//! different sizes are printed from a view, `DovetailSheets`, which places
//! each page on the paper the print dialog has now: at its own size where
//! it fits, turned if need be, and otherwise made smaller. The dialog's
//! preview draws with the same view.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_void};
use std::path::Path;

use dovetail_core::Size;
use dovetail_print::{Page, PrintDocument, write_pdf};

type Id = *mut c_void;
type Sel = *const c_void;

/// `NSPoint`, `NSSize`, `NSRect`, `NSRange` and `CGAffineTransform`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct NsPoint {
  x: f64,
  y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct NsSize {
  width: f64,
  height: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct NsRect {
  origin: NsPoint,
  size: NsSize,
}

#[repr(C)]
struct NsRange {
  location: usize,
  length: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Transform {
  a: f64,
  b: f64,
  c: f64,
  d: f64,
  tx: f64,
  ty: f64,
}

#[link(name = "objc")]
unsafe extern "C" {
  fn objc_getClass(name: *const c_char) -> Id;
  fn sel_registerName(name: *const c_char) -> Sel;
  fn objc_msgSend();
  fn class_addMethod(
    class: Id,
    name: Sel,
    imp: *const c_void,
    types: *const c_char,
  ) -> i8;
  fn objc_allocateClassPair(
    parent: Id,
    name: *const c_char,
    extra: usize,
  ) -> Id;
  fn objc_registerClassPair(class: Id);
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
  static NSPrintSaveJob: Id;
  static NSPrintJobSavingURL: Id;
  static NSPrintAllPages: Id;
  static NSPrintFirstPage: Id;
  static NSPrintLastPage: Id;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
  fn CGDataProviderCreateWithCFData(data: Id) -> Id;
  fn CGDataProviderRelease(provider: Id);
  fn CGPDFDocumentCreateWithProvider(provider: Id) -> Id;
  fn CGPDFDocumentRelease(document: Id);
  fn CGPDFDocumentGetPage(
    document: Id,
    number: usize,
  ) -> Id;
  fn CGContextSaveGState(context: Id);
  fn CGContextRestoreGState(context: Id);
  fn CGContextConcatCTM(
    context: Id,
    transform: Transform,
  );
  fn CGContextDrawPDFPage(
    context: Id,
    page: Id,
  );
}

/// What the view prints now.
struct Sheets {
  /// The `CGPDFDocument`.
  pdf: Id,
  pages: Vec<Page>,
}

thread_local! {
  static SHEETS: RefCell<Option<Sheets>> = const { RefCell::new(None) };
}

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

/// Sends a method that takes nothing and returns an object.
///
/// # Safety
///
/// `to` must be null or an object with such a method.
unsafe fn get(
  to: Id,
  name: &CStr,
) -> Id {
  // SAFETY: the caller's promise; a message to null returns null.
  unsafe {
    let send: unsafe extern "C" fn(Id, Sel) -> Id = msg();
    send(to, sel(name))
  }
}

/// The paper of the print settings `info`, as it is turned.
///
/// # Safety
///
/// `info` must be an `NSPrintInfo`.
unsafe fn paper_of(info: Id) -> NsSize {
  // SAFETY: the caller's promise. `paperSize` returns an NSSize, which
  // comes back in registers on both arm64 and x86_64.
  unsafe {
    let send: unsafe extern "C" fn(Id, Sel) -> NsSize = msg();
    send(info, sel(c"paperSize"))
  }
}

/// The print operation running now, or null.
fn operation() -> Id {
  // SAFETY: `+[NSPrintOperation currentOperation]` takes nothing and
  // returns an object or null.
  unsafe { get(class(c"NSPrintOperation"), c"currentOperation") }
}

/// Puts `page` in the middle of `paper`, both with y up: at its own size
/// where it fits, and otherwise smaller; turned a quarter when it goes the
/// other way round.
fn place(
  page: &Page,
  paper: NsSize,
) -> Transform {
  let (w, h) = (f64::from(page.size.width), f64::from(page.size.height));
  let s = f64::from(
    page.scale_to_fit(Size::new(paper.width as f32, paper.height as f32)),
  );
  if (w > h) == (paper.width > paper.height) {
    Transform {
      a: s,
      b: 0.0,
      c: 0.0,
      d: s,
      tx: (paper.width - w * s) / 2.0,
      ty: (paper.height - h * s) / 2.0,
    }
  } else {
    Transform {
      a: 0.0,
      b: s,
      c: -s,
      d: 0.0,
      tx: (paper.width + h * s) / 2.0,
      ty: (paper.height - w * s) / 2.0,
    }
  }
}

/// `-knowsPageRange:`: every page, from 1.
extern "C" fn knows_page_range(
  _this: Id,
  _sel: Sel,
  range: *mut NsRange,
) -> i8 {
  let length = SHEETS.with_borrow(|s| s.as_ref().map_or(0, |s| s.pages.len()));
  if range.is_null() {
    return 0;
  }
  // SAFETY: AppKit gives a range to fill in, checked for null above.
  unsafe { range.write(NsRange { location: 1, length }) };
  1
}

/// `-rectForPage:`: the whole paper, for any page. Which one is drawn
/// comes from the operation.
extern "C" fn rect_for_page(
  _this: Id,
  _sel: Sel,
  _page: isize,
) -> NsRect {
  // SAFETY: the operation, while one runs, has an NSPrintInfo.
  let size = unsafe {
    let info = get(operation(), c"printInfo");
    if info.is_null() {
      return NsRect::default();
    }
    paper_of(info)
  };
  NsRect { origin: NsPoint::default(), size }
}

/// `-locationOfPrintRect:`: the paper's own corner, not its margins'.
extern "C" fn location_of_print_rect(
  _this: Id,
  _sel: Sel,
  _rect: NsRect,
) -> NsPoint {
  NsPoint::default()
}

/// `-drawRect:`: the page the operation is on.
extern "C" fn draw_rect(
  _this: Id,
  _sel: Sel,
  _dirty: NsRect,
) {
  let operation = operation();
  if operation.is_null() {
    return;
  }
  // SAFETY: the running operation has an NSPrintInfo, and `currentPage`
  // returns an NSInteger. `+[NSGraphicsContext currentContext]` and its
  // `CGContext` are live while a view draws; the state saved is restored.
  // The document lives in SHEETS while the operation runs, and a page that
  // is not there is null, which is not drawn.
  unsafe {
    let info = get(operation, c"printInfo");
    let context = get(
      get(class(c"NSGraphicsContext"), c"currentContext"),
      c"CGContext",
    );
    if info.is_null() || context.is_null() {
      return;
    }
    let number: unsafe extern "C" fn(Id, Sel) -> isize = msg();
    let n = number(operation, sel(c"currentPage")).max(1) as usize;
    let paper = paper_of(info);
    SHEETS.with_borrow(|sheets| {
      let Some(sheets) = sheets else {
        return;
      };
      let Some(page) = sheets.pages.get(n - 1) else {
        return;
      };
      let drawn = CGPDFDocumentGetPage(sheets.pdf, n);
      if drawn.is_null() {
        return;
      }
      CGContextSaveGState(context);
      CGContextConcatCTM(context, place(page, paper));
      CGContextDrawPDFPage(context, drawn);
      CGContextRestoreGState(context);
    });
  }
}

/// The view's class, made the first time.
fn sheets_class() -> Id {
  let made = class(c"DovetailSheets");
  if !made.is_null() {
    return made;
  }
  // SAFETY: a new class with a name of its own, under NSView. Each method
  // has the type string of the NSView method it stands in for, which its
  // function matches, and the class is registered before it is used.
  unsafe {
    let class =
      objc_allocateClassPair(class(c"NSView"), c"DovetailSheets".as_ptr(), 0);
    if class.is_null() {
      return class;
    }
    let methods: [(&CStr, *const c_void, &CStr); 4] = [
      (
        c"knowsPageRange:",
        knows_page_range as *const c_void,
        c"c@:^{_NSRange=QQ}",
      ),
      (
        c"rectForPage:",
        rect_for_page as *const c_void,
        c"{CGRect={CGPoint=dd}{CGSize=dd}}@:q",
      ),
      (
        c"locationOfPrintRect:",
        location_of_print_rect as *const c_void,
        c"{CGPoint=dd}@:{CGRect={CGPoint=dd}{CGSize=dd}}",
      ),
      (
        c"drawRect:",
        draw_rect as *const c_void,
        c"v@:{CGRect={CGPoint=dd}{CGSize=dd}}",
      ),
    ];
    for (name, function, types) in methods {
      class_addMethod(class, sel(name), function, types.as_ptr());
    }
    objc_registerClassPair(class);
    class
  }
}

/// The first and last page chosen in the settings `info`, from 1, for a
/// document of `count`.
///
/// # Safety
///
/// `info` must be an `NSPrintInfo`.
unsafe fn range_of(
  info: Id,
  count: usize,
) -> (usize, usize) {
  // SAFETY: the caller's promise. The keys are AppKit's constants, and
  // their values NSNumbers or missing; a message to null gives 0.
  unsafe {
    let settings = get(info, c"dictionary");
    let value: unsafe extern "C" fn(Id, Sel, Id) -> Id = msg();
    let number: unsafe extern "C" fn(Id, Sel) -> isize = msg();
    let read = |key: Id| {
      let v = value(settings, sel(c"objectForKey:"), key);
      (!v.is_null()).then(|| number(v, sel(c"integerValue")))
    };
    if read(NSPrintAllPages).unwrap_or(1) != 0 {
      return (1, count);
    }
    let page = |key: Id, or: usize| read(key).map_or(or, |n| n.max(1) as usize);
    (
      page(NSPrintFirstPage, 1),
      page(NSPrintLastPage, count).min(count),
    )
  }
}

/// Prints `doc`, whose pages may have different sizes, with the shared
/// print settings. Shows the system's print dialog, or, with `file`, shows
/// nothing and has the system save the job there as a PDF. Call it on the
/// main thread.
///
/// Gives how many pages were printed, and which, from 0, were made smaller
/// to fit the paper. `None` when the user cancelled, or it cannot print.
pub(crate) fn print_sheets(
  doc: &PrintDocument,
  file: Option<&Path>,
) -> Option<(usize, Vec<usize>)> {
  // A path that cannot be used must not end up at the printer.
  let url = match file {
    Some(f) => Some(file_url(f)?),
    None => None,
  };
  let bytes = write_pdf(doc);
  // The PDF's own limit for a page, so any paper is inside the view.
  let frame = NsRect {
    origin: NsPoint::default(),
    size: NsSize { width: 14400.0, height: 14400.0 },
  };
  // SAFETY: `+dataWithBytes:length:` copies the bytes, and an NSData is a
  // CFData. The provider and the document are released once each, the
  // document after the operation that draws it has ended. The view and the
  // settings are made with alloc/init and copy, and released; the
  // operation is autoreleased. Each cast matches its method: `initWithFrame:`
  // takes an NSRect, `printOperationWithView:printInfo:` two objects,
  // the setters an object, a CGFloat or a BOOL, and `runOperation` returns
  // a BOOL.
  unsafe {
    let view_class = sheets_class();
    let shared = get(class(c"NSPrintInfo"), c"sharedPrintInfo");
    if view_class.is_null() || shared.is_null() {
      return None;
    }
    let data_with: unsafe extern "C" fn(Id, Sel, *const c_void, usize) -> Id =
      msg();
    let data = data_with(
      class(c"NSData"),
      sel(c"dataWithBytes:length:"),
      bytes.as_ptr().cast(),
      bytes.len(),
    );
    if data.is_null() {
      return None;
    }
    let provider = CGDataProviderCreateWithCFData(data);
    let pdf = CGPDFDocumentCreateWithProvider(provider);
    CGDataProviderRelease(provider);
    if pdf.is_null() {
      return None;
    }
    SHEETS.set(Some(Sheets { pdf, pages: doc.pages.clone() }));

    let info = get(shared, c"copy");
    let set_float: unsafe extern "C" fn(Id, Sel, f64) = msg();
    // The pages keep their own margins.
    for margin in [
      c"setTopMargin:",
      c"setBottomMargin:",
      c"setLeftMargin:",
      c"setRightMargin:",
    ] {
      set_float(info, sel(margin), 0.0);
    }
    let set_id: unsafe extern "C" fn(Id, Sel, Id) = msg();
    if let Some(url) = url {
      set_id(info, sel(c"setJobDisposition:"), NSPrintSaveJob);
      let put: unsafe extern "C" fn(Id, Sel, Id, Id) = msg();
      put(
        get(info, c"dictionary"),
        sel(c"setObject:forKey:"),
        url,
        NSPrintJobSavingURL,
      );
    }
    let with_frame: unsafe extern "C" fn(Id, Sel, NsRect) -> Id = msg();
    let view =
      with_frame(get(view_class, c"alloc"), sel(c"initWithFrame:"), frame);
    let operation_with: unsafe extern "C" fn(Id, Sel, Id, Id) -> Id = msg();
    let operation = operation_with(
      class(c"NSPrintOperation"),
      sel(c"printOperationWithView:printInfo:"),
      view,
      info,
    );
    let mut printed = None;
    if !operation.is_null() {
      set_id(operation, sel(c"setJobTitle:"), string(&doc.title));
      if url.is_some() {
        let set_bool: unsafe extern "C" fn(Id, Sel, i8) = msg();
        set_bool(operation, sel(c"setShowsPrintPanel:"), 0);
        set_bool(operation, sel(c"setShowsProgressPanel:"), 0);
      }
      let run: unsafe extern "C" fn(Id, Sel) -> i8 = msg();
      if run(operation, sel(c"runOperation")) != 0 {
        // The settings as the dialog left them.
        let chosen = get(operation, c"printInfo");
        let paper = paper_of(chosen);
        let (first, last) = range_of(chosen, doc.pages.len());
        let mut reduced =
          doc.larger_than(Size::new(paper.width as f32, paper.height as f32));
        reduced.retain(|i| (first..=last).contains(&(i + 1)));
        printed = Some(((last + 1).saturating_sub(first), reduced));
      }
    }
    get(view, c"release");
    get(info, c"release");
    SHEETS.set(None);
    CGPDFDocumentRelease(pdf);
    printed
  }
}

/// An autoreleased `NSString`.
fn string(text: &str) -> Id {
  // SAFETY: the text without its zeros is a valid C string in UTF-8, which
  // `+stringWithUTF8String:` copies.
  unsafe {
    let text = std::ffi::CString::new(text.replace('\0', ""))
      .expect("the zeros are taken out");
    let send: unsafe extern "C" fn(Id, Sel, *const c_char) -> Id = msg();
    send(
      class(c"NSString"),
      sel(c"stringWithUTF8String:"),
      text.as_ptr(),
    )
  }
}

/// An autoreleased `NSURL` for a file, or `None` when its path is not
/// Unicode.
fn file_url(path: &Path) -> Option<Id> {
  let path = string(path.to_str()?);
  // SAFETY: `+fileURLWithPath:` takes an NSString and returns an NSURL.
  let url = unsafe {
    let send: unsafe extern "C" fn(Id, Sel, Id) -> Id = msg();
    send(class(c"NSURL"), sel(c"fileURLWithPath:"), path)
  };
  (!url.is_null()).then_some(url)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn page(
    width: f32,
    height: f32,
  ) -> Page {
    Page {
      size: Size::new(width, height),
      commands: Vec::new(),
    }
  }

  /// Where a point of the page, from its bottom-left, is on the paper.
  fn at(
    t: Transform,
    x: f64,
    y: f64,
  ) -> (f64, f64) {
    (t.a * x + t.c * y + t.tx, t.b * x + t.d * y + t.ty)
  }

  #[test]
  fn pages_are_placed_turned_and_made_smaller() {
    let paper = NsSize { width: 600.0, height: 800.0 };
    // The paper's own size, and a smaller page in the middle.
    let same = place(&page(600.0, 800.0), paper);
    assert_eq!(at(same, 0.0, 0.0), (0.0, 0.0));
    let small = place(&page(300.0, 400.0), paper);
    assert_eq!(at(small, 0.0, 0.0), (150.0, 200.0));
    assert_eq!(at(small, 300.0, 400.0), (450.0, 600.0));
    // Twice as large, and on its side: half the size, turned a quarter.
    let large = place(&page(1600.0, 1200.0), paper);
    assert_eq!(at(large, 0.0, 0.0), (600.0, 0.0));
    assert_eq!(at(large, 1600.0, 1200.0), (0.0, 800.0));
  }
}
