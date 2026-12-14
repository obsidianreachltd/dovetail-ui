//! Images and icons for Dovetail UI (M17, D0023).
//!
//! - [`Bitmap`] is a decoded image: PNG, JPEG and GIF files are read by
//!   Dovetail's own decoders, with no dependencies.
//! - [`Animation`] is every frame of a GIF or APNG file (D0024).
//! - [`Icon`] is an outline read from a small subset of SVG, drawn in one
//!   colour at the size it is shown. [`icons`] is Dovetail's own set.
//! - Both become a [`dovetail_core::Picture`] to show in a view.
//!
//! This writes one red pixel as a PNG file and reads it back:
//!
//! ```
//! use dovetail_image::{Bitmap, Rgba, encode_png};
//!
//! let red = Rgba::new(1, 1, vec![255, 0, 0, 255]).unwrap();
//! let png = encode_png(&red);
//!
//! let bitmap = Bitmap::decode(&png).unwrap();
//! assert_eq!((bitmap.width(), bitmap.height()), (1, 1));
//! assert_eq!(bitmap.to_rgba().at(0, 0), Some([255, 0, 0, 255]));
//! ```

extern crate dovetail_core as dovetail;

mod animation;
mod bitmap;
pub mod deflate;
mod gif;
mod icon;
pub mod icons;
mod inflate;
mod jpeg;
pub mod path;
mod png;
pub mod raster;
mod svg;
mod xml;

pub use animation::{Animation, Frame, WeakAnimation};
pub use bitmap::{Bitmap, Level, MAX_TEXTURE, WeakBitmap};
pub use gif::{GifFrame, TooManyColours, encode as encode_gif};
pub use icon::{Coverage, Icon, IconOutline};
pub use png::{ApngFrame, encode_apng};
pub use svg::SvgError;

/// The most pixels an image file may have: 128 million, half a gigabyte
/// once decoded.
pub const MAX_PIXELS: u64 = 1 << 27;

/// Pixels as four bytes each, red, green, blue and alpha, row by row, in
/// sRGB and not premultiplied.
///
/// Its pixels always fit its size: four bytes for each.
///
/// This makes an image two pixels wide, then reads and changes a pixel:
///
/// ```
/// use dovetail_image::Rgba;
///
/// let mut image = Rgba::new(2, 1, vec![0, 0, 0, 255, 255, 255, 255, 255])
///   .unwrap();
/// assert_eq!(image.at(1, 0), Some([255, 255, 255, 255]));
/// assert_eq!(image.at(2, 0), None);
///
/// image.pixels_mut()[0] = 255;
/// assert_eq!(image.at(0, 0), Some([255, 0, 0, 255]));
///
/// // Three bytes are not one pixel.
/// assert!(Rgba::new(1, 1, vec![0, 0, 0]).is_err());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba {
  width: u32,
  height: u32,
  pixels: Vec<u8>,
}

impl Rgba {
  /// An image `width` by `height` with these pixels.
  ///
  /// # Errors
  ///
  /// [`PixelCountError`] when `pixels` does not hold four bytes for each
  /// pixel.
  pub fn new(
    width: u32,
    height: u32,
    pixels: Vec<u8>,
  ) -> Result<Rgba, PixelCountError> {
    let expected = (width as usize)
      .checked_mul(height as usize)
      .and_then(|n| n.checked_mul(4));
    if expected != Some(pixels.len()) {
      return Err(PixelCountError { width, height, found: pixels.len() });
    }
    Ok(Rgba { width, height, pixels })
  }

  /// A clear image `width` by `height`.
  ///
  /// # Panics
  ///
  /// When it would hold more bytes than memory can address.
  pub fn clear(
    width: u32,
    height: u32,
  ) -> Rgba {
    let len = (width as usize)
      .checked_mul(height as usize)
      .and_then(|n| n.checked_mul(4))
      .expect("the image fits in memory");
    Rgba { width, height, pixels: vec![0; len] }
  }

  /// Width in pixels.
  pub fn width(&self) -> u32 {
    self.width
  }

  /// Height in pixels.
  pub fn height(&self) -> u32 {
    self.height
  }

  /// Four bytes for each pixel, row by row.
  pub fn pixels(&self) -> &[u8] {
    &self.pixels
  }

  /// The pixels, to change. Their number cannot change.
  pub fn pixels_mut(&mut self) -> &mut [u8] {
    &mut self.pixels
  }

  /// The pixels, given up.
  pub fn into_pixels(self) -> Vec<u8> {
    self.pixels
  }

  /// Each pixel's red, green, blue and alpha, row by row.
  pub fn colours(&self) -> &[[u8; 4]] {
    self.pixels.as_chunks::<4>().0
  }

  /// The pixel at (`x`, `y`), or `None` outside the image.
  pub fn at(
    &self,
    x: u32,
    y: u32,
  ) -> Option<[u8; 4]> {
    if x >= self.width || y >= self.height {
      return None;
    }
    self
      .colours()
      .get((y as usize) * (self.width as usize) + x as usize)
      .copied()
  }
}

/// The pixels given to [`Rgba::new`] do not fit its size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PixelCountError {
  width: u32,
  height: u32,
  found: usize,
}

impl std::fmt::Display for PixelCountError {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    write!(
      f,
      "{} bytes do not make an image {} by {}",
      self.found, self.width, self.height
    )
  }
}

impl std::error::Error for PixelCountError {}

/// Why an image could not be read.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Error {
  /// The data is not PNG, JPEG or GIF.
  NotAnImage,
  /// The data ends too soon.
  Truncated,
  /// The data breaks the format's rules.
  Invalid(&'static str),
  /// The data uses a part of the format that is not read.
  Unsupported(&'static str),
  /// The image is larger than [`MAX_PIXELS`].
  TooLarge,
  /// The file could not be read. Shared, so the error can be cloned.
  Io(std::sync::Arc<std::io::Error>),
}

impl From<std::io::Error> for Error {
  fn from(e: std::io::Error) -> Error {
    Error::Io(std::sync::Arc::new(e))
  }
}

impl std::fmt::Display for Error {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    match self {
      Error::NotAnImage => f.write_str("not a PNG, JPEG or GIF image"),
      Error::Truncated => f.write_str("the image ends too soon"),
      Error::Invalid(what) => write!(f, "a broken image: {what}"),
      Error::Unsupported(what) => write!(f, "not supported: {what}"),
      Error::TooLarge => f.write_str("the image is too large"),
      Error::Io(e) => write!(f, "the file could not be read: {e}"),
    }
  }
}

impl std::error::Error for Error {
  fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
    match self {
      Error::Io(e) => Some(e.as_ref()),
      _ => None,
    }
  }
}

/// Decodes PNG, JPEG or GIF data into straight sRGB pixels, without making a
/// [`Bitmap`].
///
/// This reads back a PNG file, and turns away data that is not an image:
///
/// ```
/// use dovetail_image::{Error, Rgba, decode_rgba, encode_png};
///
/// let image = Rgba::new(1, 1, vec![10, 20, 30, 40]).unwrap();
/// assert_eq!(decode_rgba(&encode_png(&image)).unwrap(), image);
///
/// assert!(matches!(decode_rgba(b"hello"), Err(Error::NotAnImage)));
/// ```
///
/// # Errors
///
/// As [`Bitmap::decode`].
pub fn decode_rgba(data: &[u8]) -> Result<Rgba, Error> {
  if png::is_png(data) {
    png::decode(data)
  } else if jpeg::is_jpeg(data) {
    jpeg::decode(data)
  } else if gif::is_gif(data) {
    // The first frame.
    Ok(gif::decode(data)?.0.swap_remove(0).0)
  } else {
    Err(Error::NotAnImage)
  }
}

/// Writes straight sRGB pixels as a PNG file, compressed with Dovetail's
/// deflate: for icons in packages (M27), and for tests and tools.
///
/// This writes a clear image and checks that the file starts as PNG files
/// do:
///
/// ```
/// use dovetail_image::{Rgba, encode_png};
///
/// let png = encode_png(&Rgba::clear(16, 16));
/// assert!(png.starts_with(b"\x89PNG"));
/// ```
pub fn encode_png(image: &Rgba) -> Vec<u8> {
  png::encode(image)
}

/// True when `data` is a JPEG file whose pixels are stored as they are
/// shown, with no EXIF orientation to turn them: for printing, which can
/// then keep the file as it is.
#[doc(hidden)]
pub fn is_upright_jpeg(data: &[u8]) -> bool {
  jpeg::is_jpeg(data) && jpeg::is_upright(data)
}

/// Decodes a JPEG file as [`decode_rgba`] does, but with subsampled colour
/// taken from the nearest sample instead of blended, as some other
/// decoders do. For comparing with their output in tests.
#[doc(hidden)]
pub fn decode_jpeg_nearest(data: &[u8]) -> Result<Rgba, Error> {
  jpeg::decode_with(data, true)
}

use dovetail::{Picture, PictureKind, View};

impl Bitmap {
  /// The image as a picture to show, one image pixel to one logical pixel.
  ///
  /// A bitmap also becomes a view on its own, with `View::from`:
  ///
  /// ```
  /// use dovetail_core::View;
  /// use dovetail_image::{Bitmap, Rgba};
  ///
  /// let bitmap = Bitmap::from_rgba(Rgba::clear(8, 4));
  /// let picture = bitmap.picture();
  /// let view = View::from(bitmap);
  /// assert!(matches!(view, View::Picture(p) if p == picture));
  /// ```
  pub fn picture(&self) -> Picture {
    self.picture_at(1.0)
  }

  /// The image as a picture with `density` image pixels to each logical
  /// pixel: 2 for an image drawn for 200% displays, which is then shown at
  /// half its pixel size, and pixel for pixel at 200%.
  pub fn picture_at(
    &self,
    density: f32,
  ) -> Picture {
    let d = density.max(1e-3);
    Picture::new(
      self.clone(),
      self.id(),
      PictureKind::Image {
        width: self.width() as f32 / d,
        height: self.height() as f32 / d,
      },
    )
  }
}

impl Icon {
  /// The icon as a picture to show, as tall as the text around it makes it
  /// and in its colour, as decoration. One that [points](Icon::points) is
  /// drawn flipped right to left (M22).
  pub fn picture(&self) -> Picture {
    Picture::new(
      self.clone(),
      self.id(),
      PictureKind::Icon { aspect: self.aspect() },
    )
    .mirrors(self.points())
  }
}

impl Icon {
  /// The icon for the system's tray, notifications and badges (M23),
  /// drawn at whatever size the system asks for. A one-colour icon is a
  /// template, drawn in black, which macOS colours as its menu bar's
  /// text; on other systems the desktop colours it to suit the taskbar.
  pub fn system_icon(&self) -> dovetail::SystemIcon {
    let icon = self.clone();
    let template = !icon.is_multicolour();
    let system = dovetail::SystemIcon::new(move |side| {
      let rgba: Vec<u8> = if template {
        icon
          .render(side, side)
          .alpha
          .iter()
          .flat_map(|&a| [0, 0, 0, a])
          .collect()
      } else {
        icon
          .render_rgba(side, side, [0.0, 0.0, 0.0, 1.0])
          .pixels
      };
      dovetail::IconPixels {
        width: side,
        height: side,
        rgba: rgba.into(),
      }
    });
    if template { system.template() } else { system }
  }
}

impl Bitmap {
  /// The image for the system's tray, notifications and badges (M23),
  /// scaled to fit the square the system asks for and centred in it.
  pub fn system_icon(&self) -> dovetail::SystemIcon {
    let image = self.to_rgba();
    dovetail::SystemIcon::new(move |side| dovetail::IconPixels {
      width: side,
      height: side,
      rgba: fit_square(&image, side).into(),
    })
  }
}

/// `image` scaled to fit a square `side` pixels across, keeping its shape,
/// centred on clear pixels. Each pixel is the average of the image pixels
/// it covers, weighted by their alpha.
fn fit_square(
  image: &Rgba,
  side: u32,
) -> Vec<u8> {
  let mut out = vec![0u8; (side * side * 4) as usize];
  if image.width == 0 || image.height == 0 {
    return out;
  }
  let scale =
    (side as f32 / image.width as f32).min(side as f32 / image.height as f32);
  let (w, h) = (
    ((image.width as f32 * scale).round() as u32).clamp(1, side),
    ((image.height as f32 * scale).round() as u32).clamp(1, side),
  );
  let (left, top) = ((side - w) / 2, (side - h) / 2);
  for y in 0..h {
    let (y0, y1) = (
      y * image.height / h,
      ((y + 1) * image.height / h).max(y * image.height / h + 1),
    );
    for x in 0..w {
      let (x0, x1) = (
        x * image.width / w,
        ((x + 1) * image.width / w).max(x * image.width / w + 1),
      );
      let mut sum = [0u64; 4];
      let mut count = 0u64;
      for sy in y0..y1.min(image.height) {
        for sx in x0..x1.min(image.width) {
          let i = ((sy * image.width + sx) * 4) as usize;
          let a = u64::from(image.pixels[i + 3]);
          for (c, total) in sum.iter_mut().take(3).enumerate() {
            *total += u64::from(image.pixels[i + c]) * a;
          }
          sum[3] += a;
          count += 1;
        }
      }
      let o = (((top + y) * side + left + x) * 4) as usize;
      for c in 0..3 {
        if let Some(v) = sum[c].checked_div(sum[3]) {
          out[o + c] = v as u8;
        }
      }
      out[o + 3] = (sum[3] / count.max(1)) as u8;
    }
  }
  out
}

impl From<Bitmap> for View {
  fn from(bitmap: Bitmap) -> View {
    View::Picture(bitmap.picture())
  }
}

impl From<&Icon> for View {
  fn from(icon: &Icon) -> View {
    View::Picture(icon.picture())
  }
}

impl From<Icon> for View {
  fn from(icon: Icon) -> View {
    View::Picture(icon.picture())
  }
}

#[cfg(test)]
mod system_icon_tests {
  use super::*;

  #[test]
  fn a_bitmap_is_fitted_into_the_square_and_centred() {
    // Two pixels across, one down: red then clear.
    let image = Rgba {
      width: 2,
      height: 1,
      pixels: vec![255, 0, 0, 255, 0, 0, 0, 0],
    };
    let icon = Bitmap::from_rgba(image).system_icon();
    assert!(!icon.is_template());
    let drawn = icon.draw(4);
    assert_eq!((drawn.width, drawn.height), (4, 4));
    // Rows 1 and 2 hold the picture; the left half is red.
    let at =
      |x: usize, y: usize| &drawn.rgba[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4];
    assert_eq!(at(0, 0), [0, 0, 0, 0], "clear above");
    assert_eq!(at(0, 1), [255, 0, 0, 255]);
    assert_eq!(at(3, 2)[3], 0, "the clear half stays clear");
  }

  #[test]
  fn a_one_colour_icon_is_a_template() {
    let icon = Icon::from_svg(
      r#"<svg viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#,
    )
    .expect("an icon");
    let system = icon.system_icon();
    assert!(system.is_template());
    let drawn = system.draw(16);
    assert_eq!(drawn.rgba.len(), 16 * 16 * 4);
    assert_eq!(&drawn.rgba[..4], [0, 0, 0, 255]);
  }
}
