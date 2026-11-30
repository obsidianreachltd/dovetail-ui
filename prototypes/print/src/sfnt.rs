//! TrueType font files, as PDF needs them (M24 prototype, D0034): their
//! tables, whether their licence lets them be embedded, whether they have
//! CFF outlines, and a subset holding only the glyphs used.
//!
//! The subset keeps every glyph's number, so a PDF can map its glyph
//! numbers straight to the font's (`/CIDToGIDMap /Identity`). Glyphs that
//! are not used are left empty: they cost a `loca` entry each, and nothing
//! in `glyf`.

use std::collections::BTreeSet;

fn u16_at(
  d: &[u8],
  at: usize,
) -> Option<u16> {
  Some(u16::from_be_bytes([*d.get(at)?, *d.get(at + 1)?]))
}

fn u32_at(
  d: &[u8],
  at: usize,
) -> Option<u32> {
  Some(u32::from_be_bytes([
    *d.get(at)?,
    *d.get(at + 1)?,
    *d.get(at + 2)?,
    *d.get(at + 3)?,
  ]))
}

/// What kind of font file a file is, from its first four bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
  TrueType,
  Cff,
  Collection,
  Other,
}

pub fn kind(start: &[u8]) -> Kind {
  match start.get(..4) {
    Some([0, 1, 0, 0] | b"true") => Kind::TrueType,
    Some(b"OTTO") => Kind::Cff,
    Some(b"ttcf") => Kind::Collection,
    _ => Kind::Other,
  }
}

/// A font file's tables.
pub struct Sfnt<'a> {
  data: &'a [u8],
  tables: Vec<([u8; 4], usize, usize)>,
}

impl<'a> Sfnt<'a> {
  /// Reads a single font file (not a collection).
  pub fn new(data: &'a [u8]) -> Option<Sfnt<'a>> {
    let count = usize::from(u16_at(data, 4)?);
    let mut tables = Vec::new();
    for i in 0..count {
      let r = 12 + i * 16;
      let tag = data.get(r..r + 4)?.try_into().ok()?;
      let offset = u32_at(data, r + 8)? as usize;
      let length = u32_at(data, r + 12)? as usize;
      data.get(offset..offset + length)?;
      tables.push((tag, offset, length));
    }
    Some(Sfnt { data, tables })
  }

  pub fn table(
    &self,
    tag: &[u8; 4],
  ) -> Option<&'a [u8]> {
    self
      .tables
      .iter()
      .find(|(t, ..)| t == tag)
      .map(|&(_, o, l)| &self.data[o..o + l])
  }

  /// Whether the licence lets the font be embedded in a document: `OS/2`'s
  /// `fsType` must not say "restricted licence" alone.
  pub fn embeddable(&self) -> bool {
    let fs_type = self
      .table(b"OS/2")
      .and_then(|t| u16_at(t, 8))
      .unwrap_or(0);
    fs_type & 0x000F != 0x0002
  }

  /// The font's units to an em.
  pub fn units_per_em(&self) -> u16 {
    self
      .table(b"head")
      .and_then(|t| u16_at(t, 18))
      .unwrap_or(1000)
  }

  /// The font's bounding box in its units: x and y, smallest then largest.
  pub fn bounds(&self) -> [i16; 4] {
    let head = self.table(b"head").unwrap_or(&[]);
    let at = |i| u16_at(head, i).unwrap_or(0) as i16;
    [at(36), at(38), at(40), at(42)]
  }

  /// The font's ascender and descender, from `hhea`.
  pub fn ascent_descent(&self) -> (i16, i16) {
    let hhea = self.table(b"hhea").unwrap_or(&[]);
    (
      u16_at(hhea, 4).unwrap_or(0) as i16,
      u16_at(hhea, 6).unwrap_or(0) as i16,
    )
  }

  /// Each glyph's advance, in the font's units.
  pub fn advance(
    &self,
    glyph: u16,
  ) -> u16 {
    let metrics = self
      .table(b"hhea")
      .and_then(|t| u16_at(t, 34))
      .unwrap_or(1)
      .max(1);
    let hmtx = self.table(b"hmtx").unwrap_or(&[]);
    let i = usize::from(glyph.min(metrics - 1));
    u16_at(hmtx, i * 4).unwrap_or(0)
  }

  fn glyph_count(&self) -> usize {
    usize::from(
      self
        .table(b"maxp")
        .and_then(|t| u16_at(t, 4))
        .unwrap_or(0),
    )
  }

  /// Where each glyph's outline is in `glyf`: one more than there are
  /// glyphs.
  fn locations(&self) -> Option<Vec<usize>> {
    let long = self.table(b"head").and_then(|t| u16_at(t, 50))? == 1;
    let loca = self.table(b"loca")?;
    (0..=self.glyph_count())
      .map(|i| {
        if long {
          u32_at(loca, i * 4).map(|v| v as usize)
        } else {
          u16_at(loca, i * 2).map(|v| usize::from(v) * 2)
        }
      })
      .collect()
  }

  /// A font file with only `used`'s outlines, and the parts of any
  /// composite glyph among them. `None` for fonts without `glyf`.
  pub fn subset(
    &self,
    used: &BTreeSet<u16>,
  ) -> Option<Vec<u8>> {
    let glyf = self.table(b"glyf")?;
    let locations = self.locations()?;
    let outline =
      |g: usize| glyf.get(*locations.get(g)?..*locations.get(g + 1)?);
    // The glyphs to keep: those used, glyph 0, and every part of a
    // composite glyph, however deep.
    let mut keep: BTreeSet<u16> = used.iter().copied().chain([0]).collect();
    let mut todo: Vec<u16> = keep.iter().copied().collect();
    while let Some(g) = todo.pop() {
      let Some(o) = outline(usize::from(g)) else {
        continue;
      };
      if o.len() < 10 || (u16_at(o, 0)? as i16) >= 0 {
        continue;
      }
      let mut at = 10;
      loop {
        let flags = u16_at(o, at)?;
        let part = u16_at(o, at + 2)?;
        if keep.insert(part) {
          todo.push(part);
        }
        at += 4 + if flags & 0x0001 != 0 { 4 } else { 2 };
        at += if flags & 0x0008 != 0 {
          2
        } else if flags & 0x0040 != 0 {
          4
        } else if flags & 0x0080 != 0 {
          8
        } else {
          0
        };
        if flags & 0x0020 == 0 {
          break;
        }
      }
    }
    let mut new_glyf = Vec::new();
    let mut new_loca = Vec::new();
    for g in 0..self.glyph_count() {
      new_loca.extend_from_slice(&(new_glyf.len() as u32).to_be_bytes());
      if keep.contains(&(g as u16)) {
        new_glyf.extend_from_slice(outline(g)?);
        while new_glyf.len() % 4 != 0 {
          new_glyf.push(0);
        }
      }
    }
    new_loca.extend_from_slice(&(new_glyf.len() as u32).to_be_bytes());
    let mut head = self.table(b"head")?.to_vec();
    // Long offsets in loca, and no file checksum adjustment.
    head
      .get_mut(50..52)?
      .copy_from_slice(&1u16.to_be_bytes());
    head.get_mut(8..12)?.copy_from_slice(&[0; 4]);
    let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
      (*b"glyf", new_glyf),
      (*b"head", head),
      (*b"loca", new_loca),
    ];
    for tag in [
      b"cvt ", b"fpgm", b"hhea", b"hmtx", b"maxp", b"prep",
    ] {
      if let Some(t) = self.table(tag) {
        tables.push((*tag, t.to_vec()));
      }
    }
    tables.sort_by_key(|(tag, _)| *tag);
    Some(write(&tables))
  }
}

/// A font file from its tables, sorted by tag.
fn write(tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
  let n = tables.len() as u16;
  let power = 1u16 << (15 - n.leading_zeros());
  let mut out = Vec::new();
  out.extend_from_slice(&[0, 1, 0, 0]);
  out.extend_from_slice(&n.to_be_bytes());
  out.extend_from_slice(&(power * 16).to_be_bytes());
  out.extend_from_slice(&(power.trailing_zeros() as u16).to_be_bytes());
  out.extend_from_slice(&(n * 16 - power * 16).to_be_bytes());
  let mut offset = 12 + tables.len() * 16;
  for (tag, data) in tables {
    let sum = data
      .chunks(4)
      .map(|c| {
        let mut w = [0u8; 4];
        w[..c.len()].copy_from_slice(c);
        u32::from_be_bytes(w)
      })
      .fold(0u32, u32::wrapping_add);
    out.extend_from_slice(tag);
    out.extend_from_slice(&sum.to_be_bytes());
    out.extend_from_slice(&(offset as u32).to_be_bytes());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    offset += data.len().div_ceil(4) * 4;
  }
  for (_, data) in tables {
    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
      out.push(0);
    }
  }
  out
}
