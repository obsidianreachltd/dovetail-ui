//! Icons in each system's format, from one SVG (M27 plan, step 5): `.ico`
//! for Windows, `.icns` for macOS, and PNGs at the hicolor theme's sizes
//! for Linux.

use std::path::Path;

use dovetail_image::{Icon, Rgba, encode_png};

/// The icon in `file`, an SVG.
///
/// # Errors
///
/// When the file cannot be read or is not an SVG Dovetail reads.
pub fn load(file: &Path) -> Result<Icon, String> {
  let text = std::fs::read_to_string(file)
    .map_err(|e| format!("{}: {e}", file.display()))?;
  Icon::from_svg(&text).map_err(|e| format!("{}: {e}", file.display()))
}

/// The icon drawn `size` pixels square, as a PNG.
pub fn png(
  icon: &Icon,
  size: u32,
) -> Vec<u8> {
  let rgba: Rgba = icon.render_rgba(size, size, [0.0, 0.0, 0.0, 1.0]);
  encode_png(&rgba)
}

/// The sizes a Windows icon holds.
pub const ICO_SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

/// Each image of a Windows icon: its size and PNG.
pub fn ico_images(icon: &Icon) -> Vec<(u32, Vec<u8>)> {
  ICO_SIZES
    .iter()
    .map(|&s| (s, png(icon, s)))
    .collect()
}

/// A `.ico` file of PNG images.
pub fn ico(icon: &Icon) -> Vec<u8> {
  let images = ico_images(icon);
  let mut out = Vec::new();
  out.extend_from_slice(&[0, 0, 1, 0]);
  out.extend_from_slice(&(images.len() as u16).to_le_bytes());
  let mut offset = 6 + 16 * images.len();
  for (size, data) in &images {
    // 256 is written as 0.
    let side = if *size >= 256 { 0 } else { *size as u8 };
    out.extend_from_slice(&[side, side, 0, 0]);
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&(offset as u32).to_le_bytes());
    offset += data.len();
  }
  for (_, data) in images {
    out.extend(data);
  }
  out
}

/// A `.icns` file of PNG images, for macOS.
pub fn icns(icon: &Icon) -> Vec<u8> {
  // Each type and its pixel size; the `@2x` types repeat a size.
  let types: [(&[u8; 4], u32); 10] = [
    (b"icp4", 16),
    (b"icp5", 32),
    (b"ic11", 32),
    (b"icp6", 64),
    (b"ic12", 64),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic13", 256),
    (b"ic09", 512),
    (b"ic10", 1024),
  ];
  let mut body = Vec::new();
  for (tag, size) in types {
    let data = png(icon, size);
    body.extend_from_slice(tag);
    body.extend_from_slice(&(data.len() as u32 + 8).to_be_bytes());
    body.extend(data);
  }
  let mut out = b"icns".to_vec();
  out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
  out.extend(body);
  out
}

/// The hicolor theme's sizes, for Linux.
pub const HICOLOR_SIZES: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];

#[cfg(test)]
mod tests {
  use super::*;

  fn square() -> Icon {
    Icon::from_svg(r##"<svg viewBox="0 0 8 8"><path d="M0 0h8v8H0z" fill="#123456"/></svg>"##).unwrap()
  }

  #[test]
  fn ico_and_icns_hold_every_size() {
    let i = ico(&square());
    assert_eq!(&i[..6], &[0, 0, 1, 0, 6, 0]);
    // The first image's PNG starts where its entry says.
    let at = u32::from_le_bytes(i[18..22].try_into().unwrap()) as usize;
    let rgba = dovetail_image::decode_rgba(&i[at..]).unwrap();
    assert_eq!((rgba.width(), rgba.height()), (16, 16));
    let n = icns(&square());
    assert_eq!(&n[..4], b"icns");
    assert_eq!(
      u32::from_be_bytes(n[4..8].try_into().unwrap()) as usize,
      n.len()
    );
  }
}
