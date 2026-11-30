//! A deflate compressor (RFC 1951) and the zlib wrapper (RFC 1950), to
//! measure what PDF streams need (M24 prototype, D0034).
//!
//! Two ways: stored blocks, which do not compress at all, and one block of
//! the fixed Huffman codes, with matches found through a hash of each
//! three bytes. Dynamic Huffman codes, which compress further, are not
//! tried here.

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
pub fn stored(data: &[u8]) -> Vec<u8> {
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
pub fn fixed(data: &[u8]) -> Vec<u8> {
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

/// Adler-32, zlib's check.
pub fn adler32(data: &[u8]) -> u32 {
  let (mut a, mut b) = (1u32, 0u32);
  for chunk in data.chunks(5552) {
    for &byte in chunk {
      a += u32::from(byte);
      b += a;
    }
    a %= 65_521;
    b %= 65_521;
  }
  (b << 16) | a
}

/// zlib data: a header, `deflated`, and the check of `data`.
pub fn zlib(
  data: &[u8],
  deflated: Vec<u8>,
) -> Vec<u8> {
  let mut out = vec![0x78, 0x9C];
  out.extend(deflated);
  out.extend_from_slice(&adler32(data).to_be_bytes());
  out
}

/// An inflater for the two kinds of block this compressor makes, to
/// check it. It panics on anything else.
pub fn inflate(data: &[u8]) -> Vec<u8> {
  let mut at = 0usize;
  let bit = |at: &mut usize| -> u32 {
    let b = (data[*at / 8] >> (*at % 8)) & 1;
    *at += 1;
    u32::from(b)
  };
  let bits = |at: &mut usize, n: u32| -> u32 {
    (0..n).fold(0, |v, i| v | (bit(at) << i))
  };
  let mut out: Vec<u8> = Vec::new();
  loop {
    let last = bit(&mut at);
    let kind = bits(&mut at, 2);
    if kind == 0 {
      at = at.div_ceil(8) * 8;
      let n = bits(&mut at, 16) as usize;
      bits(&mut at, 16);
      out.extend_from_slice(&data[at / 8..at / 8 + n]);
      at += n * 8;
    } else {
      assert_eq!(kind, 1, "only fixed codes");
      loop {
        // Read a fixed code, most significant bit first.
        let mut code = 0u32;
        let mut length = 0;
        let symbol = loop {
          code = (code << 1) | bit(&mut at);
          length += 1;
          match length {
            7 if code <= 0x17 => break code + 256,
            8 if (0x30..=0xBF).contains(&code) => break code - 0x30,
            8 if (0xC0..=0xC7).contains(&code) => break code - 0xC0 + 280,
            9 if (0x190..=0x1FF).contains(&code) => break code - 0x190 + 144,
            _ => {},
          }
        };
        match symbol {
          0..=255 => out.push(symbol as u8),
          256 => break,
          _ => {
            let l = (symbol - 257) as usize;
            let length = usize::from(LENGTH_BASE[l])
              + bits(&mut at, u32::from(LENGTH_EXTRA[l])) as usize;
            let d = (0..5).fold(0, |v, _| (v << 1) | bit(&mut at)) as usize;
            let distance = usize::from(DISTANCE_BASE[d])
              + bits(&mut at, u32::from(DISTANCE_EXTRA[d])) as usize;
            let start = out.len() - distance;
            for k in 0..length {
              out.push(out[start + k]);
            }
          },
        }
      }
    }
    if last == 1 {
      return out;
    }
  }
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

  #[test]
  fn both_ways_give_back_what_went_in() {
    for data in [
      Vec::new(),
      b"a".to_vec(),
      b"aaaaaaaaaaaaaaaaaaaaaaaaa".to_vec(),
      sample(),
      vec![7u8; 70_000],
    ] {
      assert_eq!(inflate(&stored(&data)), data);
      assert_eq!(inflate(&fixed(&data)), data);
    }
  }

  #[test]
  fn repeated_text_gets_smaller() {
    let data = sample();
    assert!(
      fixed(&data).len() < data.len() / 3,
      "{}",
      fixed(&data).len()
    );
  }

  #[test]
  fn adler32_is_zlibs() {
    assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
  }
}
