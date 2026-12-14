//! A PDF writer of Dovetail's own (D0034): PDF 1.7 with a cross-reference
//! table, pages of paths, text, images and links, and TrueType fonts
//! embedded as subsets with a `ToUnicode` map, so text can be selected and
//! searched.
//!
//! Fonts that cannot be embedded, because their licence forbids it or
//! their outlines are CFF, are drawn as outlines instead.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use dovetail_core::{Color, Size};

use crate::error::PdfError;
use dovetail_image::path::{Cap, Join, Path, Segment, Stroke};
use dovetail_image::raster::FillRule;

use crate::page::{Command, GlyphRun, Page, PrintDocument, PrintImage};
use crate::subset::{self, Subset};

/// How a PDF is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdfOptions {
  /// Compress streams with deflate. Off only to read the output by eye.
  pub compress: bool,
}

impl Default for PdfOptions {
  fn default() -> PdfOptions {
    PdfOptions { compress: true }
  }
}

/// Writes `doc` as a PDF.
///
/// Two blank pages, read back with [`PdfReader`](crate::testing::PdfReader):
///
/// ```
/// use dovetail_print::testing::PdfReader;
/// use dovetail_print::{
///   DrawnPages, PageCanvas, PageSetup, Paper, render, write_pdf,
/// };
///
/// let blank = DrawnPages::new(
///   |_: &PageSetup| 2,
///   |_: usize, _: &PageSetup, _: &mut PageCanvas| {},
/// );
/// let doc = render(&blank, &PageSetup::new(Paper::Letter), "Blank");
/// let pdf = write_pdf(&doc);
/// assert!(pdf.starts_with(b"%PDF"));
/// let reader = PdfReader::new(&pdf).unwrap();
/// assert_eq!(reader.page_count(), 2);
/// assert_eq!(reader.title().as_deref(), Some("Blank"));
/// ```
pub fn write_pdf(doc: &PrintDocument) -> Vec<u8> {
  write_pdf_with(doc, PdfOptions::default(), &mut |_| true).unwrap_or_default()
}

/// Writes `doc` as a PDF to `out`, as [`write_pdf_with`] does.
///
/// # Errors
///
/// [`PdfError::Cancelled`] when `progress` returns false, and
/// [`PdfError::Io`] when `out` cannot be written. `out` may then hold part
/// of the PDF.
pub fn write_pdf_to(
  doc: &PrintDocument,
  out: &mut dyn std::io::Write,
  options: PdfOptions,
  progress: &mut dyn FnMut(usize) -> bool,
) -> Result<(), PdfError> {
  let bytes = write_pdf_with(doc, options, progress)?;
  out.write_all(&bytes)?;
  Ok(())
}

/// Writes `doc` as a PDF with `options`. `progress` is told how many pages
/// are written, and stops the writing when it returns false.
///
/// # Errors
///
/// [`PdfError::Cancelled`] when `progress` returns false.
pub fn write_pdf_with(
  doc: &PrintDocument,
  options: PdfOptions,
  progress: &mut dyn FnMut(usize) -> bool,
) -> Result<Vec<u8>, PdfError> {
  let mut w = Writer {
    objects: Vec::new(),
    compress: options.compress,
  };
  let root = w.reserve();
  let pages_id = w.reserve();

  // Each embeddable font's glyphs, and the text each shows.
  let mut fonts: BTreeMap<u64, FontUse> = BTreeMap::new();
  for page in &doc.pages {
    for c in &page.commands {
      if let Command::Glyphs(run) = c {
        let entry = fonts
          .entry(run.font.id())
          .or_insert_with(|| FontUse {
            embed: subset::embeddable(run.font.font()),
            run: run.clone(),
            text: BTreeMap::new(),
            subset: None,
            object: 0,
          });
        if entry.embed {
          for g in &run.glyphs {
            let t = entry.text.entry(g.id).or_default();
            if t.is_empty() {
              t.clone_from(&g.text);
            }
          }
        }
      }
    }
  }
  for (n, (_, f)) in fonts.iter_mut().enumerate() {
    if f.embed {
      let used: BTreeSet<u16> = f.text.keys().copied().collect();
      f.subset = subset::subset(f.run.font.font(), &used);
      if let Some(s) = &f.subset {
        f.object = write_font(&mut w, n, f, s);
      }
    }
  }

  // Images, each written once.
  let mut images: BTreeMap<u64, usize> = BTreeMap::new();
  let mut page_ids = Vec::new();
  for (p, page) in doc.pages.iter().enumerate() {
    let mut used_images = BTreeSet::new();
    let mut used_fonts = BTreeSet::new();
    let mut alphas: BTreeMap<u32, usize> = BTreeMap::new();
    let mut links = Vec::new();
    let content = page_content(
      page,
      &fonts,
      &mut |image: &PrintImage| {
        let id = *images
          .entry(image.id())
          .or_insert_with(|| write_image(&mut w, image));
        used_images.insert(id);
        id
      },
      &mut used_fonts,
      &mut alphas,
      &mut links,
    );
    let contents = w.stream("", content.as_bytes());
    let mut resources = String::new();
    if !used_fonts.is_empty() {
      resources += "/Font << ";
      for id in &used_fonts {
        let f = &fonts[id];
        let _ = write!(resources, "/F{id} {} 0 R ", f.object);
      }
      resources += ">> ";
    }
    if !used_images.is_empty() {
      resources += "/XObject << ";
      for id in &used_images {
        let _ = write!(resources, "/Im{id} {id} 0 R ");
      }
      resources += ">> ";
    }
    if !alphas.is_empty() {
      resources += "/ExtGState << ";
      for (bits, n) in &alphas {
        let a = num(f32::from_bits(*bits));
        let _ = write!(resources, "/GS{n} << /ca {a} /CA {a} >> ");
      }
      resources += ">> ";
    }
    let Size { width: pw, height: ph } = page.size;
    let mut annots = String::new();
    for (r, url) in links {
      let link = w.add(format!(
        "<< /Type /Annot /Subtype /Link /Rect [{} {} {} {}] /Border [0 0 0] \
         /A << /S /URI /URI ({}) >> >>",
        num(r.x),
        num(ph - (r.y + r.height)),
        num(r.x + r.width),
        num(ph - r.y),
        uri(&url)
      ));
      let _ = write!(annots, "{link} 0 R ");
    }
    let annots = if annots.is_empty() {
      String::new()
    } else {
      format!(" /Annots [{annots}]")
    };
    page_ids.push(w.add(format!(
      "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {} {}] \
       /Resources << {resources}>> /Contents {contents} 0 R{annots} >>",
      num(pw),
      num(ph)
    )));
    if !progress(p + 1) {
      return Err(PdfError::Cancelled);
    }
  }
  let kids: String = page_ids
    .iter()
    .map(|id| format!("{id} 0 R "))
    .collect();
  w.set(
    pages_id,
    format!(
      "<< /Type /Pages /Kids [{kids}] /Count {} >>",
      page_ids.len()
    ),
  );
  w.set(
    root,
    format!(
      "<< /Type /Catalog /Pages {pages_id} 0 R \
       /ViewerPreferences << /DisplayDocTitle true >> >>"
    ),
  );
  let mut info = format!(
    "<< /Title {} /Producer {}",
    text_string(&doc.title),
    text_string("Dovetail UI")
  );
  if let Some(author) = &doc.author {
    let _ = write!(info, " /Author {}", text_string(author));
  }
  info += " >>";
  let info = w.add(info);
  Ok(w.finish(root, info))
}

/// One font's use in the document.
struct FontUse {
  /// It can be embedded.
  embed: bool,
  /// A run in it, for its font and to draw outlines.
  run: GlyphRun,
  /// Each glyph used and the text it shows.
  text: BTreeMap<u16, String>,
  subset: Option<Subset>,
  /// Its font object, once written.
  object: usize,
}

struct Writer {
  objects: Vec<Vec<u8>>,
  compress: bool,
}

impl Writer {
  /// Reserves an object's number, to fill in later.
  fn reserve(&mut self) -> usize {
    self.objects.push(Vec::new());
    self.objects.len()
  }

  fn set(
    &mut self,
    id: usize,
    body: impl Into<Vec<u8>>,
  ) {
    self.objects[id - 1] = body.into();
  }

  fn add(
    &mut self,
    body: impl Into<Vec<u8>>,
  ) -> usize {
    let id = self.reserve();
    self.set(id, body);
    id
  }

  /// A stream object, compressed: `dict` holds its other entries.
  fn stream(
    &mut self,
    dict: &str,
    data: &[u8],
  ) -> usize {
    let (filter, body) = if self.compress {
      (
        " /Filter /FlateDecode",
        dovetail_image::deflate::compress(data),
      )
    } else {
      ("", data.to_vec())
    };
    self.raw_stream(&format!("{dict}{filter}"), body)
  }

  /// A stream object of bytes as they are.
  fn raw_stream(
    &mut self,
    dict: &str,
    body: Vec<u8>,
  ) -> usize {
    let mut out =
      format!("<< {dict} /Length {} >>\nstream\n", body.len()).into_bytes();
    out.extend(body);
    out.extend_from_slice(b"\nendstream");
    self.add(out)
  }

  fn finish(
    self,
    root: usize,
    info: usize,
  ) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in self.objects.iter().enumerate() {
      offsets.push(out.len());
      out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
      out.extend_from_slice(body);
      out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    let mut table =
      format!("xref\n0 {}\n0000000000 65535 f \n", self.objects.len() + 1);
    for o in offsets {
      let _ = writeln!(table, "{o:010} 00000 n ");
    }
    let _ = write!(
      table,
      "trailer\n<< /Size {} /Root {root} 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
      self.objects.len() + 1
    );
    out.extend_from_slice(table.as_bytes());
    out
  }
}

/// A number for a PDF, without needless digits.
fn num(v: f32) -> String {
  let v = if v.is_finite() { v } else { 0.0 };
  let s = format!("{v:.3}");
  let s = s.trim_end_matches('0').trim_end_matches('.');
  if s == "-0" { "0".into() } else { s.into() }
}

/// A text string: UTF-16 with a byte order mark, in hex.
fn text_string(text: &str) -> String {
  let mut s = String::from("<FEFF");
  for u in text.encode_utf16() {
    let _ = write!(s, "{u:04X}");
  }
  s.push('>');
  s
}

/// A web address as a PDF string: ASCII only, as the standard asks, with
/// other bytes escaped as in an address, and brackets and backslashes
/// escaped as in a string.
fn uri(url: &str) -> String {
  let mut s = String::new();
  for b in url.bytes() {
    match b {
      b'(' | b')' | b'\\' => {
        s.push('\\');
        s.push(char::from(b));
      },
      0x21..=0x7E => s.push(char::from(b)),
      _ => {
        let _ = write!(s, "%{b:02X}");
      },
    }
  }
  s
}

fn color(
  c: Color,
  op: &str,
) -> String {
  format!(
    "{} {} {} {op}\n",
    num(c.r.clamp(0.0, 1.0)),
    num(c.g.clamp(0.0, 1.0)),
    num(c.b.clamp(0.0, 1.0))
  )
}

/// A path's operators.
fn path_ops(path: &Path) -> String {
  let mut s = String::new();
  let mut at = (0.0f32, 0.0f32);
  let mut start = at;
  for seg in &path.0 {
    let _ = match *seg {
      Segment::Move(p) => {
        at = (p.x, p.y);
        start = at;
        writeln!(s, "{} {} m", num(p.x), num(p.y))
      },
      Segment::Line(p) => {
        at = (p.x, p.y);
        writeln!(s, "{} {} l", num(p.x), num(p.y))
      },
      Segment::Quad(c, p) => {
        // A quadratic curve as a cubic one.
        let a = (
          at.0 + (c.x - at.0) * 2.0 / 3.0,
          at.1 + (c.y - at.1) * 2.0 / 3.0,
        );
        let b = (p.x + (c.x - p.x) * 2.0 / 3.0, p.y + (c.y - p.y) * 2.0 / 3.0);
        at = (p.x, p.y);
        writeln!(
          s,
          "{} {} {} {} {} {} c",
          num(a.0),
          num(a.1),
          num(b.0),
          num(b.1),
          num(p.x),
          num(p.y)
        )
      },
      Segment::Cubic(a, b, p) => {
        at = (p.x, p.y);
        writeln!(
          s,
          "{} {} {} {} {} {} c",
          num(a.x),
          num(a.y),
          num(b.x),
          num(b.y),
          num(p.x),
          num(p.y)
        )
      },
      Segment::Close => {
        at = start;
        writeln!(s, "h")
      },
    };
  }
  s
}

fn stroke_style(stroke: &Stroke) -> String {
  let cap = match stroke.cap {
    Cap::Butt => 0,
    Cap::Round => 1,
    Cap::Square => 2,
  };
  let join = match stroke.join {
    Join::Miter => 0,
    Join::Round => 1,
    Join::Bevel => 2,
  };
  format!(
    "{} w {cap} J {join} j {} M\n",
    num(stroke.width),
    num(stroke.miter_limit.max(1.0))
  )
}

/// The `ToUnicode` map from new glyph numbers to text.
fn to_unicode(map: &BTreeMap<u16, String>) -> String {
  let mut s = String::from(
    "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
     /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
     /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
     1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
  );
  let entries: Vec<(&u16, &String)> = map
    .iter()
    .filter(|(_, t)| !t.is_empty())
    .collect();
  for chunk in entries.chunks(100) {
    let _ = writeln!(s, "{} beginbfchar", chunk.len());
    for (g, t) in chunk {
      let hex: String = t
        .encode_utf16()
        .map(|u| format!("{u:04X}"))
        .collect();
      let _ = writeln!(s, "<{g:04X}> <{hex}>");
    }
    s.push_str("endbfchar\n");
  }
  s.push_str(
    "endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n",
  );
  s
}

/// A glyph's advance in thousandths of the size, as the PDF's widths
/// give it.
fn advance_thousandths(
  font: &dovetail_text::Font,
  glyph: u16,
) -> f32 {
  let w = font.advance(glyph) * 1000.0 / font.units_per_em();
  (w * 1000.0).round() / 1000.0
}

/// Writes font number `n`, its subset and its maps, and gives its object.
fn write_font(
  w: &mut Writer,
  n: usize,
  f: &FontUse,
  s: &Subset,
) -> usize {
  let font = f.run.font.font();
  let units = font.units_per_em();
  let file = w.stream(&format!("/Length1 {}", s.file.len()), &s.file);
  let scale = |v: f32| (v * 1000.0 / units).round() as i32;
  let head = font.table_bytes(b"head").unwrap_or(&[]);
  let i16_at = |d: &[u8], at: usize| {
    d.get(at..at + 2)
      .map_or(0, |b| i16::from_be_bytes([b[0], b[1]]))
  };
  let bbox = [
    i16_at(head, 36),
    i16_at(head, 38),
    i16_at(head, 40),
    i16_at(head, 42),
  ];
  let hhea = font.table_bytes(b"hhea").unwrap_or(&[]);
  let (ascent, descent) = (i16_at(hhea, 4), i16_at(hhea, 6));
  // A subset's name starts with six capitals and a plus.
  let tag: String = (0..6)
    .map(|i| char::from(b'A' + ((n / 26usize.pow(i)) % 26) as u8))
    .collect();
  let family: String = font
    .family()
    .chars()
    .filter(char::is_ascii_alphanumeric)
    .collect();
  let name =
    format!("{tag}+{}", if family.is_empty() { "Font" } else { &family });
  let descriptor = w.add(format!(
    "<< /Type /FontDescriptor /FontName /{name} /Flags 4 /FontBBox [{} {} {} {}] \
     /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {file} 0 R >>",
    scale(f32::from(bbox[0])),
    scale(f32::from(bbox[1])),
    scale(f32::from(bbox[2])),
    scale(f32::from(bbox[3])),
    scale(f32::from(ascent)),
    scale(f32::from(descent)),
    scale(f32::from(ascent)),
  ));
  let widths: String = s
    .numbers
    .iter()
    .map(|(&old, &new)| {
      format!("{new} [{}]", num(advance_thousandths(font, old)))
    })
    .collect::<Vec<_>>()
    .join(" ");
  let cid = w.add(format!(
    "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} \
     /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
     /FontDescriptor {descriptor} 0 R /W [{widths}] /CIDToGIDMap /Identity >>"
  ));
  let renumbered: BTreeMap<u16, String> = f
    .text
    .iter()
    .filter_map(|(old, t)| Some((*s.numbers.get(old)?, t.clone())))
    .collect();
  let unicode = w.stream("", to_unicode(&renumbered).as_bytes());
  w.add(format!(
    "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H \
     /DescendantFonts [{cid} 0 R] /ToUnicode {unicode} 0 R >>"
  ))
}

/// The colour components and their count of a JPEG file, from its frame
/// header. `None` when there is none, or it is CMYK, which is decoded
/// instead.
fn jpeg_components(data: &[u8]) -> Option<u8> {
  let mut at = 2;
  while at + 4 <= data.len() {
    if data[at] != 0xFF {
      return None;
    }
    let marker = data[at + 1];
    let length = usize::from(u16::from_be_bytes([data[at + 2], data[at + 3]]));
    let frame =
      matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
    if frame {
      return match *data.get(at + 9)? {
        n @ (1 | 3) => Some(n),
        _ => None,
      };
    }
    at += 2 + length;
  }
  None
}

/// Writes an image, with its alpha as a soft mask, and gives its object.
fn write_image(
  w: &mut Writer,
  image: &PrintImage,
) -> usize {
  let (width, height) = image.size();
  if let Some(jpeg) = image.jpeg()
    && let Some(n) = jpeg_components(jpeg)
  {
    let space = if n == 1 { "/DeviceGray" } else { "/DeviceRGB" };
    return w.raw_stream(
      &format!(
        "/Type /XObject /Subtype /Image /Width {width} /Height {height} \
         /ColorSpace {space} /BitsPerComponent 8 /Filter /DCTDecode"
      ),
      jpeg.to_vec(),
    );
  }
  let pixels = &image.rgba().pixels();
  let (pixels, _) = pixels.as_chunks::<4>();
  let rgb: Vec<u8> = pixels
    .iter()
    .flat_map(|p| [p[0], p[1], p[2]])
    .collect();
  let mask = if pixels.iter().any(|p| p[3] != 255) {
    let alpha: Vec<u8> = pixels.iter().map(|p| p[3]).collect();
    let mask = w.stream(
      &format!(
        "/Type /XObject /Subtype /Image /Width {width} /Height {height} \
         /ColorSpace /DeviceGray /BitsPerComponent 8"
      ),
      &alpha,
    );
    format!(" /SMask {mask} 0 R")
  } else {
    String::new()
  };
  w.stream(
    &format!(
      "/Type /XObject /Subtype /Image /Width {width} /Height {height} \
       /ColorSpace /DeviceRGB /BitsPerComponent 8{mask}"
    ),
    &rgb,
  )
}

/// Sets the alpha for what comes next, through a graphics state of its
/// own. Gives the operator, or nothing when solid.
fn alpha_op(
  a: f32,
  alphas: &mut BTreeMap<u32, usize>,
) -> String {
  let a = (a.clamp(0.0, 1.0) * 1000.0).round() / 1000.0;
  if a >= 1.0 {
    return String::new();
  }
  let n = alphas.len();
  let n = *alphas.entry(a.to_bits()).or_insert(n);
  format!("/GS{n} gs\n")
}

/// A run's text operators: one `TJ` for each line of glyphs, placing each
/// glyph where Dovetail shaped it, from the font's own widths.
fn text_ops(
  run: &GlyphRun,
  font_id: u64,
  numbers: &BTreeMap<u16, u16>,
) -> String {
  let mut s = String::new();
  let font = run.font.font();
  let _ = write!(s, "BT\n/F{font_id} {} Tf\n", num(run.size));
  if run.embolden > 0.0 {
    // Filled and stroked, for synthetic bold.
    let _ = write!(
      s,
      "2 Tr {} w 1 j\n{}",
      num(run.embolden * run.size),
      color(run.color, "RG")
    );
  }
  let mut tj = String::new();
  let mut pen: Option<f32> = None;
  let mut line_y = f32::NAN;
  for g in &run.glyphs {
    let y = run.origin.y - g.y;
    if pen.is_none() || y != line_y {
      if !tj.is_empty() {
        let _ = writeln!(s, "[{tj}] TJ");
        tj.clear();
      }
      // The page's y goes down, so text's is turned up again; a slant
      // leans it.
      let _ = writeln!(
        s,
        "1 0 {} -1 {} {} Tm",
        num(run.slant),
        num(run.origin.x + g.x),
        num(y)
      );
      pen = Some(g.x);
      line_y = y;
    }
    let p = pen.unwrap_or(g.x);
    // How far the pen must move back (positive) or on (negative), in
    // thousandths of the size.
    let adjust = (p - g.x) * 1000.0 / run.size;
    if adjust.abs() > 0.001 {
      tj.push_str(&num(adjust));
    }
    let code = numbers.get(&g.id).copied().unwrap_or(0);
    let _ = write!(tj, "<{code:04X}>");
    pen = Some(g.x + advance_thousandths(font, g.id) * run.size / 1000.0);
  }
  if !tj.is_empty() {
    let _ = writeln!(s, "[{tj}] TJ");
  }
  s.push_str("ET\n");
  s
}

/// A page's content stream.
fn page_content(
  page: &Page,
  fonts: &BTreeMap<u64, FontUse>,
  image_object: &mut dyn FnMut(&PrintImage) -> usize,
  used_fonts: &mut BTreeSet<u64>,
  alphas: &mut BTreeMap<u32, usize>,
  links: &mut Vec<(dovetail_layout::Rect, String)>,
) -> String {
  // The page's y goes down from the top, as Dovetail's does.
  let mut s = format!("1 0 0 -1 0 {} cm\n", num(page.size.height));
  for c in &page.commands {
    match c {
      Command::Save => s += "q\n",
      Command::Restore => s += "Q\n",
      Command::Transform(t) => {
        let [a, b, c, d, e, f] = t.0;
        let _ = writeln!(
          s,
          "{} {} {} {} {} {} cm",
          num(a),
          num(b),
          num(c),
          num(d),
          num(e),
          num(f)
        );
      },
      Command::Clip { path, rule } => {
        s += &path_ops(path);
        s += if *rule == FillRule::EvenOdd {
          "W* n\n"
        } else {
          "W n\n"
        };
      },
      Command::Fill { path, rule, color: c } => {
        s += "q\n";
        s += &alpha_op(c.a, alphas);
        s += &color(*c, "rg");
        s += &path_ops(path);
        s += if *rule == FillRule::EvenOdd {
          "f*\n"
        } else {
          "f\n"
        };
        s += "Q\n";
      },
      Command::Stroke { path, stroke, color: c } => {
        s += "q\n";
        s += &alpha_op(c.a, alphas);
        s += &color(*c, "RG");
        s += &stroke_style(stroke);
        s += &path_ops(path);
        s += "S\nQ\n";
      },
      Command::Glyphs(run) => {
        s += "q\n";
        s += &alpha_op(run.color.a, alphas);
        s += &color(run.color, "rg");
        match fonts
          .get(&run.font.id())
          .and_then(|f| f.subset.as_ref())
        {
          Some(subset) => {
            used_fonts.insert(run.font.id());
            s += &text_ops(run, run.font.id(), &subset.numbers);
          },
          // A font that cannot be embedded is drawn as outlines.
          None => {
            for g in &run.glyphs {
              s += &path_ops(&run.glyph_path(g));
            }
            if run.embolden > 0.0 {
              s += &color(run.color, "RG");
              let _ = writeln!(s, "{} w 1 j", num(run.embolden * run.size));
              s += "B\n";
            } else {
              s += "f\n";
            }
          },
        }
        s += "Q\n";
      },
      Command::Image { image, rect, opacity } => {
        let id = image_object(image);
        let _ = writeln!(
          s,
          "q\n{}{} 0 0 {} {} {} cm /Im{id} Do\nQ",
          alpha_op(*opacity, alphas),
          num(rect.width),
          num(-rect.height),
          num(rect.x),
          num(rect.y + rect.height),
        );
      },
      Command::Link { rect, url } => links.push((*rect, url.clone())),
    }
  }
  s
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn numbers_and_strings() {
    assert_eq!(num(1.0), "1");
    assert_eq!(num(-0.0001), "0");
    assert_eq!(num(2.5), "2.5");
    assert_eq!(text_string("Aé"), "<FEFF004100E9>");
    assert_eq!(uri("https://a.b/(x) é"), "https://a.b/\\(x\\)%20%C3%A9");
  }

  #[test]
  fn jpeg_frames_are_found() {
    // SOI, an APP0 of length 4, then SOF0 with 3 components.
    let data = [
      0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x11,
      0x08, 0x00, 0x10, 0x00, 0x10, 0x03,
    ];
    assert_eq!(jpeg_components(&data), Some(3));
  }
}
