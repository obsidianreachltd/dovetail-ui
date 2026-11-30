//! Printing on Windows (M24 prototype, D0013), through GDI in `gdi32.dll`:
//! a printer's device context, each page drawn into it with paths, fills,
//! strokes and text, and the document sent to the printer, or to a file
//! when the printer writes one, as "Microsoft Print to PDF" does.
//!
//! Text is drawn as glyph indices with `ExtTextOutW`, in a font GDI picks
//! by name. The caller can instead give glyphs as outlines, as paths.
#![allow(unsafe_code)]

use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

use crate::prototype_print::{PageItem, PathPart, Printed};

type Handle = *mut c_void;

/// `DOCINFOW`.
#[repr(C)]
struct DocInfo {
  size: i32,
  name: *const u16,
  output: *const u16,
  data_type: *const u16,
  flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
  x: i32,
  y: i32,
}

const LOGPIXELSX: i32 = 88;
const LOGPIXELSY: i32 = 90;
const PHYSICALOFFSETX: i32 = 112;
const PHYSICALOFFSETY: i32 = 113;
const HORZRES: i32 = 8;
const VERTRES: i32 = 10;
const WINDING: i32 = 2;
const TA_BASELINE: u32 = 24;
const TRANSPARENT: i32 = 1;
const ETO_GLYPH_INDEX: u32 = 0x0010;
const DEFAULT_CHARSET: u32 = 1;
const OUT_TT_ONLY_PRECIS: u32 = 7;
const PS_SOLID: i32 = 0;
const NULL_PEN: i32 = 8;

#[link(name = "gdi32")]
unsafe extern "system" {
  fn CreateDCW(
    driver: *const u16,
    device: *const u16,
    port: *const u16,
    mode: *const c_void,
  ) -> Handle;
  fn DeleteDC(dc: Handle) -> i32;
  fn GetDeviceCaps(
    dc: Handle,
    index: i32,
  ) -> i32;
  fn StartDocW(
    dc: Handle,
    info: *const DocInfo,
  ) -> i32;
  fn EndDoc(dc: Handle) -> i32;
  fn AbortDoc(dc: Handle) -> i32;
  fn StartPage(dc: Handle) -> i32;
  fn EndPage(dc: Handle) -> i32;
  fn BeginPath(dc: Handle) -> i32;
  fn EndPath(dc: Handle) -> i32;
  fn FillPath(dc: Handle) -> i32;
  fn StrokePath(dc: Handle) -> i32;
  fn CloseFigure(dc: Handle) -> i32;
  fn MoveToEx(
    dc: Handle,
    x: i32,
    y: i32,
    old: *mut Point,
  ) -> i32;
  fn LineTo(
    dc: Handle,
    x: i32,
    y: i32,
  ) -> i32;
  fn PolyBezierTo(
    dc: Handle,
    points: *const Point,
    count: u32,
  ) -> i32;
  fn SetPolyFillMode(
    dc: Handle,
    mode: i32,
  ) -> i32;
  fn CreateSolidBrush(colour: u32) -> Handle;
  fn CreatePen(
    style: i32,
    width: i32,
    colour: u32,
  ) -> Handle;
  fn GetStockObject(which: i32) -> Handle;
  fn SelectObject(
    dc: Handle,
    object: Handle,
  ) -> Handle;
  fn DeleteObject(object: Handle) -> i32;
  fn CreateFontW(
    height: i32,
    width: i32,
    escapement: i32,
    orientation: i32,
    weight: i32,
    italic: u32,
    underline: u32,
    strike_out: u32,
    charset: u32,
    out_precision: u32,
    clip_precision: u32,
    quality: u32,
    pitch_and_family: u32,
    face: *const u16,
  ) -> Handle;
  fn SetTextAlign(
    dc: Handle,
    align: u32,
  ) -> u32;
  fn SetTextColor(
    dc: Handle,
    colour: u32,
  ) -> u32;
  fn SetBkMode(
    dc: Handle,
    mode: i32,
  ) -> i32;
  fn ExtTextOutW(
    dc: Handle,
    x: i32,
    y: i32,
    options: u32,
    rect: *const c_void,
    text: *const u16,
    count: u32,
    dx: *const i32,
  ) -> i32;
}

fn wide(text: &OsStr) -> Vec<u16> {
  text.encode_wide().chain([0]).collect()
}

/// A COLORREF from red, green and blue.
fn colour(rgb: [u8; 3]) -> u32 {
  u32::from(rgb[0]) | (u32::from(rgb[1]) << 8) | (u32::from(rgb[2]) << 16)
}

/// Turns points on the page into the printer's pixels.
struct Device {
  dc: Handle,
  scale: (f32, f32),
  offset: (f32, f32),
}

impl Device {
  fn at(
    &self,
    (x, y): (f32, f32),
  ) -> Point {
    Point {
      x: (x * self.scale.0 - self.offset.0).round() as i32,
      y: (y * self.scale.1 - self.offset.1).round() as i32,
    }
  }

  /// Adds a path to the device context's current path.
  ///
  /// # Safety
  ///
  /// The device context must be live, between BeginPath and EndPath.
  unsafe fn path(
    &self,
    parts: &[PathPart],
  ) {
    // SAFETY: the caller's promise; each point array lives through its
    // call.
    unsafe {
      for part in parts {
        match *part {
          PathPart::Move(p) => {
            let p = self.at(p);
            MoveToEx(self.dc, p.x, p.y, ptr::null_mut());
          },
          PathPart::Line(p) => {
            let p = self.at(p);
            LineTo(self.dc, p.x, p.y);
          },
          PathPart::Cubic(a, b, c) => {
            let points = [self.at(a), self.at(b), self.at(c)];
            PolyBezierTo(self.dc, points.as_ptr(), 3);
          },
          PathPart::Close => {
            CloseFigure(self.dc);
          },
        }
      }
    }
  }

  /// Draws one item.
  ///
  /// # Safety
  ///
  /// The device context must be live, inside a page.
  unsafe fn draw(
    &self,
    item: &PageItem,
  ) {
    // SAFETY: the caller's promise. Each brush, pen and font made is
    // selected, used, selected out again and deleted.
    unsafe {
      match item {
        PageItem::Fill { path, rgb } => {
          let brush = CreateSolidBrush(colour(*rgb));
          let old_brush = SelectObject(self.dc, brush);
          let old_pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
          BeginPath(self.dc);
          self.path(path);
          EndPath(self.dc);
          FillPath(self.dc);
          SelectObject(self.dc, old_pen);
          SelectObject(self.dc, old_brush);
          DeleteObject(brush);
        },
        PageItem::Stroke { path, width, rgb } => {
          let w = (width * self.scale.0).round().max(1.0) as i32;
          let pen = CreatePen(PS_SOLID, w, colour(*rgb));
          let old = SelectObject(self.dc, pen);
          BeginPath(self.dc);
          self.path(path);
          EndPath(self.dc);
          StrokePath(self.dc);
          SelectObject(self.dc, old);
          DeleteObject(pen);
        },
        PageItem::Glyphs { face, size, origin, glyphs, rgb } => {
          let face = wide(OsStr::new(face));
          let height = -(size * self.scale.1).round() as i32;
          let font = CreateFontW(
            height,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_TT_ONLY_PRECIS,
            0,
            0,
            0,
            face.as_ptr(),
          );
          let old = SelectObject(self.dc, font);
          SetTextAlign(self.dc, TA_BASELINE);
          SetBkMode(self.dc, TRANSPARENT);
          SetTextColor(self.dc, colour(*rgb));
          let ids: Vec<u16> = glyphs.iter().map(|g| g.0).collect();
          // Each glyph's step to the next, in the printer's pixels, from
          // where Dovetail placed them.
          let places: Vec<i32> = glyphs
            .iter()
            .map(|g| self.at((origin.0 + g.1, origin.1)).x)
            .collect();
          let dx: Vec<i32> = places
            .windows(2)
            .map(|w| w[1] - w[0])
            .chain([0])
            .collect();
          let start =
            self.at((origin.0 + glyphs.first().map_or(0.0, |g| g.1), origin.1));
          ExtTextOutW(
            self.dc,
            start.x,
            start.y,
            ETO_GLYPH_INDEX,
            ptr::null(),
            ids.as_ptr(),
            ids.len() as u32,
            dx.as_ptr(),
          );
          SelectObject(self.dc, old);
          DeleteObject(font);
        },
      }
    }
  }
}

/// Prints `pages`, each `page_size` points, on `printer`, as a document
/// named `name`. With `output`, the printer writes to that file instead of
/// asking where, as "Microsoft Print to PDF" does.
pub(crate) fn print(
  printer: &str,
  output: Option<&Path>,
  name: &str,
  pages: &[Vec<PageItem>],
) -> Result<Printed, String> {
  let driver = wide(OsStr::new("WINSPOOL"));
  let device = wide(OsStr::new(printer));
  // SAFETY: wide strings ending in zeros; no device mode, so the
  // printer's defaults. The context is deleted below.
  let dc = unsafe {
    CreateDCW(driver.as_ptr(), device.as_ptr(), ptr::null(), ptr::null())
  };
  if dc.is_null() {
    return Err(format!("no printer named {printer:?}"));
  }
  // SAFETY: the context is live; GetDeviceCaps reads numbers.
  let (dpi, offset, printable) = unsafe {
    (
      (GetDeviceCaps(dc, LOGPIXELSX), GetDeviceCaps(dc, LOGPIXELSY)),
      (
        GetDeviceCaps(dc, PHYSICALOFFSETX),
        GetDeviceCaps(dc, PHYSICALOFFSETY),
      ),
      (GetDeviceCaps(dc, HORZRES), GetDeviceCaps(dc, VERTRES)),
    )
  };
  let d = Device {
    dc,
    scale: (dpi.0 as f32 / 72.0, dpi.1 as f32 / 72.0),
    offset: (offset.0 as f32, offset.1 as f32),
  };
  let doc_name = wide(OsStr::new(name));
  let output = output.map(|o| wide(o.as_os_str()));
  let info = DocInfo {
    size: size_of::<DocInfo>() as i32,
    name: doc_name.as_ptr(),
    output: output
      .as_ref()
      .map_or(ptr::null(), |o| o.as_ptr()),
    data_type: ptr::null(),
    flags: 0,
  };
  // SAFETY: the context is live, and the document's strings live through
  // StartDocW. Each page is started, drawn and ended; the document is
  // ended, or given up if a page fails; the context is deleted once.
  let result = unsafe {
    let result = if StartDocW(dc, &info) <= 0 {
      Err("StartDocW failed".to_owned())
    } else {
      SetPolyFillMode(dc, WINDING);
      let mut failed = None;
      for (i, page) in pages.iter().enumerate() {
        if StartPage(dc) <= 0 {
          failed = Some(format!("StartPage {i} failed"));
          break;
        }
        for item in page {
          d.draw(item);
        }
        if EndPage(dc) <= 0 {
          failed = Some(format!("EndPage {i} failed"));
          break;
        }
      }
      match failed {
        Some(e) => {
          AbortDoc(dc);
          Err(e)
        },
        None if EndDoc(dc) <= 0 => Err("EndDoc failed".into()),
        None => Ok(()),
      }
    };
    DeleteDC(dc);
    result
  };
  result.map(|()| Printed { dpi, offset, printable })
}
