//! Archives: the installer's payload of files, compressed with
//! `dovetail-image`'s deflate, and a `.tar.gz` for Linux.

use dovetail_image::deflate;

/// The end of an installer with a payload: the payload's start, then this.
pub const TRAILER: &[u8; 8] = b"DVTLPKG1";

/// Files as one payload: each path and its bytes, compressed.
pub fn payload(files: &[(String, Vec<u8>)]) -> Vec<u8> {
  let mut out = b"DVTLPAY1".to_vec();
  out.extend_from_slice(&(files.len() as u32).to_le_bytes());
  for (path, data) in files {
    let packed = deflate::compress(data);
    out.extend_from_slice(&(path.len() as u16).to_le_bytes());
    out.extend_from_slice(path.as_bytes());
    out.extend_from_slice(&(data.len() as u64).to_le_bytes());
    out.extend_from_slice(&(packed.len() as u64).to_le_bytes());
    out.extend(packed);
  }
  out
}

/// The files in a payload.
///
/// # Errors
///
/// When it is cut short or a file does not inflate.
pub fn unpack(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
  let bad = || "the payload is broken".to_owned();
  if !data.starts_with(b"DVTLPAY1") {
    return Err(bad());
  }
  let mut at: usize = 8;
  let mut take = |n: usize| -> Result<&[u8], String> {
    let s = data
      .get(at..at.checked_add(n).ok_or_else(bad)?)
      .ok_or_else(bad)?;
    at += n;
    Ok(s)
  };
  let count = u32::from_le_bytes(take(4)?.try_into().map_err(|_| bad())?);
  let mut files = Vec::new();
  for _ in 0..count {
    let len =
      usize::from(u16::from_le_bytes(take(2)?.try_into().map_err(|_| bad())?));
    let path = String::from_utf8(take(len)?.to_vec()).map_err(|_| bad())?;
    let raw =
      u64::from_le_bytes(take(8)?.try_into().map_err(|_| bad())?) as usize;
    let packed =
      u64::from_le_bytes(take(8)?.try_into().map_err(|_| bad())?) as usize;
    let bytes =
      deflate::decompress(take(packed)?, raw).map_err(|e| e.to_string())?;
    files.push((path, bytes));
  }
  Ok(files)
}

/// An installer: the stub program, then the payload, its start and the
/// trailer.
pub fn installer(
  stub: &[u8],
  payload: &[u8],
) -> Vec<u8> {
  let mut out = stub.to_vec();
  let start = out.len() as u64;
  out.extend_from_slice(payload);
  out.extend_from_slice(&start.to_le_bytes());
  out.extend_from_slice(TRAILER);
  out
}

/// The stub and payload of an installer, or `None` when it has none.
pub fn split(file: &[u8]) -> Option<(&[u8], &[u8])> {
  let n = file.len();
  if n < 16 || &file[n - 8..] != TRAILER {
    return None;
  }
  let start = u64::from_le_bytes(file[n - 16..n - 8].try_into().ok()?) as usize;
  Some((file.get(..start)?, file.get(start..n - 16)?))
}

/// CRC-32, as gzip checks with.
pub fn crc32(data: &[u8]) -> u32 {
  let mut crc = !0u32;
  for &b in data {
    crc ^= u32::from(b);
    for _ in 0..8 {
      crc = (crc >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(crc & 1));
    }
  }
  !crc
}

/// A file in a tar archive: its path, its mode, and its bytes.
#[derive(Debug)]
pub struct TarFile {
  /// Its path inside the archive.
  pub path: String,
  /// Its Unix mode, such as `0o755` for a program.
  pub mode: u32,
  /// Its bytes.
  pub data: Vec<u8>,
}

/// A `ustar` archive.
pub fn tar(files: &[TarFile]) -> Vec<u8> {
  let mut out = Vec::new();
  for f in files {
    let mut h = [0u8; 512];
    let octal = |h: &mut [u8], at: usize, len: usize, v: u64| {
      let s = format!("{v:0w$o}", w = len - 1);
      h[at..at + len - 1].copy_from_slice(s.as_bytes());
    };
    let (prefix, name) = if f.path.len() > 100 {
      // Split at a slash, the name after it, at most 100 bytes long.
      let cut = f.path[..155.min(f.path.len())]
        .rfind('/')
        .unwrap_or(0);
      (&f.path[..cut], &f.path[cut + 1..])
    } else {
      ("", f.path.as_str())
    };
    h[..name.len()].copy_from_slice(name.as_bytes());
    octal(&mut h, 100, 8, u64::from(f.mode));
    octal(&mut h, 108, 8, 0);
    octal(&mut h, 116, 8, 0);
    octal(&mut h, 124, 12, f.data.len() as u64);
    octal(&mut h, 136, 12, 0);
    h[156] = b'0';
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    h[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
    // The checksum is counted with its own field as spaces.
    h[148..156].copy_from_slice(b"        ");
    let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
    let s = format!("{sum:06o}\0 ");
    h[148..156].copy_from_slice(s.as_bytes());
    out.extend_from_slice(&h);
    out.extend_from_slice(&f.data);
    while !out.len().is_multiple_of(512) {
      out.push(0);
    }
  }
  out.extend_from_slice(&[0; 1024]);
  out
}

/// `data` as a gzip file.
pub fn gzip(data: &[u8]) -> Vec<u8> {
  let zlib = deflate::compress(data);
  // The deflate data inside zlib's two-byte header and four-byte check.
  let raw = &zlib[2..zlib.len() - 4];
  let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 255];
  out.extend_from_slice(raw);
  out.extend_from_slice(&crc32(data).to_le_bytes());
  out.extend_from_slice(&(data.len() as u32).to_le_bytes());
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_payload_comes_back() {
    let files = vec![
      ("a.exe".to_owned(), vec![7u8; 10_000]),
      ("b/c.ico".to_owned(), b"icon".to_vec()),
    ];
    let p = payload(&files);
    assert_eq!(unpack(&p).unwrap(), files);
    let i = installer(b"stub", &p);
    let (stub, back) = split(&i).unwrap();
    assert_eq!((stub, back), (&b"stub"[..], &p[..]));
  }

  #[test]
  fn crc32_is_gzips() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
  }
}
