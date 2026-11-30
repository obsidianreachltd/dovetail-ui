//! TrueType fonts as a PDF needs them (D0034): whether their licence lets
//! them be embedded, and a subset holding only the glyphs used, numbered
//! again from 1 with glyph 0 kept.

use std::collections::{BTreeMap, BTreeSet};

use dovetail_text::Font;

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

/// Whether `font` can go into a PDF as a TrueType subset: its licence
/// allows embedding (`OS/2`'s `fsType` does not say "restricted licence"
/// alone), and it has TrueType outlines.
pub fn embeddable(font: &Font) -> bool {
  let fs_type = font
    .table_bytes(b"OS/2")
    .and_then(|t| u16_at(t, 8))
    .unwrap_or(0);
  fs_type & 0x000F != 0x0002
    && !font.is_cff()
    && font.table_bytes(b"glyf").is_some()
    && font.table_bytes(b"loca").is_some()
}

/// A subset of a font: its file, and each glyph used with its new number.
#[derive(Clone, Debug, PartialEq)]
pub struct Subset {
  /// The font file.
  pub file: Vec<u8>,
  /// Each glyph's new number, from its number in the font.
  pub numbers: BTreeMap<u16, u16>,
}

/// Each glyph's place in `glyf`, one more than there are glyphs.
fn locations(font: &Font) -> Option<Vec<usize>> {
  let long = u16_at(font.table_bytes(b"head")?, 50)? == 1;
  let loca = font.table_bytes(b"loca")?;
  (0..=usize::from(font.glyph_count()))
    .map(|i| {
      if long {
        u32_at(loca, i * 4).map(|v| v as usize)
      } else {
        u16_at(loca, i * 2).map(|v| usize::from(v) * 2)
      }
    })
    .collect()
}

/// The parts of a composite glyph: where each part's glyph number is in
/// its outline, and the number. Empty for a simple glyph.
fn parts(outline: &[u8]) -> Vec<(usize, u16)> {
  let mut out = Vec::new();
  if outline.len() < 10 || u16_at(outline, 0).is_none_or(|n| (n as i16) >= 0) {
    return out;
  }
  let mut at = 10;
  while let (Some(flags), Some(glyph)) =
    (u16_at(outline, at), u16_at(outline, at + 2))
  {
    out.push((at + 2, glyph));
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
  out
}

/// A font file with only the glyphs in `used`, glyph 0, and the parts of
/// any composite glyph among them, numbered again in order from 0. `None`
/// for fonts that are not TrueType.
pub fn subset(
  font: &Font,
  used: &BTreeSet<u16>,
) -> Option<Subset> {
  let glyf = font.table_bytes(b"glyf")?;
  let places = locations(font)?;
  let outline = |g: u16| {
    let g = usize::from(g);
    glyf.get(*places.get(g)?..*places.get(g + 1)?)
  };
  // The glyphs to keep, however deep composite glyphs go.
  let mut keep: BTreeSet<u16> = used
    .iter()
    .copied()
    .filter(|&g| g < font.glyph_count())
    .chain([0])
    .collect();
  let mut todo: Vec<u16> = keep.iter().copied().collect();
  while let Some(g) = todo.pop() {
    for (_, part) in parts(outline(g).unwrap_or(&[])) {
      if part < font.glyph_count() && keep.insert(part) {
        todo.push(part);
      }
    }
  }
  let numbers: BTreeMap<u16, u16> = keep
    .iter()
    .enumerate()
    .map(|(new, &old)| (old, new as u16))
    .collect();

  // The outlines, with composite glyphs' parts numbered again.
  let mut new_glyf = Vec::new();
  let mut new_loca = Vec::new();
  for &old in &keep {
    new_loca.extend_from_slice(&(new_glyf.len() as u32).to_be_bytes());
    let mut o = outline(old)?.to_vec();
    for (at, part) in parts(&o) {
      let n = numbers.get(&part).copied().unwrap_or(0);
      o[at..at + 2].copy_from_slice(&n.to_be_bytes());
    }
    new_glyf.extend(o);
    while new_glyf.len() % 4 != 0 {
      new_glyf.push(0);
    }
  }
  new_loca.extend_from_slice(&(new_glyf.len() as u32).to_be_bytes());

  // Every glyph gets a full metric: its advance and left side bearing.
  let hhea = font.table_bytes(b"hhea")?;
  let hmtx = font.table_bytes(b"hmtx").unwrap_or(&[]);
  let long_metrics = usize::from(u16_at(hhea, 34)?.max(1));
  let mut new_hmtx = Vec::new();
  for &old in &keep {
    let g = usize::from(old);
    let advance = u16_at(hmtx, g.min(long_metrics - 1) * 4).unwrap_or(0);
    let lsb = if g < long_metrics {
      u16_at(hmtx, g * 4 + 2)
    } else {
      u16_at(hmtx, long_metrics * 4 + (g - long_metrics) * 2)
    }
    .unwrap_or(0);
    new_hmtx.extend_from_slice(&advance.to_be_bytes());
    new_hmtx.extend_from_slice(&lsb.to_be_bytes());
  }
  let count = keep.len() as u16;
  let mut new_hhea = hhea.to_vec();
  new_hhea
    .get_mut(34..36)?
    .copy_from_slice(&count.to_be_bytes());
  let mut maxp = font.table_bytes(b"maxp")?.to_vec();
  maxp
    .get_mut(4..6)?
    .copy_from_slice(&count.to_be_bytes());
  let mut head = font.table_bytes(b"head")?.to_vec();
  // Long offsets in loca, and no checksum adjustment for the whole file.
  head
    .get_mut(50..52)?
    .copy_from_slice(&1u16.to_be_bytes());
  head.get_mut(8..12)?.copy_from_slice(&[0; 4]);

  // An empty character map: a PDF reaches glyphs by number, but some
  // readers and printers look for one.
  let cmap: Vec<u8> = [
    0u16, 1, // version, one encoding
    3, 1, 0, 12, // Windows Unicode, at offset 12
    4, 24, 0, // format 4, its length, no language
    2, 2, 0, 0, // one segment
    0xFFFF, 0, 0xFFFF, 1, 0, // the end segment
  ]
  .iter()
  .flat_map(|v| v.to_be_bytes())
  .collect();
  let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![
    (*b"cmap", cmap),
    (*b"glyf", new_glyf),
    (*b"head", head),
    (*b"hhea", new_hhea),
    (*b"hmtx", new_hmtx),
    (*b"loca", new_loca),
    (*b"maxp", maxp),
  ];
  // Hinting programs, which a printer's rasteriser may use.
  for tag in [b"cvt ", b"fpgm", b"prep"] {
    if let Some(t) = font.table_bytes(tag) {
      tables.push((*tag, t.to_vec()));
    }
  }
  tables.sort_by_key(|(tag, _)| *tag);
  Some(Subset { file: write(&tables), numbers })
}

/// The tables a whole font file is made of, for [`whole_file`].
const TABLES: [&[u8; 4]; 24] = [
  b"BASE", b"CFF ", b"GDEF", b"GPOS", b"GSUB", b"JSTF", b"OS/2", b"STAT",
  b"VORG", b"cmap", b"cvt ", b"fpgm", b"gasp", b"glyf", b"head", b"hhea",
  b"hmtx", b"kern", b"loca", b"maxp", b"name", b"post", b"prep", b"vhea",
];

/// The font as a file of its own, even when it came from a collection:
/// its usual tables, for a system that loads fonts from memory, as
/// Windows printing does (D0034).
pub fn whole_file(font: &Font) -> Vec<u8> {
  let mut tables: Vec<([u8; 4], Vec<u8>)> = TABLES
    .iter()
    .filter_map(|tag| font.table_bytes(tag).map(|t| (**tag, t.to_vec())))
    .collect();
  tables.sort_by_key(|(tag, _)| *tag);
  write(&tables)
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

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_subset_reads_back_with_the_same_outlines() {
    let fonts = dovetail_text::Fonts::system();
    let Some(font) = fonts.font(0) else {
      // No system fonts here: nothing to subset.
      return;
    };
    if !embeddable(&font) {
      return;
    }
    let used: BTreeSet<u16> = "Printed ﬁne"
      .chars()
      .filter_map(|c| font.glyph_index(c))
      .collect();
    let s = subset(&font, &used).expect("a subset");
    assert_eq!(s.numbers[&0], 0);
    let small = Font::from_data(s.file.clone(), 0).expect("the subset reads");
    assert_eq!(usize::from(small.glyph_count()), s.numbers.len());
    for (&old, &new) in &s.numbers {
      assert_eq!(font.outline(old), small.outline(new), "glyph {old}");
      assert_eq!(font.advance(old), small.advance(new), "glyph {old}");
    }
    assert!(s.file.len() < 64 * 1024, "{} bytes", s.file.len());
  }
}
