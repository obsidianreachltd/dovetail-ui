//! Deflate (RFC 1951) and the zlib wrapper (RFC 1950), for PDF streams
//! (M24, D0034).
//!
//! The compressor makes one block of the fixed Huffman codes, with matches
//! found through a hash of each three bytes, and stores the data instead
//! when that would be smaller. Dynamic Huffman codes, which compress
//! images further, are a follow-up.

use crate::Error;

/// How far back a match may reach.
const WINDOW: usize = 32 * 1024;
/// How many earlier places with the same three bytes are tried.
const CHAIN: usize = 64;
const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;

/// Writes bits, least significant first, as deflate does.
#[derive(Default)]
struct Bits {
  out: Vec<u8>,
  value: u32,
  count: u32,
}

impl Bits {
  fn put(
    &mut self,
    value: u32,
    count: u32,
  ) {
    self.value |= value << self.count;
    self.count += count;
    while self.count >= 8 {
      self.out.push(self.value as u8);
      self.value >>= 8;
      self.count -= 8;
    }
  }

  /// A Huffman code, which deflate writes most significant bit first.
  fn code(
    &mut self,
    code: u32,
    length: u32,
  ) {
    let reversed = code.reverse_bits() >> (32 - length);
    self.put(reversed, length);
  }

  fn finish(mut self) -> Vec<u8> {
    if self.count > 0 {
      self.out.push(self.value as u8);
    }
    self.out
  }
}

/// The fixed code for a literal or length symbol.
fn fixed_literal(
  bits: &mut Bits,
  symbol: u32,
) {
  match symbol {
    0..=143 => bits.code(0x30 + symbol, 8),
    144..=255 => bits.code(0x190 + symbol - 144, 9),
    256..=279 => bits.code(symbol - 256, 7),
    _ => bits.code(0xC0 + symbol - 280, 8),
  }
}

const LENGTH_BASE: [u16; 29] = [
  3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67,
  83, 99, 115, 131, 163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
  0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5,
  5, 5, 0,
];
const DISTANCE_BASE: [u16; 30] = [
  1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513,
  769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u8; 30] = [
  0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11,
  11, 12, 12, 13, 13,
];

/// The code for a value, from a table of where each code's values start.
fn code_of(
  value: usize,
  base: &[u16],
) -> usize {
  base
    .iter()
    .rposition(|&b| usize::from(b) <= value)
    .unwrap_or(0)
}

/// Deflate data in stored blocks: no compression.
pub(crate) fn stored(data: &[u8]) -> Vec<u8> {
  let mut out = Vec::new();
  let chunks: Vec<&[u8]> = if data.is_empty() {
    vec![&[]]
  } else {
    data.chunks(65_535).collect()
  };
  for (i, chunk) in chunks.iter().enumerate() {
    out.push(u8::from(i + 1 == chunks.len()));
    let n = chunk.len() as u16;
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&(!n).to_le_bytes());
    out.extend_from_slice(chunk);
  }
  out
}

/// Deflate data in one block of the fixed Huffman codes, with matches.
pub(crate) fn fixed(data: &[u8]) -> Vec<u8> {
  let mut bits = Bits::default();
  // The last block, with the fixed codes.
  bits.put(1, 1);
  bits.put(1, 2);
  let hash = |i: usize| -> usize {
    let v = (u32::from(data[i]) << 16)
      | (u32::from(data[i + 1]) << 8)
      | u32::from(data[i + 2]);
    (v.wrapping_mul(2_654_435_761) >> 17) as usize
  };
  let mut head = vec![usize::MAX; 1 << 15];
  let mut previous = vec![usize::MAX; data.len()];
  let mut i = 0;
  let insert = |i: usize, head: &mut Vec<usize>, previous: &mut Vec<usize>| {
    if i + MIN_MATCH <= data.len() {
      let h = hash(i);
      previous[i] = head[h];
      head[h] = i;
    }
  };
  while i < data.len() {
    // The longest earlier match for the bytes here.
    let mut best = (0, 0);
    if i + MIN_MATCH <= data.len() {
      let mut candidate = head[hash(i)];
      let mut tries = 0;
      while candidate != usize::MAX && i - candidate <= WINDOW && tries < CHAIN
      {
        let limit = MAX_MATCH.min(data.len() - i);
        let mut n = 0;
        while n < limit && data[candidate + n] == data[i + n] {
          n += 1;
        }
        if n > best.0 {
          best = (n, i - candidate);
          if n == limit {
            break;
          }
        }
        candidate = previous[candidate];
        tries += 1;
      }
    }
    if best.0 >= MIN_MATCH {
      let (length, distance) = best;
      let l = code_of(length, &LENGTH_BASE);
      fixed_literal(&mut bits, 257 + l as u32);
      bits.put(
        (length - usize::from(LENGTH_BASE[l])) as u32,
        u32::from(LENGTH_EXTRA[l]),
      );
      let d = code_of(distance, &DISTANCE_BASE);
      bits.code(d as u32, 5);
      bits.put(
        (distance - usize::from(DISTANCE_BASE[d])) as u32,
        u32::from(DISTANCE_EXTRA[d]),
      );
      for k in i..i + length {
        insert(k, &mut head, &mut previous);
      }
      i += length;
    } else {
      fixed_literal(&mut bits, u32::from(data[i]));
      insert(i, &mut head, &mut previous);
      i += 1;
    }
  }
  fixed_literal(&mut bits, 256);
  bits.finish()
}

/// zlib data for `data`: a header, deflate data, and the Adler-32 check.
/// The deflate data is one block of the fixed codes, or stored blocks when
/// those are smaller.
pub fn compress(data: &[u8]) -> Vec<u8> {
  let fixed = fixed(data);
  let deflated =
    if fixed.len() <= data.len() + 5 * data.len().div_ceil(65_535).max(1) {
      fixed
    } else {
      stored(data)
    };
  let mut out = vec![0x78, 0x9C];
  out.extend(deflated);
  out.extend_from_slice(&crate::inflate::adler32(data).to_be_bytes());
  out
}

/// Why zlib data could not be inflated.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum InflateError {
  /// The data ends too soon.
  Truncated,
  /// The data is not zlib data, breaks its rules, or its check does not
  /// match.
  Invalid(&'static str),
  /// The data would inflate to more than the limit.
  TooLarge,
}

impl std::fmt::Display for InflateError {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    match self {
      InflateError::Truncated => {
        f.write_str("the compressed data ends too soon")
      },
      InflateError::Invalid(what) => {
        write!(f, "broken compressed data: {what}")
      },
      InflateError::TooLarge => {
        f.write_str("the compressed data inflates past the limit")
      },
    }
  }
}

impl std::error::Error for InflateError {}

/// Inflates zlib data, making at most `limit` bytes, so broken data cannot
/// ask for gigabytes.
///
/// # Errors
///
/// [`InflateError`] when the data is not zlib data, is cut short, makes
/// more than `limit` bytes, or its check does not match.
pub fn decompress(
  data: &[u8],
  limit: usize,
) -> Result<Vec<u8>, InflateError> {
  crate::inflate::zlib(data, limit).map_err(|e| match e {
    Error::Truncated => InflateError::Truncated,
    Error::TooLarge => InflateError::TooLarge,
    Error::Invalid(what) | Error::Unsupported(what) => {
      InflateError::Invalid(what)
    },
    _ => InflateError::Invalid("the data"),
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  fn sample() -> Vec<u8> {
    let mut data = Vec::new();
    for i in 0..3000u32 {
      data.extend_from_slice(
        format!("{} 0 obj << /Length {} >> ", i % 97, i * 7 % 1000).as_bytes(),
      );
      data.push((i * 31 % 256) as u8);
    }
    data
  }

  /// Bytes that do not repeat, which fixed codes make larger.
  fn noise(n: usize) -> Vec<u8> {
    let mut x = 0x1234_5678u32;
    (0..n)
      .map(|_| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        (x >> 24) as u8
      })
      .collect()
  }

  #[test]
  fn what_goes_in_comes_out() {
    for data in [
      Vec::new(),
      b"a".to_vec(),
      b"aaaaaaaaaaaaaaaaaaaaaaaaa".to_vec(),
      sample(),
      vec![7u8; 70_000],
      noise(100_000),
    ] {
      assert_eq!(decompress(&compress(&data), usize::MAX).unwrap(), data);
      let raw = |d: Vec<u8>| {
        let mut z = vec![0x78, 0x9C];
        z.extend(d);
        z.extend_from_slice(&crate::inflate::adler32(&data).to_be_bytes());
        z
      };
      assert_eq!(decompress(&raw(stored(&data)), usize::MAX).unwrap(), data);
      assert_eq!(decompress(&raw(fixed(&data)), usize::MAX).unwrap(), data);
    }
  }

  #[test]
  fn repeated_text_gets_smaller() {
    let data = sample();
    let z = compress(&data);
    assert!(z.len() < data.len() / 3, "{}", z.len());
  }

  #[test]
  fn data_that_will_not_compress_is_stored() {
    let data = noise(50_000);
    let z = compress(&data);
    // Stored: five bytes a block, the header and the check.
    assert_eq!(z.len(), data.len() + 5 + 6);
  }
}
