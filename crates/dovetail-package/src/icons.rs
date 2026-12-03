//! Icons in each system's format, from one picture (M27, D0035): `.ico`
//! for Windows, `.icns` for macOS, and PNGs at the hicolor theme's sizes
//! for Linux. The picture is an SVG, drawn at each size, or a PNG of at
//! least 512 × 512, made smaller.

use std::path::Path;

use dovetail_image::{Icon, Rgba, encode_png};

/// Dovetail's own icon, for applications that give none: a rounded square
/// with a window in it.
pub const DEFAULT_ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <path d="M14 4h36a10 10 0 0 1 10 10v36a10 10 0 0 1-10 10H14A10 10 0 0 1 4 50V14A10 10 0 0 1 14 4z" fill="#3558A8"/>
  <path d="M16 18h32a2 2 0 0 1 2 2v24a2 2 0 0 1-2 2H16a2 2 0 0 1-2-2V20a2 2 0 0 1 2-2z" fill="#FFFFFF"/>
  <path d="M14 26h36" stroke="#3558A8" stroke-width="3"/>
</svg>"##;

/// The picture icons are made from.
#[derive(Debug, Clone)]
pub enum Picture {
  /// An outline, drawn at each size.
  Svg(Icon),
  /// Pixels, made smaller for each size.
  Image(Rgba),
}

/// The picture in `file`, an SVG or a PNG, or Dovetail's own with `None`.
///
/// # Errors
///
/// When the file cannot be read, is not an SVG Dovetail reads or a PNG,
/// or a PNG is smaller than 512 × 512.
pub fn load(file: Option<&Path>) -> Result<Picture, String> {
  let Some(file) = file else {
    return Icon::from_svg(DEFAULT_ICON)
      .map(Picture::Svg)
      .map_err(|e| e.to_string());
  };
  let bytes =
    std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
  if bytes.starts_with(b"\x89PNG") {
    let rgba = dovetail_image::decode_rgba(&bytes)
      .map_err(|e| format!("{}: {e}", file.display()))?;
    if rgba.width() < 512 || rgba.height() < 512 {
      return Err(format!(
        "{} is {} × {}: an icon must be at least 512 × 512, or an SVG",
        file.display(),
        rgba.width(),
        rgba.height()
      ));
    }
    return Ok(Picture::Image(rgba));
  }
  let text = String::from_utf8(bytes)
    .map_err(|_| format!("{} is neither an SVG nor a PNG", file.display()))?;
  Icon::from_svg(&text)
    .map(Picture::Svg)
    .map_err(|e| format!("{}: {e}", file.display()))
}

/// `image` made `size` pixels square, each pixel the average of those it
/// covers, in premultiplied alpha so edges do not darken.
fn shrink(
  image: &Rgba,
  size: u32,
) -> Rgba {
  let (w, h) = (image.width() as f32, image.height() as f32);
  let scale = (w / size as f32).max(h / size as f32);
  let mut pixels = Vec::with_capacity((size * size * 4) as usize);
  for y in 0..size {
    for x in 0..size {
      let (x0, y0) = (x as f32 * scale, y as f32 * scale);
      let (x1, y1) = ((x0 + scale).min(w), (y0 + scale).min(h));
      let mut sum = [0.0f32; 4];
      let mut n = 0.0f32;
      for sy in y0 as u32..(y1.ceil() as u32).min(image.height()) {
        for sx in x0 as u32..(x1.ceil() as u32).min(image.width()) {
          let i = ((sy * image.width() + sx) * 4) as usize;
          let a = f32::from(image.pixels()[i + 3]) / 255.0;
          let pixel = &image.pixels()[i..i + 3];
          for (s, p) in sum.iter_mut().zip(pixel) {
            *s += f32::from(*p) * a;
          }
          sum[3] += a;
          n += 1.0;
        }
      }
      if sum[3] > 0.0 {
        pixels.extend([
          (sum[0] / sum[3]).round() as u8,
          (sum[1] / sum[3]).round() as u8,
          (sum[2] / sum[3]).round() as u8,
          (sum[3] / n.max(1.0) * 255.0).round() as u8,
        ]);
      } else {
        pixels.extend([0, 0, 0, 0]);
      }
    }
  }
  Rgba::new(size, size, pixels).expect("four bytes for each pixel")
}

/// The picture `size` pixels square.
pub fn pixels(
  picture: &Picture,
  size: u32,
) -> Rgba {
  match picture {
    Picture::Svg(icon) => icon.render_rgba(size, size, [0.0, 0.0, 0.0, 1.0]),
    Picture::Image(image) => shrink(image, size),
  }
}

/// The picture `size` pixels square, as a PNG.
pub fn png(
  picture: &Picture,
  size: u32,
) -> Vec<u8> {
  encode_png(&pixels(picture, size))
}

/// The sizes a Windows icon holds.
pub const ICO_SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

/// Each image of a Windows icon: its size and PNG.
pub fn ico_images(picture: &Picture) -> Vec<(u32, Vec<u8>)> {
  ICO_SIZES
    .iter()
    .map(|&s| (s, png(picture, s)))
    .collect()
}

/// A `.ico` file of PNG images.
pub fn ico(picture: &Picture) -> Vec<u8> {
  let images = ico_images(picture);
  let mut out = vec![0, 0, 1, 0];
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
pub fn icns(picture: &Picture) -> Vec<u8> {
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
    let data = png(picture, size);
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

  #[test]
  fn ico_and_icns_hold_every_size_compressed() {
    let picture = load(None).unwrap();
    let i = ico(&picture);
    assert_eq!(&i[..6], &[0, 0, 1, 0, 6, 0]);
    // The first image's PNG starts where its entry says.
    let at = u32::from_le_bytes(i[18..22].try_into().unwrap()) as usize;
    let rgba = dovetail_image::decode_rgba(&i[at..]).unwrap();
    assert_eq!((rgba.width(), rgba.height()), (16, 16));
    let n = icns(&picture);
    assert_eq!(&n[..4], b"icns");
    assert_eq!(
      u32::from_be_bytes(n[4..8].try_into().unwrap()) as usize,
      n.len()
    );
    // Compressed PNGs: far below the 5.7 MB the prototype's stored ones
    // made.
    assert!(n.len() < 600 * 1024, "{} bytes", n.len());
  }

  #[test]
  fn a_large_image_is_made_smaller_evenly() {
    let image = Rgba::new(
      4,
      4,
      [[255u8, 0, 0, 255], [0, 0, 255, 255]]
        .iter()
        .cycle()
        .take(16)
        .flatten()
        .copied()
        .collect(),
    )
    .expect("four bytes for each pixel");
    let small = shrink(&image, 2);
    assert_eq!(&small.pixels()[..4], &[128, 0, 128, 255]);
  }
}
