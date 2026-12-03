use dovetail_core::Size;
use dovetail_render::PhysicalSize;

/// The size and display scale of a window.
///
/// Layout uses logical pixels, physical pixels divided by the display
/// scale, so a window looks the same size on a normal display and on a
/// high-DPI display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowInfo {
  /// The drawing area in physical pixels.
  pub size: PhysicalSize,
  /// The display scale, for example 1.5 for 150%.
  pub scale_factor: f64,
}

impl WindowInfo {
  /// The drawing area in logical pixels.
  pub fn logical_size(&self) -> Size {
    from_physical(self.size, self.scale_factor)
  }

  /// A size in logical pixels as physical pixels at this window's scale,
  /// rounded to whole pixels.
  pub fn to_physical(
    &self,
    size: Size,
  ) -> PhysicalSize {
    to_physical(size, self.scale_factor)
  }
}

/// A logical size in physical pixels at the given display scale, rounded
/// to whole pixels.
pub(crate) fn to_physical(
  size: Size,
  scale_factor: f64,
) -> PhysicalSize {
  let px = |v: f32| (f64::from(v) * scale_factor).round().max(0.0) as u32;
  PhysicalSize {
    width: px(size.width),
    height: px(size.height),
  }
}

/// The logical size of a physical size at the given display scale.
pub(crate) fn from_physical(
  size: PhysicalSize,
  scale_factor: f64,
) -> Size {
  Size::new(
    (f64::from(size.width) / scale_factor) as f32,
    (f64::from(size.height) / scale_factor) as f32,
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn logical_to_physical_at_common_scales() {
    let size = Size::new(800.0, 600.0);
    assert_eq!(
      to_physical(size, 1.0),
      PhysicalSize { width: 800, height: 600 }
    );
    assert_eq!(
      to_physical(size, 1.5),
      PhysicalSize { width: 1200, height: 900 }
    );
    assert_eq!(
      to_physical(size, 2.0),
      PhysicalSize { width: 1600, height: 1200 }
    );
  }

  #[test]
  fn odd_scales_round_to_whole_pixels() {
    let size = Size::new(101.0, 33.0);
    assert_eq!(
      to_physical(size, 1.25),
      PhysicalSize { width: 126, height: 41 }
    );
  }

  #[test]
  fn physical_to_logical_round_trip() {
    let info = WindowInfo {
      size: PhysicalSize { width: 1200, height: 900 },
      scale_factor: 1.5,
    };
    assert_eq!(info.logical_size(), Size::new(800.0, 600.0));
  }

  #[test]
  fn minimised_window_has_empty_size() {
    let info = WindowInfo {
      size: PhysicalSize { width: 0, height: 0 },
      scale_factor: 2.0,
    };
    assert!(info.size.is_empty());
    assert_eq!(info.logical_size(), Size::new(0.0, 0.0));
  }
}
