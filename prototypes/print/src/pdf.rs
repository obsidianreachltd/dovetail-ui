//! A PDF writer of Dovetail's own (M24 prototype, D0034): PDF 1.7 with a
//! cross-reference table, pages of paths, text and images, and TrueType
//! fonts embedded as subsets with a `ToUnicode` map, so text can be
//! selected and searched.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use dovetail_desktop::prototype_print::PathPart;

use crate::deflate;
use crate::page::{Document, Item, Run};
use crate::sfnt::Sfnt;

/// How streams are compressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compression {
  None,
  Stored,
  Fixed,
}

/// What was written, for the measurements.
#[derive(Debug, Default)]
pub struct Written {
  pub bytes: Vec<u8>,
  /// Each stream's name, raw size and written size.
  pub streams: Vec<(String, usize, usize)>,
  /// Fonts drawn as outlines because their licence forbids embedding.
  pub outlined_fonts: Vec<String>,
}

struct Writer {
  objects: Vec<Vec<u8>>,
  compression: Compression,
  streams: Vec<(String, usize, usize)>,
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

  /// A stream object: `dict` holds its other entries.
  fn stream(
    &mut self,
    name: &str,
    dict: &str,
    data: &[u8],
  ) -> usize {
    let (filter, body) = match self.compression {
      Compression::None => ("", data.to_vec()),
      Compression::Stored => (
        " /Filter /FlateDecode",
        deflate::zlib(data, deflate::stored(data)),
      ),
      Compression::Fixed => (
        " /Filter /FlateDecode",
        deflate::zlib(data, deflate::fixed(data)),
      ),
    };
    self
      .streams
      .push((name.to_owned(), data.len(), body.len()));
    let mut out =
      format!("<< {dict}{filter} /Length {} >>\nstream\n", body.len())
        .into_bytes();
    out.extend(body);
    out.extend_from_slice(b"\nendstream");
    self.add(out)
  }

  fn finish(
    self,
    root: usize,
    info: usize,
  ) -> (Vec<u8>, Vec<(String, usize, usize)>) {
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
    (out, self.streams)
  }
}

/// A number for a content stream, without needless digits.
fn n(v: f32) -> String {
  let s = format!("{v:.3}");
  let s = s.trim_end_matches('0').trim_end_matches('.');
  if s == "-0" { "0".into() } else { s.into() }
}

fn colour(
  rgb: [u8; 3],
  op: &str,
) -> String {
  format!(
    "{} {} {} {op}\n",
    n(f32::from(rgb[0]) / 255.0),
    n(f32::from(rgb[1]) / 255.0),
    n(f32::from(rgb[2]) / 255.0)
  )
}

fn path(parts: &[PathPart]) -> String {
  let mut s = String::new();
  for part in parts {
    let _ = match *part {
      PathPart::Move((x, y)) => writeln!(s, "{} {} m", n(x), n(y)),
      PathPart::Line((x, y)) => writeln!(s, "{} {} l", n(x), n(y)),
      PathPart::Cubic(a, b, c) => {
        writeln!(
          s,
          "{} {} {} {} {} {} c",
          n(a.0),
          n(a.1),
          n(b.0),
          n(b.1),
          n(c.0),
          n(c.1)
        )
      },
      PathPart::Close => writeln!(s, "h"),
    };
  }
  s
}

/// Text as a PDF string in UTF-16BE hex, for `ToUnicode`.
fn utf16_hex(text: &str) -> String {
  text
    .encode_utf16()
    .map(|u| format!("{u:04X}"))
    .collect()
}

/// A `ToUnicode` map from glyph numbers to text.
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
      let _ = writeln!(s, "<{g:04X}> <{}>", utf16_hex(t));
    }
    s.push_str("endbfchar\n");
  }
  s.push_str(
    "endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n",
  );
  s
}

/// A run's text operators: one `TJ` that places each glyph where Dovetail
/// shaped it, from the font's own widths.
fn text_run(
  run: &Run,
  font: &Sfnt<'_>,
) -> String {
  let mut s = String::new();
  let units = f32::from(font.units_per_em());
  let rgb = colour(run.rgb, "rg");
  // The page's y goes down; text's must go up again.
  let _ = write!(s, "BT\n{rgb}/F{} {} Tf\n", run.font, n(run.size));
  let mut tj = String::new();
  let mut pen: Option<f32> = None;
  let mut line_y = f32::NAN;
  for g in &run.glyphs {
    let y = run.origin.1 - g.y;
    if pen.is_none() || y != line_y {
      if !tj.is_empty() {
        let _ = writeln!(s, "[{tj}] TJ");
        tj.clear();
      }
      let _ = writeln!(s, "1 0 0 -1 {} {} Tm", n(run.origin.0 + g.x), n(y));
      pen = Some(g.x);
      line_y = y;
    }
    let p = pen.unwrap_or(g.x);
    // How far the pen must move back (positive) or on (negative), in
    // thousandths of the size.
    let adjust = (p - g.x) * 1000.0 / run.size;
    if adjust.abs() > 0.01 {
      tj.push_str(&n(adjust));
    }
    let _ = write!(tj, "<{:04X}>", g.id);
    pen = Some(g.x + f32::from(font.advance(g.id)) * run.size / units);
  }
  if !tj.is_empty() {
    let _ = writeln!(s, "[{tj}] TJ");
  }
  s.push_str("ET\n");
  s
}

/// Writes `doc` as a PDF titled `title`.
pub fn write(
  doc: &Document,
  title: &str,
  compression: Compression,
) -> Written {
  let mut w = Writer {
    objects: Vec::new(),
    compression,
    streams: Vec::new(),
  };
  let root = w.reserve();
  let pages_id = w.reserve();
  let sfnts: Vec<Option<Sfnt<'_>>> = doc
    .fonts
    .iter()
    .map(|f| Sfnt::new(&f.bytes))
    .collect();
  let embeddable: Vec<bool> = sfnts
    .iter()
    .map(|s| {
      s.as_ref()
        .is_some_and(|s| s.embeddable() && s.table(b"glyf").is_some())
    })
    .collect();
  let mut outlined_fonts = Vec::new();
  for (i, f) in doc.fonts.iter().enumerate() {
    if !embeddable[i] {
      outlined_fonts.push(f.family.clone());
    }
  }

  // Each font's glyphs and their text.
  let mut used: Vec<BTreeMap<u16, String>> =
    vec![BTreeMap::new(); doc.fonts.len()];
  for page in &doc.pages {
    for item in &page.items {
      if let Item::Text(run) = item {
        for g in &run.glyphs {
          let entry = used[run.font].entry(g.id).or_default();
          if entry.is_empty() {
            entry.clone_from(&g.text);
          }
        }
      }
    }
  }

  // The fonts.
  let mut font_ids = BTreeMap::new();
  for (i, f) in doc.fonts.iter().enumerate() {
    let (Some(sfnt), true) = (&sfnts[i], embeddable[i]) else {
      continue;
    };
    if used[i].is_empty() {
      continue;
    }
    let ids: BTreeSet<u16> = used[i].keys().copied().collect();
    let Some(subset) = sfnt.subset(&ids) else {
      continue;
    };
    let file = w.stream(
      &format!("font {}", f.family),
      &format!("/Length1 {}", subset.len()),
      &subset,
    );
    let units = f32::from(sfnt.units_per_em());
    let scale = |v: i16| (f32::from(v) * 1000.0 / units).round() as i32;
    let b = sfnt.bounds();
    let (ascent, descent) = sfnt.ascent_descent();
    // A subset's name starts with six capitals and a plus.
    let name = format!(
      "DOVTL{}+{}",
      char::from(b'A' + i as u8),
      f.family.replace(' ', "")
    );
    let descriptor = w.add(format!(
      "<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [{} {} {} {}] \
       /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {file} 0 R >>",
      scale(b[0]),
      scale(b[1]),
      scale(b[2]),
      scale(b[3]),
      scale(ascent),
      scale(descent),
      scale(ascent),
    ));
    let widths: String = ids
      .iter()
      .map(|&g| {
        format!(
          "{g} [{}]",
          (f32::from(sfnt.advance(g)) * 1000.0 / units).round()
        )
      })
      .collect::<Vec<_>>()
      .join(" ");
    let cid = w.add(format!(
      "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} \
       /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
       /FontDescriptor {descriptor} 0 R /W [{widths}] /CIDToGIDMap /Identity >>"
    ));
    let cmap = to_unicode(&used[i]);
    let unicode =
      w.stream(&format!("ToUnicode {}", f.family), "", cmap.as_bytes());
    let font = w.add(format!(
      "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H \
       /DescendantFonts [{cid} 0 R] /ToUnicode {unicode} 0 R >>"
    ));
    font_ids.insert(i, font);
  }

  // The pages.
  let mut page_ids = Vec::new();
  let (pw, ph) = doc.size;
  for (p, page) in doc.pages.iter().enumerate() {
    // The page's y goes down from the top, as Dovetail's does.
    let mut content = format!("1 0 0 -1 0 {} cm\n", n(ph));
    let mut images = Vec::new();
    for item in &page.items {
      match item {
        Item::Fill { path: parts, rgb } => {
          content += &colour(*rgb, "rg");
          content += &path(parts);
          content += "f\n";
        },
        Item::Stroke { path: parts, width, rgb } => {
          content += &colour(*rgb, "RG");
          content += &format!("{} w\n", n(*width));
          content += &path(parts);
          content += "S\n";
        },
        Item::Text(run) => {
          match (&sfnts[run.font], font_ids.contains_key(&run.font)) {
            (Some(sfnt), true) => content += &text_run(run, sfnt),
            // A font that cannot be embedded is drawn as outlines.
            _ => {
              content += &colour(run.rgb, "rg");
              for g in &run.glyphs {
                content += &path(&doc.glyph_path(run, g));
              }
              content += "f\n";
            },
          }
        },
        Item::Image {
          rect: (x, y, iw, ih),
          width,
          height,
          rgba,
        } => {
          let rgb: Vec<u8> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
          let alpha: Vec<u8> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .collect();
          let mask = w.stream(
            "image alpha",
            &format!("/Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceGray /BitsPerComponent 8"),
            &alpha,
          );
          let image = w.stream(
            "image",
            &format!(
              "/Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask {mask} 0 R"
            ),
            &rgb,
          );
          images.push(image);
          content += &format!(
            "q {} 0 0 {} {} {} cm /Im{} Do Q\n",
            n(*iw),
            n(-*ih),
            n(*x),
            n(*y + *ih),
            images.len() - 1
          );
        },
      }
    }
    let contents =
      w.stream(&format!("page {} content", p + 1), "", content.as_bytes());
    let fonts: String = font_ids
      .iter()
      .map(|(i, id)| format!("/F{i} {id} 0 R "))
      .collect();
    let xobjects: String = images
      .iter()
      .enumerate()
      .map(|(i, id)| format!("/Im{i} {id} 0 R "))
      .collect();
    let page_id = w.add(format!(
      "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 {} {}] \
       /Resources << /Font << {fonts}>> /XObject << {xobjects}>> >> /Contents {contents} 0 R >>",
      n(pw),
      n(ph)
    ));
    page_ids.push(page_id);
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
  w.set(root, format!("<< /Type /Catalog /Pages {pages_id} 0 R >>"));
  let title: String = title
    .chars()
    .filter(|c| !"()\\".contains(*c))
    .collect();
  let info = w.add(format!(
    "<< /Title ({title}) /Producer (Dovetail print prototype) >>"
  ));
  let (bytes, streams) = w.finish(root, info);
  Written { bytes, streams, outlined_fonts }
}

/// Checks a PDF's cross-reference table: each object starts where the
/// table says. Gives the number of objects.
pub fn check_xref(pdf: &[u8]) -> Result<usize, String> {
  // Positions are in bytes; only the table at the end is read as text.
  let at = pdf
    .windows(9)
    .rposition(|w| w == b"startxref")
    .ok_or("no startxref")?;
  let tail =
    std::str::from_utf8(&pdf[at + 9..]).map_err(|_| "a bad trailer")?;
  let start: usize = tail
    .split_whitespace()
    .next()
    .and_then(|t| t.parse().ok())
    .ok_or("no startxref number")?;
  let table = pdf
    .get(start..at)
    .ok_or("startxref past the end")?;
  let table = std::str::from_utf8(table).map_err(|_| "a bad xref table")?;
  let mut lines = table.lines().skip(1);
  let count: usize = lines
    .next()
    .and_then(|l| l.split_whitespace().nth(1))
    .and_then(|c| c.parse().ok())
    .ok_or("no xref count")?;
  for (i, line) in lines.skip(1).take(count - 1).enumerate() {
    let offset: usize = line
      .get(..10)
      .and_then(|o| o.parse().ok())
      .ok_or("a bad xref line")?;
    let expected = format!("{} 0 obj", i + 1);
    if !pdf
      .get(offset..)
      .is_some_and(|t| t.starts_with(expected.as_bytes()))
    {
      return Err(format!("object {} is not at {offset}", i + 1));
    }
  }
  Ok(count - 1)
}
