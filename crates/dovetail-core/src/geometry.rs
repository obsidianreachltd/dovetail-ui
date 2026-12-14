//! Points, sizes and rectangles in logical pixels (M30).

/// A point in logical pixels: across from the left, and down from the
/// top.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
  /// Across, from the left.
  pub x: f32,
  /// Down, from the top.
  pub y: f32,
}

impl Point {
  /// The point (`x`, `y`).
  pub const fn new(
    x: f32,
    y: f32,
  ) -> Point {
    Point { x, y }
  }
}

impl From<(f32, f32)> for Point {
  fn from((x, y): (f32, f32)) -> Point {
    Point { x, y }
  }
}

impl From<Point> for (f32, f32) {
  fn from(p: Point) -> (f32, f32) {
    (p.x, p.y)
  }
}

/// A width and height in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
  /// Across.
  pub width: f32,
  /// Down.
  pub height: f32,
}

impl Size {
  /// A size `width` by `height`.
  pub const fn new(
    width: f32,
    height: f32,
  ) -> Size {
    Size { width, height }
  }
}

impl From<(f32, f32)> for Size {
  fn from((width, height): (f32, f32)) -> Size {
    Size { width, height }
  }
}

impl From<Size> for (f32, f32) {
  fn from(s: Size) -> (f32, f32) {
    (s.width, s.height)
  }
}

/// Which way things are laid out or run: across, or up and down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Axis {
  /// Side by side, left to right.
  #[default]
  Horizontal,
  /// One above another, top to bottom.
  Vertical,
}

/// A rectangle in logical pixels.
///
/// ```
/// use dovetail_core::Rect;
///
/// let a = Rect::new(0.0, 0.0, 100.0, 50.0);
/// let b = Rect::new(50.0, 25.0, 100.0, 50.0);
/// assert_eq!(a.intersect(&b), Rect::new(50.0, 25.0, 50.0, 25.0));
/// assert_eq!(a.union(&b), Rect::new(0.0, 0.0, 150.0, 75.0));
/// assert!(a.contains(10.0, 10.0));
/// // The right and bottom edges are outside.
/// assert!(!a.contains(100.0, 10.0));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
  /// Left edge.
  pub x: f32,
  /// Top edge.
  pub y: f32,
  /// Width.
  pub width: f32,
  /// Height.
  pub height: f32,
}

impl Rect {
  /// A rectangle from its left, top, width and height.
  pub const fn new(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
  ) -> Self {
    Self { x, y, width, height }
  }

  /// True when the point is inside.
  pub fn contains(
    &self,
    x: f32,
    y: f32,
  ) -> bool {
    x >= self.x
      && y >= self.y
      && x < self.x + self.width
      && y < self.y + self.height
  }

  /// The overlap of two rectangles, which may be empty.
  pub fn intersect(
    &self,
    other: &Rect,
  ) -> Rect {
    let x = self.x.max(other.x);
    let y = self.y.max(other.y);
    let right = (self.x + self.width).min(other.x + other.width);
    let bottom = (self.y + self.height).min(other.y + other.height);
    Rect::new(x, y, (right - x).max(0.0), (bottom - y).max(0.0))
  }

  /// The smallest rectangle around both.
  pub fn union(
    &self,
    other: &Rect,
  ) -> Rect {
    if self.is_empty() {
      return *other;
    }
    if other.is_empty() {
      return *self;
    }
    let x = self.x.min(other.x);
    let y = self.y.min(other.y);
    let right = (self.x + self.width).max(other.x + other.width);
    let bottom = (self.y + self.height).max(other.y + other.height);
    Rect::new(x, y, right - x, bottom - y)
  }

  /// True when it has no area.
  pub fn is_empty(&self) -> bool {
    self.width <= 0.0 || self.height <= 0.0
  }
}

impl Rect {
  /// A rectangle at `origin` of `size`.
  pub const fn from_parts(
    origin: Point,
    size: Size,
  ) -> Rect {
    Rect::new(origin.x, origin.y, size.width, size.height)
  }

  /// Its top-left corner.
  pub const fn origin(&self) -> Point {
    Point::new(self.x, self.y)
  }

  /// Its width and height.
  pub const fn size(&self) -> Size {
    Size::new(self.width, self.height)
  }

  /// The rectangle with corners `a` and `b`, in either order.
  pub fn from_corners(
    a: Point,
    b: Point,
  ) -> Rect {
    Rect::new(
      a.x.min(b.x),
      a.y.min(b.y),
      (a.x - b.x).abs(),
      (a.y - b.y).abs(),
    )
  }

  /// Its right edge.
  pub fn right(&self) -> f32 {
    self.x + self.width
  }

  /// Its bottom edge.
  pub fn bottom(&self) -> f32 {
    self.y + self.height
  }

  /// Its centre.
  pub fn centre(&self) -> Point {
    Point::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
  }

  /// True when the two overlap or touch at an edge.
  pub fn touches(
    &self,
    other: &Rect,
  ) -> bool {
    other.x <= self.right()
      && other.right() >= self.x
      && other.y <= self.bottom()
      && other.bottom() >= self.y
  }
}
