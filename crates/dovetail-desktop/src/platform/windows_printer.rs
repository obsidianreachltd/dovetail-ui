//! Printing on Windows (M24, D0034): the print dialog (`PrintDlgExW`) and
//! page setup (`PageSetupDlgW`) from `comdlg32.dll`, and each page drawn
//! with GDI in the printer's device context.
//!
//! - GDI works in logical units of a hundredth of a point, through a world
//!   transform to the printer's pixels, so paths keep their precision.
//! - Text is drawn with `ExtTextOutW` and glyph indices, in a font made by
//!   name. The font GDI chooses is compared with Dovetail's by its `head`
//!   table. When it differs, Dovetail's font is loaded for the process with
//!   `AddFontMemResourceEx` and compared again; when it still differs, or
//!   the text is synthetic bold or italic, the glyphs are drawn as
//!   outlines.
//! - Each page is printed on the paper it needs, where the printer has it:
//!   `ResetDCW` changes the paper between pages (D0056). Where it has not,
//!   the page is made smaller to fit the paper chosen.
//! - Colours with alpha are mixed with the white of the paper, which GDI
//!   printers draw on.
#![allow(unsafe_code)]

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;
use std::ptr;
use std::rc::Rc;

use dovetail_core::{Callback, Color, Size};
use dovetail_image::path::{Cap, Join, Path as Shape, Segment, Stroke};
use dovetail_image::raster::FillRule;
use dovetail_print::{
  Command, GlyphRun, Margins, Orientation, Page, PageSetup, Paper,
  PrintDocument, PrintImage, PrintJob, PrintOutcome, Printer, mm,
};

type Handle = *mut c_void;

/// Logical units in a point.
const K: f32 = 100.0;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
  x: i32,
  y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct WinRect {
  left: i32,
  top: i32,
  right: i32,
  bottom: i32,
}

/// `PRINTPAGERANGE`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PageRange {
  from: u32,
  to: u32,
}

/// `PRINTDLGEXW`.
#[repr(C)]
struct PrintDlgEx {
  struct_size: u32,
  owner: Handle,
  dev_mode: Handle,
  dev_names: Handle,
  dc: Handle,
  flags: u32,
  flags2: u32,
  exclusion_flags: u32,
  page_ranges: u32,
  max_page_ranges: u32,
  ranges: *mut PageRange,
  min_page: u32,
  max_page: u32,
  copies: u32,
  instance: Handle,
  template_name: *const u16,
  callback: Handle,
  property_pages: u32,
  property_page_handles: *mut Handle,
  start_page: u32,
  result_action: u32,
}

/// `PAGESETUPDLGW`.
#[repr(C)]
struct PageSetupDlg {
  struct_size: u32,
  owner: Handle,
  dev_mode: Handle,
  dev_names: Handle,
  flags: u32,
  paper_size: Point,
  min_margin: WinRect,
  margin: WinRect,
  instance: Handle,
  custom_data: isize,
  hook: Handle,
  paint_hook: Handle,
  template_name: *const u16,
  template: Handle,
}

/// `XFORM`.
#[repr(C)]
#[derive(Clone, Copy)]
struct XForm {
  m11: f32,
  m12: f32,
  m21: f32,
  m22: f32,
  dx: f32,
  dy: f32,
}

/// `LOGBRUSH`.
#[repr(C)]
struct LogBrush {
  style: u32,
  colour: u32,
  hatch: usize,
}

/// `BITMAPINFOHEADER`, with no colour table after it.
#[repr(C)]
struct BitmapInfo {
  size: u32,
  width: i32,
  height: i32,
  planes: u16,
  bit_count: u16,
  compression: u32,
  size_image: u32,
  x_per_metre: i32,
  y_per_metre: i32,
  used: u32,
  important: u32,
}

/// `DOCINFOW`.
#[repr(C)]
struct DocInfo {
  size: i32,
  name: *const u16,
  output: *const u16,
  data_type: *const u16,
  flags: u32,
}

const PD_PAGENUMS: u32 = 0x2;
const PD_NOSELECTION: u32 = 0x4;
const PD_RETURNDC: u32 = 0x100;
const PD_USEDEVMODECOPIESANDCOLLATE: u32 = 0x4_0000;
const PD_NOCURRENTPAGE: u32 = 0x80_0000;
const START_PAGE_GENERAL: u32 = 0xFFFF_FFFF;
const PD_RESULT_PRINT: u32 = 1;
const PSD_MARGINS: u32 = 0x2;
const PSD_INHUNDREDTHSOFMILLIMETERS: u32 = 0x8;

const LOGPIXELSX: i32 = 88;
const LOGPIXELSY: i32 = 90;
const PHYSICALWIDTH: i32 = 110;
const PHYSICALHEIGHT: i32 = 111;
const PHYSICALOFFSETX: i32 = 112;
const PHYSICALOFFSETY: i32 = 113;
const GM_ADVANCED: i32 = 2;
const MWT_LEFTMULTIPLY: u32 = 2;
const ALTERNATE: i32 = 1;
const WINDING: i32 = 2;
const RGN_AND: i32 = 1;
const TA_BASELINE: u32 = 24;
const TRANSPARENT: i32 = 1;
const ETO_GLYPH_INDEX: u32 = 0x0010;
const DEFAULT_CHARSET: u32 = 1;
const OUT_TT_ONLY_PRECIS: u32 = 7;
const NULL_PEN: i32 = 8;
const NULL_BRUSH: i32 = 5;
const PS_GEOMETRIC: u32 = 0x1_0000;
const PS_ENDCAP_ROUND: u32 = 0;
const PS_ENDCAP_SQUARE: u32 = 0x100;
const PS_ENDCAP_FLAT: u32 = 0x200;
const PS_JOIN_ROUND: u32 = 0;
const PS_JOIN_BEVEL: u32 = 0x1000;
const PS_JOIN_MITER: u32 = 0x2000;
const BS_SOLID: u32 = 0;
const HALFTONE: i32 = 4;
const SRCCOPY: u32 = 0x00CC_0020;
const DIB_RGB_COLORS: u32 = 0;
/// `DEVMODEW`'s fields, from its start.
const DM_FIELDS: usize = 72;
const DM_ORIENTATION_AT: usize = 76;
const DM_PAPER_SIZE_AT: usize = 78;
const DM_ORIENTATION: u32 = 0x1;
const DM_PAPERSIZE: u32 = 0x2;
const DM_PAPERLENGTH: u32 = 0x4;
const DM_PAPERWIDTH: u32 = 0x8;
const DM_FORMNAME: u32 = 0x1_0000;
/// `DocumentPropertiesW` writes the settings out.
const DM_OUT_BUFFER: u32 = 2;
/// `DeviceCapabilitiesW` lists the numbers, or the sizes, of the papers.
const DC_PAPERS: u16 = 2;
const DC_PAPERSIZE: u16 = 3;

#[link(name = "comdlg32")]
unsafe extern "system" {
  fn PrintDlgExW(dialog: *mut PrintDlgEx) -> i32;
  fn PageSetupDlgW(dialog: *mut PageSetupDlg) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
  fn GlobalLock(memory: Handle) -> *mut c_void;
  fn GlobalUnlock(memory: Handle) -> i32;
  fn GlobalSize(memory: Handle) -> usize;
}

#[link(name = "winspool")]
unsafe extern "system" {
  fn DeviceCapabilitiesW(
    device: *const u16,
    port: *const u16,
    capability: u16,
    output: *mut c_void,
    mode: *const c_void,
  ) -> i32;
  fn OpenPrinterW(
    name: *const u16,
    printer: *mut Handle,
    defaults: *const c_void,
  ) -> i32;
  fn ClosePrinter(printer: Handle) -> i32;
  fn DocumentPropertiesW(
    window: Handle,
    printer: Handle,
    device: *const u16,
    output: *mut c_void,
    input: *const c_void,
    mode: u32,
  ) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
  fn CreateDCW(
    driver: *const u16,
    device: *const u16,
    port: *const u16,
    mode: *const c_void,
  ) -> Handle;
  fn DeleteDC(dc: Handle) -> i32;
  fn ResetDCW(
    dc: Handle,
    mode: *const c_void,
  ) -> Handle;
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
  fn SaveDC(dc: Handle) -> i32;
  fn RestoreDC(
    dc: Handle,
    saved: i32,
  ) -> i32;
  fn SetGraphicsMode(
    dc: Handle,
    mode: i32,
  ) -> i32;
  fn SetWorldTransform(
    dc: Handle,
    xform: *const XForm,
  ) -> i32;
  fn ModifyWorldTransform(
    dc: Handle,
    xform: *const XForm,
    mode: u32,
  ) -> i32;
  fn BeginPath(dc: Handle) -> i32;
  fn EndPath(dc: Handle) -> i32;
  fn FillPath(dc: Handle) -> i32;
  fn StrokePath(dc: Handle) -> i32;
  fn StrokeAndFillPath(dc: Handle) -> i32;
  fn SelectClipPath(
    dc: Handle,
    mode: i32,
  ) -> i32;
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
  fn SetMiterLimit(
    dc: Handle,
    limit: f32,
    old: *mut f32,
  ) -> i32;
  fn CreateSolidBrush(colour: u32) -> Handle;
  fn ExtCreatePen(
    style: u32,
    width: u32,
    brush: *const LogBrush,
    count: u32,
    styles: *const u32,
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
  fn GetFontData(
    dc: Handle,
    table: u32,
    offset: u32,
    buffer: *mut c_void,
    size: u32,
  ) -> u32;
  fn AddFontMemResourceEx(
    data: *const c_void,
    size: u32,
    reserved: *const c_void,
    fonts: *mut u32,
  ) -> Handle;
  fn RemoveFontMemResourceEx(font: Handle) -> i32;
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
  fn SetStretchBltMode(
    dc: Handle,
    mode: i32,
  ) -> i32;
  fn StretchDIBits(
    dc: Handle,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    src_x: i32,
    src_y: i32,
    src_width: i32,
    src_height: i32,
    bits: *const c_void,
    info: *const BitmapInfo,
    usage: u32,
    rop: u32,
  ) -> i32;
}

fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
  use std::os::windows::ffi::OsStrExt;
  text.encode_wide().chain([0]).collect()
}

/// A COLORREF for `c`, mixed with white by its alpha.
fn colour(c: Color) -> u32 {
  let a = c.a.clamp(0.0, 1.0);
  let mix =
    |v: f32| ((1.0 - a * (1.0 - v.clamp(0.0, 1.0))) * 255.0 + 0.5) as u32;
  mix(c.r) | (mix(c.g) << 8) | (mix(c.b) << 16)
}

/// A point in logical units.
fn at(
  x: f32,
  y: f32,
) -> Point {
  Point {
    x: (x * K).round() as i32,
    y: (y * K).round() as i32,
  }
}

/// A table's tag as GDI takes it.
fn tag(t: &[u8; 4]) -> u32 {
  u32::from_le_bytes(*t)
}

/// How a font's text is drawn.
#[derive(Clone)]
enum FontUse {
  /// By glyph index in the font GDI finds by this name, weight and slant.
  Gdi {
    face: Vec<u16>,
    weight: i32,
    italic: bool,
  },
  /// As outlines.
  Outlines,
}

/// Draws pages into a printer's device context.
struct Device {
  dc: Handle,
  /// How each font is drawn, by its id.
  fonts: HashMap<u64, FontUse>,
  /// Fonts loaded for this document, removed after it.
  loaded: Vec<Handle>,
}

impl Device {
  /// Adds `path` to the current path.
  ///
  /// # Safety
  ///
  /// The device context must be live, between BeginPath and EndPath.
  unsafe fn path(
    &self,
    path: &Shape,
  ) {
    let mut current = (0.0f32, 0.0f32);
    // SAFETY: the caller's promise; each point array lives through its
    // call.
    unsafe {
      for seg in &path.0 {
        match *seg {
          Segment::Move(p) => {
            let q = at(p.x, p.y);
            MoveToEx(self.dc, q.x, q.y, ptr::null_mut());
            current = (p.x, p.y);
          },
          Segment::Line(p) => {
            let q = at(p.x, p.y);
            LineTo(self.dc, q.x, q.y);
            current = (p.x, p.y);
          },
          Segment::Quad(c, p) => {
            let a = (
              current.0 + (c.x - current.0) * 2.0 / 3.0,
              current.1 + (c.y - current.1) * 2.0 / 3.0,
            );
            let b =
              (p.x + (c.x - p.x) * 2.0 / 3.0, p.y + (c.y - p.y) * 2.0 / 3.0);
            let points = [at(a.0, a.1), at(b.0, b.1), at(p.x, p.y)];
            PolyBezierTo(self.dc, points.as_ptr(), 3);
            current = (p.x, p.y);
          },
          Segment::Cubic(a, b, p) => {
            let points = [at(a.x, a.y), at(b.x, b.y), at(p.x, p.y)];
            PolyBezierTo(self.dc, points.as_ptr(), 3);
            current = (p.x, p.y);
          },
          Segment::Close => {
            CloseFigure(self.dc);
          },
        }
      }
    }
  }

  /// Fills `path` with `c`.
  ///
  /// # Safety
  ///
  /// The device context must be live, inside a page.
  unsafe fn fill(
    &self,
    path: &Shape,
    rule: FillRule,
    c: Color,
  ) {
    // SAFETY: the caller's promise. The brush made is selected, used,
    // selected out again and deleted.
    unsafe {
      let brush = CreateSolidBrush(colour(c));
      let old_brush = SelectObject(self.dc, brush);
      let old_pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
      SetPolyFillMode(
        self.dc,
        if rule == FillRule::EvenOdd {
          ALTERNATE
        } else {
          WINDING
        },
      );
      BeginPath(self.dc);
      self.path(path);
      EndPath(self.dc);
      FillPath(self.dc);
      SelectObject(self.dc, old_pen);
      SelectObject(self.dc, old_brush);
      DeleteObject(brush);
    }
  }

  /// A pen for `stroke` in `c`, or null.
  ///
  /// # Safety
  ///
  /// The device context must be live. The caller deletes the pen.
  unsafe fn pen(
    &self,
    stroke: &Stroke,
    c: Color,
  ) -> Handle {
    let cap = match stroke.cap {
      Cap::Butt => PS_ENDCAP_FLAT,
      Cap::Round => PS_ENDCAP_ROUND,
      Cap::Square => PS_ENDCAP_SQUARE,
    };
    let join = match stroke.join {
      Join::Miter => PS_JOIN_MITER,
      Join::Round => PS_JOIN_ROUND,
      Join::Bevel => PS_JOIN_BEVEL,
    };
    let brush = LogBrush {
      style: BS_SOLID,
      colour: colour(c),
      hatch: 0,
    };
    let width = (stroke.width * K).round().max(1.0) as u32;
    // SAFETY: the brush lives through the call; no dash styles.
    unsafe {
      SetMiterLimit(self.dc, stroke.miter_limit.max(1.0), ptr::null_mut());
      ExtCreatePen(PS_GEOMETRIC | cap | join, width, &brush, 0, ptr::null())
    }
  }

  /// How `run`'s font is drawn, found once for each font.
  ///
  /// # Safety
  ///
  /// The device context must be live.
  unsafe fn font_use(
    &mut self,
    run: &GlyphRun,
  ) -> FontUse {
    if let Some(u) = self.fonts.get(&run.font.id()) {
      return u.clone();
    }
    let font = run.font.font();
    let os2 = font.table_bytes(b"OS/2").unwrap_or(&[]);
    let u16_at = |at: usize| {
      os2
        .get(at..at + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]))
    };
    let weight = i32::from(u16_at(4).unwrap_or(400));
    let italic = u16_at(62).is_some_and(|f| f & 1 != 0);
    let face = wide(std::ffi::OsStr::new(font.family()));
    let want = font.table_bytes(b"head").unwrap_or(&[]).to_vec();
    // SAFETY: the context is live; matches makes, selects and deletes its
    // own font, and AddFontMemResourceEx copies the file it is given.
    let found = unsafe {
      if want.len() >= 54 && self.matches(&face, weight, italic, &want) {
        true
      } else {
        let file = dovetail_print::whole_file(font);
        let mut count = 0;
        let loaded = AddFontMemResourceEx(
          file.as_ptr().cast(),
          file.len() as u32,
          ptr::null(),
          &mut count,
        );
        if loaded.is_null() {
          false
        } else {
          self.loaded.push(loaded);
          self.matches(&face, weight, italic, &want)
        }
      }
    };
    let u = if found {
      FontUse::Gdi { face, weight, italic }
    } else {
      FontUse::Outlines
    };
    self.fonts.insert(run.font.id(), u.clone());
    u
  }

  /// True when the font GDI finds for `face` has the `head` table `want`,
  /// apart from its checksum.
  ///
  /// # Safety
  ///
  /// The device context must be live.
  unsafe fn matches(
    &self,
    face: &[u16],
    weight: i32,
    italic: bool,
    want: &[u8],
  ) -> bool {
    // SAFETY: the face is a wide string ending in zero; the font is made,
    // selected, read, selected out and deleted; GetFontData writes at most
    // the buffer's size.
    unsafe {
      let font = CreateFontW(
        -1000,
        0,
        0,
        0,
        weight,
        u32::from(italic),
        0,
        0,
        DEFAULT_CHARSET,
        OUT_TT_ONLY_PRECIS,
        0,
        0,
        0,
        face.as_ptr(),
      );
      if font.is_null() {
        return false;
      }
      let old = SelectObject(self.dc, font);
      let mut head = [0u8; 54];
      let read =
        GetFontData(self.dc, tag(b"head"), 0, head.as_mut_ptr().cast(), 54);
      SelectObject(self.dc, old);
      DeleteObject(font);
      read == 54 && head[..8] == want[..8] && head[12..54] == want[12..54]
    }
  }

  /// Draws a run of glyphs.
  ///
  /// # Safety
  ///
  /// The device context must be live, inside a page.
  unsafe fn glyphs(
    &mut self,
    run: &GlyphRun,
  ) {
    // SAFETY: the caller's promise. Fonts, brushes and pens made are
    // selected, used, selected out and deleted; the glyph and step arrays
    // live through ExtTextOutW.
    unsafe {
      let synthetic = run.slant != 0.0 || run.embolden > 0.0;
      let how = if synthetic {
        FontUse::Outlines
      } else {
        self.font_use(run)
      };
      match how {
        FontUse::Gdi { face, weight, italic } => {
          let font = CreateFontW(
            -(run.size * K).round() as i32,
            0,
            0,
            0,
            weight,
            u32::from(italic),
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
          SetTextColor(self.dc, colour(run.color));
          // Glyphs on one baseline go in one call, with the steps between
          // them where Dovetail placed them.
          let mut start = 0;
          while start < run.glyphs.len() {
            let y = run.glyphs[start].y;
            let mut end = start + 1;
            while end < run.glyphs.len() && run.glyphs[end].y == y {
              end += 1;
            }
            let part = &run.glyphs[start..end];
            let ids: Vec<u16> = part.iter().map(|g| g.id).collect();
            let places: Vec<i32> = part
              .iter()
              .map(|g| at(run.origin.x + g.x, 0.0).x)
              .collect();
            let dx: Vec<i32> = places
              .windows(2)
              .map(|w| w[1] - w[0])
              .chain([0])
              .collect();
            let p = at(run.origin.x + part[0].x, run.origin.y - y);
            ExtTextOutW(
              self.dc,
              p.x,
              p.y,
              ETO_GLYPH_INDEX,
              ptr::null(),
              ids.as_ptr(),
              ids.len() as u32,
              dx.as_ptr(),
            );
            start = end;
          }
          SelectObject(self.dc, old);
          DeleteObject(font);
        },
        FontUse::Outlines => {
          let mut segs = Vec::new();
          for g in &run.glyphs {
            segs.extend(run.glyph_path(g).0);
          }
          let shape = Shape(segs);
          if run.embolden > 0.0 {
            let stroke = Stroke {
              width: run.embolden * run.size,
              cap: Cap::Round,
              join: Join::Round,
              miter_limit: 4.0,
            };
            let pen = self.pen(&stroke, run.color);
            let brush = CreateSolidBrush(colour(run.color));
            let old_pen = SelectObject(self.dc, pen);
            let old_brush = SelectObject(self.dc, brush);
            SetPolyFillMode(self.dc, WINDING);
            BeginPath(self.dc);
            self.path(&shape);
            EndPath(self.dc);
            StrokeAndFillPath(self.dc);
            SelectObject(self.dc, old_brush);
            SelectObject(self.dc, old_pen);
            DeleteObject(brush);
            DeleteObject(pen);
          } else {
            self.fill(&shape, FillRule::NonZero, run.color);
          }
        },
      }
    }
  }

  /// Draws an image, on white.
  ///
  /// # Safety
  ///
  /// The device context must be live, inside a page.
  unsafe fn image(
    &self,
    image: &PrintImage,
    rect: dovetail_layout::Rect,
    opacity: f32,
  ) {
    let rgba = image.rgba();
    let (w, h) = (rgba.width() as i32, rgba.height() as i32);
    if w == 0 || h == 0 {
      return;
    }
    // Blue, green, red and a spare byte, mixed with white by alpha.
    let mut bgrx = Vec::with_capacity(rgba.pixels().len());
    for p in rgba.pixels().as_chunks::<4>().0 {
      let a = f32::from(p[3]) / 255.0 * opacity;
      let mix = |v: u8| (255.0 - a * (255.0 - f32::from(v)) + 0.5) as u8;
      bgrx.extend([mix(p[2]), mix(p[1]), mix(p[0]), 0]);
    }
    let info = BitmapInfo {
      size: size_of::<BitmapInfo>() as u32,
      width: w,
      // Rows from the top.
      height: -h,
      planes: 1,
      bit_count: 32,
      compression: 0,
      size_image: 0,
      x_per_metre: 0,
      y_per_metre: 0,
      used: 0,
      important: 0,
    };
    let p = at(rect.x, rect.y);
    let q = at(rect.x + rect.width, rect.y + rect.height);
    // SAFETY: the pixels are w × h × 4 bytes, as the header says, and
    // live through the call.
    unsafe {
      SetStretchBltMode(self.dc, HALFTONE);
      StretchDIBits(
        self.dc,
        p.x,
        p.y,
        q.x - p.x,
        q.y - p.y,
        0,
        0,
        w,
        h,
        bgrx.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
        SRCCOPY,
      );
    }
  }

  /// Draws one page's commands.
  ///
  /// # Safety
  ///
  /// The device context must be live, inside a page, with the page's
  /// transform set.
  unsafe fn draw(
    &mut self,
    commands: &[Command],
  ) {
    let mut depth = 0;
    // SAFETY: the caller's promise. Saves and restores are matched, and
    // every object made is deleted.
    unsafe {
      for c in commands {
        match c {
          Command::Save => {
            SaveDC(self.dc);
            depth += 1;
          },
          Command::Restore => {
            if depth > 0 {
              RestoreDC(self.dc, -1);
              depth -= 1;
            }
          },
          Command::Transform(t) => {
            // In logical units, a hundredth of a point.
            let [a, b, c, d, e, f] = t.0;
            let xf = XForm {
              m11: a,
              m12: b,
              m21: c,
              m22: d,
              dx: e * K,
              dy: f * K,
            };
            ModifyWorldTransform(self.dc, &xf, MWT_LEFTMULTIPLY);
          },
          Command::Clip { path, rule } => {
            SetPolyFillMode(
              self.dc,
              if *rule == FillRule::EvenOdd {
                ALTERNATE
              } else {
                WINDING
              },
            );
            BeginPath(self.dc);
            self.path(path);
            EndPath(self.dc);
            SelectClipPath(self.dc, RGN_AND);
          },
          Command::Fill { path, rule, color } => self.fill(path, *rule, *color),
          Command::Stroke { path, stroke, color } => {
            let pen = self.pen(stroke, *color);
            let old_pen = SelectObject(self.dc, pen);
            let old_brush = SelectObject(self.dc, GetStockObject(NULL_BRUSH));
            BeginPath(self.dc);
            self.path(path);
            EndPath(self.dc);
            StrokePath(self.dc);
            SelectObject(self.dc, old_brush);
            SelectObject(self.dc, old_pen);
            DeleteObject(pen);
          },
          Command::Glyphs(run) => self.glyphs(run),
          Command::Image { image, rect, opacity } => {
            self.image(image, *rect, *opacity);
          },
          Command::Link { .. } => {},
        }
      }
      while depth > 0 {
        RestoreDC(self.dc, -1);
        depth -= 1;
      }
    }
  }
}

/// The paper a printer's device context prints on, as a page setup with
/// `margins`.
///
/// # Safety
///
/// The device context must be live.
unsafe fn paper_of(
  dc: Handle,
  margins: Margins,
) -> PageSetup {
  // SAFETY: the caller's promise; GetDeviceCaps reads numbers.
  let (w, h, dx, dy) = unsafe {
    (
      GetDeviceCaps(dc, PHYSICALWIDTH),
      GetDeviceCaps(dc, PHYSICALHEIGHT),
      GetDeviceCaps(dc, LOGPIXELSX).max(1),
      GetDeviceCaps(dc, LOGPIXELSY).max(1),
    )
  };
  let (w, h) = (w as f32 * 72.0 / dx as f32, h as f32 * 72.0 / dy as f32);
  PageSetup {
    paper: Paper::from_size(w, h),
    orientation: if w > h {
      Orientation::Landscape
    } else {
      Orientation::Portrait
    },
    margins,
  }
}

/// The paper a page is to be printed on, as changes to the settings the
/// document started with.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sheet {
  /// The paper's number, or the paper the document started with.
  code: Option<i16>,
  landscape: bool,
}

/// A printer's settings and the papers it has, to change the paper between
/// pages.
struct Papers {
  /// The `DEVMODEW` the document starts with, with what the driver adds.
  mode: Vec<u32>,
  /// Each paper's number and its size in points.
  sizes: Vec<(i16, Size)>,
}

impl Papers {
  /// The papers of the printer called `device`, a wide string ending in a
  /// zero, whose settings are `mode`. `None` when the settings are too
  /// short to hold a paper.
  fn new(
    device: &[u16],
    mode: Vec<u32>,
  ) -> Option<Papers> {
    if mode.len() * 4 < DM_PAPER_SIZE_AT + 2 || device.last() != Some(&0) {
      return None;
    }
    // SAFETY: the name ends in a zero and the settings are a DEVMODEW. The
    // first calls, with nowhere to write, give how many papers there are.
    // Each list has room for that many, and is only used as far as the
    // second call says it wrote.
    let sizes = unsafe {
      let ask = |what: u16, out: *mut c_void| {
        DeviceCapabilitiesW(
          device.as_ptr(),
          ptr::null(),
          what,
          out,
          mode.as_ptr().cast(),
        )
        .max(0) as usize
      };
      let room =
        ask(DC_PAPERS, ptr::null_mut()).max(ask(DC_PAPERSIZE, ptr::null_mut()));
      let mut codes = vec![0i16; room];
      let mut points = vec![Point::default(); room];
      if room > 0 {
        let n = ask(DC_PAPERS, codes.as_mut_ptr().cast())
          .min(ask(DC_PAPERSIZE, points.as_mut_ptr().cast()))
          .min(room);
        codes.truncate(n);
        points.truncate(n);
      }
      // In tenths of a millimetre.
      let size =
        |p: Point| Size::new(mm(p.x as f32 / 10.0), mm(p.y as f32 / 10.0));
      codes
        .into_iter()
        .zip(points.into_iter().map(size))
        .collect()
    };
    Some(Papers { mode, sizes })
  }

  /// The sheet for `page`, where the document started on `start`: that
  /// paper when the page is its size, else one the printer has of the
  /// page's size, else the first paper, turned the way the page goes.
  fn sheet(
    &self,
    page: &Page,
    start: Size,
  ) -> Sheet {
    let code = if page.is_on(start) {
      None
    } else {
      self
        .sizes
        .iter()
        .find(|(_, size)| page.is_on(*size))
        .map(|(code, _)| *code)
    };
    Sheet { code, landscape: is_wide(page.size) }
  }

  /// The settings for `sheet`.
  fn mode_for(
    &self,
    sheet: Sheet,
  ) -> Vec<u32> {
    let mut mode = self.mode.clone();
    let p = mode.as_mut_ptr().cast::<u8>();
    // SAFETY: `new` checked that the settings reach past the paper's
    // number, the last field written here.
    unsafe {
      let fields = p.add(DM_FIELDS).cast::<u32>();
      let mut set = fields.read_unaligned() | DM_ORIENTATION;
      p.add(DM_ORIENTATION_AT)
        .cast::<i16>()
        .write_unaligned(if sheet.landscape { 2 } else { 1 });
      if let Some(code) = sheet.code {
        // The number alone says which paper.
        set |= DM_PAPERSIZE;
        set &= !(DM_PAPERLENGTH | DM_PAPERWIDTH | DM_FORMNAME);
        p.add(DM_PAPER_SIZE_AT)
          .cast::<i16>()
          .write_unaligned(code);
      }
      fields.write_unaligned(set);
    }
    mode
  }
}

fn is_wide(size: Size) -> bool {
  size.width > size.height
}

/// Copies the memory a dialog gave as whole numbers of `T`.
///
/// # Safety
///
/// `memory` must be null or a live global handle, and any bits a `T`.
unsafe fn copy_global<T: Copy + Default>(memory: Handle) -> Vec<T> {
  if memory.is_null() {
    return Vec::new();
  }
  // SAFETY: the caller's promise. The memory is locked while it is read,
  // and no more is read than it holds.
  unsafe {
    let n = GlobalSize(memory) / size_of::<T>();
    let p = GlobalLock(memory).cast::<T>();
    if p.is_null() {
      return Vec::new();
    }
    let mut out = vec![T::default(); n];
    ptr::copy_nonoverlapping(p, out.as_mut_ptr(), n);
    GlobalUnlock(memory);
    out
  }
}

/// The printer's name, ending in a zero, from a copy of `DEVNAMES`: where
/// its second number says, counted in characters.
fn device_name(names: &[u16]) -> Option<Vec<u16>> {
  let rest = names.get(usize::from(*names.get(1)?)..)?;
  let end = rest.iter().position(|&c| c == 0)?;
  (end > 0).then(|| rest[..=end].to_vec())
}

/// The settings the printer called `device`, a wide string ending in a
/// zero, has of its own.
fn default_mode(device: &[u16]) -> Option<Vec<u32>> {
  let mut printer = ptr::null_mut();
  // SAFETY: the name ends in a zero; the printer opened is closed once.
  // The first DocumentPropertiesW gives how many bytes the settings take,
  // and the second writes them in a buffer of at least that many.
  unsafe {
    if OpenPrinterW(device.as_ptr(), &mut printer, ptr::null()) == 0 {
      return None;
    }
    let ask = |out: *mut c_void, mode: u32| {
      DocumentPropertiesW(
        ptr::null_mut(),
        printer,
        device.as_ptr(),
        out,
        ptr::null(),
        mode,
      )
    };
    let bytes = ask(ptr::null_mut(), 0);
    let mut mode = vec![0u32; (bytes.max(0) as usize).div_ceil(4)];
    // IDOK.
    let read = bytes > 0 && ask(mode.as_mut_ptr().cast(), DM_OUT_BUFFER) == 1;
    ClosePrinter(printer);
    read.then_some(mode)
  }
}

/// The transform from hundredths of a point on the paper to the printable
/// area's pixels. With `turned`, the page is turned a quarter clockwise on
/// paper that goes the other way round.
///
/// # Safety
///
/// The device context must be live.
unsafe fn base_transform(
  dc: Handle,
  turned: bool,
) -> XForm {
  // SAFETY: the caller's promise; GetDeviceCaps reads numbers.
  let caps = |what: i32| unsafe { GetDeviceCaps(dc, what) } as f32;
  let (x, y) = (caps(LOGPIXELSX) / 72.0 / K, caps(LOGPIXELSY) / 72.0 / K);
  let (off_x, off_y) = (caps(PHYSICALOFFSETX), caps(PHYSICALOFFSETY));
  if turned {
    XForm {
      m11: 0.0,
      m12: y,
      m21: -x,
      m22: 0.0,
      dx: caps(PHYSICALWIDTH) - off_x,
      dy: -off_y,
    }
  } else {
    XForm {
      m11: x,
      m12: 0.0,
      m21: 0.0,
      m22: y,
      dx: -off_x,
      dy: -off_y,
    }
  }
}

/// Prints `doc`'s pages `pages` (from 0) into `dc`, and deletes it. With
/// `papers`, each page is printed on the paper it needs, where the printer
/// has it. Gives the pages, from 0, made smaller to fit.
///
/// # Safety
///
/// `dc` must be a live printer device context, which this takes, of the
/// printer that `papers` is of.
unsafe fn print_into(
  dc: Handle,
  doc: &PrintDocument,
  pages: &[usize],
  output: Option<&Path>,
  papers: Option<&Papers>,
) -> Result<Vec<usize>, String> {
  let name = wide(std::ffi::OsStr::new(&doc.title));
  let output = output.map(|o| wide(o.as_os_str()));
  let info = DocInfo {
    size: size_of::<DocInfo>() as i32,
    name: name.as_ptr(),
    output: output
      .as_ref()
      .map_or(ptr::null(), |o| o.as_ptr()),
    data_type: ptr::null(),
    flags: 0,
  };
  let mut device = Device {
    dc,
    fonts: HashMap::new(),
    loaded: Vec::new(),
  };
  // SAFETY: the caller's promise. The document's strings live through
  // StartDocW. Each page is started, drawn and ended; the document is
  // ended, or given up when a page fails; fonts loaded are removed, and
  // the context is deleted once.
  unsafe {
    let paper = || paper_of(dc, Margins::default()).size();
    let start = paper();
    let first = Sheet { code: None, landscape: is_wide(start) };
    let mut sheet = first;
    let mut reduced = Vec::new();
    let result = if StartDocW(dc, &info) <= 0 {
      Err("The printer would not start the document.".to_owned())
    } else {
      let mut failed = None;
      for &i in pages {
        let Some(page) = doc.pages.get(i) else {
          continue;
        };
        if let Some(papers) = papers {
          let needed = papers.sheet(page, start);
          if needed != sheet {
            let mode = if needed == first {
              papers.mode.clone()
            } else {
              papers.mode_for(needed)
            };
            // When the driver refuses, the paper stays as it was, and the
            // page is fitted to it below.
            if !ResetDCW(dc, mode.as_ptr().cast()).is_null() {
              sheet = needed;
            }
          }
        }
        // What the printer has now, whatever it was asked for.
        let paper = paper();
        if page.scale_to_fit(paper) < 1.0 {
          reduced.push(i);
        }
        let fitted;
        let commands = if page.is_on(paper) {
          &page.commands
        } else {
          fitted = page.clone().fitted_to(paper);
          &fitted.commands
        };
        let base = base_transform(dc, is_wide(page.size) != is_wide(paper));
        if StartPage(dc) <= 0 {
          failed = Some(format!("The printer would not start page {}.", i + 1));
          break;
        }
        SetGraphicsMode(dc, GM_ADVANCED);
        SetWorldTransform(dc, &base);
        device.draw(commands);
        if EndPage(dc) <= 0 {
          failed =
            Some(format!("The printer would not finish page {}.", i + 1));
          break;
        }
      }
      match failed {
        Some(e) => {
          AbortDoc(dc);
          Err(e)
        },
        None if EndDoc(dc) <= 0 => {
          Err("The printer would not finish the document.".into())
        },
        None => Ok(reduced),
      }
    };
    for f in device.loaded.drain(..) {
      RemoveFontMemResourceEx(f);
    }
    DeleteDC(dc);
    result
  }
}

/// Prints `doc` on the printer named `printer` with its own settings, with
/// no dialog. With `output`, the printer writes to that file, as
/// "Microsoft Print to PDF" does. For tests and checks by hand.
pub(crate) fn print_to(
  printer: &str,
  output: Option<&Path>,
  doc: &PrintDocument,
) -> Result<PrintOutcome, String> {
  let driver = wide(std::ffi::OsStr::new("WINSPOOL"));
  let device = wide(std::ffi::OsStr::new(printer));
  let papers = default_mode(&device).and_then(|m| Papers::new(&device, m));
  // SAFETY: wide strings ending in zeros; no device mode, so the printer's
  // own. print_into takes the context.
  unsafe {
    let dc =
      CreateDCW(driver.as_ptr(), device.as_ptr(), ptr::null(), ptr::null());
    if dc.is_null() {
      return Err(format!("There is no printer named {printer:?}."));
    }
    let all: Vec<usize> = (0..doc.pages.len()).collect();
    print_into(dc, doc, &all, output, papers.as_ref())
      .map(|reduced| PrintOutcome::printed(all.len(), reduced))
  }
}

/// The paper size number in a `DEVMODEW` for a named paper.
fn paper_code(paper: Paper) -> Option<i16> {
  Some(match paper {
    Paper::Letter => 1,
    Paper::Tabloid => 3,
    Paper::Legal => 5,
    Paper::A3 => 8,
    Paper::A4 => 9,
    Paper::A5 => 11,
    Paper::Custom { .. } => return None,
  })
}

/// The system's print dialog and page setup (D0034), owned by the window
/// in front, whose handle `owner` holds. The printer and its settings
/// chosen are kept between dialogs.
pub(crate) struct WindowsPrinter {
  pub(crate) owner: Rc<Cell<isize>>,
  dev_mode: Cell<isize>,
  dev_names: Cell<isize>,
}

impl WindowsPrinter {
  pub(crate) fn new(owner: Rc<Cell<isize>>) -> WindowsPrinter {
    WindowsPrinter {
      owner,
      dev_mode: Cell::new(0),
      dev_names: Cell::new(0),
    }
  }

  /// Puts `setup`'s paper and orientation in the kept settings, so the
  /// dialogs start with them.
  fn apply(
    &self,
    setup: &PageSetup,
  ) {
    let memory = self.dev_mode.get() as Handle;
    if memory.is_null() {
      return;
    }
    // SAFETY: the handle is the DEVMODEW the dialogs gave; it is locked,
    // its size checked, written inside it, and unlocked.
    unsafe {
      let size = GlobalSize(memory);
      let p = GlobalLock(memory).cast::<u8>();
      if p.is_null() {
        return;
      }
      if size >= DM_PAPER_SIZE_AT + 2 {
        let fields = p.add(DM_FIELDS).cast::<u32>().read_unaligned();
        if fields & DM_ORIENTATION != 0 {
          let o: i16 = if setup.orientation == Orientation::Landscape {
            2
          } else {
            1
          };
          p.add(DM_ORIENTATION_AT)
            .cast::<i16>()
            .write_unaligned(o);
        }
        if fields & DM_PAPERSIZE != 0
          && let Some(code) = paper_code(setup.paper)
        {
          p.add(DM_PAPER_SIZE_AT)
            .cast::<i16>()
            .write_unaligned(code);
        }
      }
      GlobalUnlock(memory);
    }
  }
}

impl Printer for WindowsPrinter {
  fn page_setup(
    &self,
    setup: PageSetup,
    done: Callback<Option<PageSetup>>,
  ) -> bool {
    self.apply(&setup);
    // Hundredths of a millimetre.
    let hm = |points: f32| (points * 2540.0 / 72.0).round() as i32;
    let m = setup.margins;
    let mut dialog = PageSetupDlg {
      struct_size: size_of::<PageSetupDlg>() as u32,
      owner: self.owner.get() as Handle,
      dev_mode: self.dev_mode.get() as Handle,
      dev_names: self.dev_names.get() as Handle,
      flags: PSD_MARGINS | PSD_INHUNDREDTHSOFMILLIMETERS,
      paper_size: Point::default(),
      min_margin: WinRect::default(),
      margin: WinRect {
        left: hm(m.left),
        top: hm(m.top),
        right: hm(m.right),
        bottom: hm(m.bottom),
      },
      instance: ptr::null_mut(),
      custom_data: 0,
      hook: ptr::null_mut(),
      paint_hook: ptr::null_mut(),
      template_name: ptr::null(),
      template: ptr::null_mut(),
    };
    // SAFETY: a correctly sized PAGESETUPDLGW with no hooks or templates;
    // the settings handles are ones the dialogs gave, or null, and the
    // dialog may replace them, which are kept for the next time.
    let chosen = unsafe { PageSetupDlgW(&mut dialog) } != 0;
    self.dev_mode.set(dialog.dev_mode as isize);
    self.dev_names.set(dialog.dev_names as isize);
    if !chosen {
      done.call(None);
      return true;
    }
    let points = |v: i32| v as f32 * 72.0 / 2540.0;
    let (w, h) = (points(dialog.paper_size.x), points(dialog.paper_size.y));
    let r = dialog.margin;
    done.call(Some(PageSetup {
      paper: Paper::from_size(w, h),
      orientation: if w > h {
        Orientation::Landscape
      } else {
        Orientation::Portrait
      },
      margins: Margins {
        top: points(r.top),
        right: points(r.right),
        bottom: points(r.bottom),
        left: points(r.left),
      },
    }));
    true
  }

  fn print(
    &self,
    job: PrintJob,
    done: Callback<PrintOutcome>,
  ) -> bool {
    let owner = self.owner.get() as Handle;
    // The print dialog needs a window to belong to.
    if owner.is_null() {
      return false;
    }
    self.apply(&job.setup);
    let count = job.pages.count(&job.setup).max(1) as u32;
    let mut ranges = [PageRange::default(); 16];
    let mut dialog = PrintDlgEx {
      struct_size: size_of::<PrintDlgEx>() as u32,
      owner,
      dev_mode: self.dev_mode.get() as Handle,
      dev_names: self.dev_names.get() as Handle,
      dc: ptr::null_mut(),
      flags: PD_RETURNDC
        | PD_NOSELECTION
        | PD_NOCURRENTPAGE
        | PD_USEDEVMODECOPIESANDCOLLATE,
      flags2: 0,
      exclusion_flags: 0,
      page_ranges: 0,
      max_page_ranges: ranges.len() as u32,
      ranges: ranges.as_mut_ptr(),
      min_page: 1,
      max_page: count,
      copies: 1,
      instance: ptr::null_mut(),
      template_name: ptr::null(),
      callback: ptr::null_mut(),
      property_pages: 0,
      property_page_handles: ptr::null_mut(),
      start_page: START_PAGE_GENERAL,
      result_action: 0,
    };
    // SAFETY: a correctly sized PRINTDLGEXW with an owner window, room for
    // the page ranges it may write, and no callback or extra pages. The
    // settings handles are kept for the next time.
    let shown = unsafe { PrintDlgExW(&mut dialog) };
    self.dev_mode.set(dialog.dev_mode as isize);
    self.dev_names.set(dialog.dev_names as isize);
    if shown != 0 {
      return false;
    }
    if dialog.result_action != PD_RESULT_PRINT || dialog.dc.is_null() {
      if !dialog.dc.is_null() {
        // SAFETY: the dialog made the context; it is deleted once.
        unsafe { DeleteDC(dialog.dc) };
      }
      done.call(PrintOutcome::Cancelled);
      return true;
    }
    // The pages are drawn again for the paper the printer has.
    // SAFETY: the dialog's context is live.
    let setup = unsafe { paper_of(dialog.dc, job.setup.margins) };
    let doc = job.document(&setup);
    let pages: Vec<usize> = if dialog.flags & PD_PAGENUMS != 0 {
      ranges[..dialog.page_ranges as usize]
        .iter()
        .flat_map(|r| r.from.max(1) - 1..r.to.min(doc.pages.len() as u32))
        .map(|i| i as usize)
        .collect()
    } else {
      (0..doc.pages.len()).collect()
    };
    // SAFETY: the handles are null or ones the dialog gave: a DEVMODEW,
    // copied as numbers, and a DEVNAMES, which is 16-bit characters.
    let papers = unsafe {
      let names = copy_global::<u16>(dialog.dev_names);
      device_name(&names)
        .and_then(|d| Papers::new(&d, copy_global::<u32>(dialog.dev_mode)))
    };
    // SAFETY: print_into takes the dialog's live context.
    let result =
      unsafe { print_into(dialog.dc, &doc, &pages, None, papers.as_ref()) };
    done.call(match result {
      Ok(reduced) => PrintOutcome::printed(pages.len(), reduced),
      Err(e) => PrintOutcome::Failed(dovetail_print::PrintError::System(e)),
    });
    true
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn dialog_structures_have_the_systems_sizes() {
    if size_of::<usize>() == 8 {
      assert_eq!(size_of::<PrintDlgEx>(), 136);
      assert_eq!(size_of::<PageSetupDlg>(), 128);
    }
    assert_eq!(size_of::<XForm>(), 24);
    assert_eq!(size_of::<BitmapInfo>(), 40);
  }

  #[test]
  fn each_page_gets_the_paper_it_needs() {
    let page = |paper: Paper, way: Orientation| Page {
      size: PageSetup::new(paper).orientation(way).size(),
      commands: Vec::new(),
    };
    let papers = Papers {
      mode: vec![0; 55],
      sizes: vec![
        (9, Paper::A4.size()),
        (8, Paper::A3.size()),
      ],
    };
    let start = Paper::A4.size();
    let sheet = |paper, way| papers.sheet(&page(paper, way), start);
    let (up, side) = (Orientation::Portrait, Orientation::Landscape);
    assert_eq!(sheet(Paper::A4, up), Sheet { code: None, landscape: false });
    assert_eq!(
      sheet(Paper::A4, side),
      Sheet { code: None, landscape: true }
    );
    assert_eq!(
      sheet(Paper::A3, side),
      Sheet { code: Some(8), landscape: true }
    );
    // The printer has no Tabloid: the first paper, turned.
    assert_eq!(
      sheet(Paper::Tabloid, side),
      Sheet { code: None, landscape: true }
    );

    let mode = papers.mode_for(sheet(Paper::A3, side));
    assert_eq!(mode[DM_FIELDS / 4], DM_ORIENTATION | DM_PAPERSIZE);
    // The orientation, then the paper's number, in 16 bits each.
    assert_eq!(mode[DM_ORIENTATION_AT / 4], 2 | 8 << 16);
  }

  #[test]
  fn the_printers_name_is_read_from_devnames() {
    let text = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut names = vec![4, 13, 20, 0];
    names.extend(text("winspool"));
    names.extend(text("Office"));
    names.extend(text("LPT1"));
    assert_eq!(device_name(&names), Some(text("Office")));
    assert_eq!(device_name(&[]), None);
    assert_eq!(device_name(&[4, 99, 0, 0]), None);
  }

  #[test]
  fn colours_are_mixed_with_white() {
    let mut c = Color::TRANSPARENT;
    c.a = 0.5;
    assert_eq!(colour(c), 0x0080_8080);
    c.a = 1.0;
    c.r = 1.0;
    assert_eq!(colour(c), 0x0000_00FF);
  }
}
