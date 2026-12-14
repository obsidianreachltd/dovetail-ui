//! Scrolling (M06): elements with `Style::scroll` can show children that
//! are larger than they are, moved into view. Layout keeps each one's
//! offset between updates, keeps it within the content, and, while the
//! element has a shown caret, moves it just enough to show the caret when
//! the caret or the text changes. Text wider than such an element stops at
//! its padding, so it never touches the border. The mouse wheel moves it through
//! [`Layout::scroll_by`].
//!
//! Scrollbars (M15, D0021) float over the inside edge of each scrolling
//! element whose content is larger than it is: [`Layout::scrollbars`] says
//! where, and windows draw and drag them.
//!
//! Right to left (M22), content starts at the right and reaches out to
//! the left, and the vertical bar is on the left. Layout keeps such an
//! element's offset as how far it is scrolled from its start, so it
//! starts at the right. [`Layout::scroll_by`], [`Layout::scroll_to`],
//! [`Layout::scroll_extent`] and the bars measure from the left, as the
//! pointer does, so dragging and the wheel work as in any other window.

use dovetail_core::{Axis, Point};
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use dovetail_core::TextCursor;

use crate::{
  BoxKey, Content, Layout, LayoutBox, Measure, Rect, cursor_geometry,
  first_text,
};

/// What layout remembers about one scrolling element.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ScrollState {
  /// How far the children are moved left and up: right and up in a
  /// right-to-left element, which scrolls from its right.
  pub offset: Point,
  /// The largest offset the content allows.
  pub max: Point,
  /// The caret and text last seen, while the caret is shown: a change
  /// scrolls to the caret.
  follow: Option<(TextCursor, u64)>,
  /// The serial of the last scroll request carried out (M16).
  applied: Option<u64>,
  /// The element is right to left (M22).
  pub mirrored: bool,
}

impl ScrollState {
  /// The offset across measured from the left, as the pointer and the
  /// bars measure it.
  fn left_offset(&self) -> f32 {
    if self.mirrored {
      self.max.x - self.offset.x
    } else {
      self.offset.x
    }
  }

  /// The offset across for `x` measured from the left.
  fn across(
    &self,
    x: f32,
  ) -> f32 {
    if self.mirrored { self.max.x - x } else { x }
  }
}

/// The box inside an element's border and padding, where its content is.
fn content_box(b: &LayoutBox) -> Rect {
  let Content::Element(e) = &b.content else {
    return b.rect;
  };
  let s = &e.style;
  let (left, top) = (
    s.padding.left + s.border.width,
    s.padding.top + s.border.width,
  );
  Rect::new(
    b.rect.x + left,
    b.rect.y + top,
    (b.rect.width - left - s.padding.right - s.border.width).max(0.0),
    (b.rect.height - top - s.padding.bottom - s.border.width).max(0.0),
  )
}

/// Moves box `index` and everything inside it.
fn shift(
  boxes: &mut [LayoutBox],
  index: usize,
  dx: f32,
  dy: f32,
) {
  boxes[index].rect.x += dx;
  boxes[index].rect.y += dy;
  for c in boxes[index].children.clone() {
    shift(boxes, c, dx, dy);
  }
}

/// Draws box `index` and everything inside it only within `area` across.
fn clip_across(
  boxes: &mut [LayoutBox],
  index: usize,
  area: Rect,
) {
  let b = &mut boxes[index];
  let left = b.clip.x.max(area.x);
  let right = (b.clip.x + b.clip.width).min(area.x + area.width);
  b.clip.x = left;
  b.clip.width = (right - left).max(0.0);
  for c in boxes[index].children.clone() {
    clip_across(boxes, c, area);
  }
}

/// After the boxes are placed with the old offsets: keeps each offset
/// within its content, follows a caret that changed, moves the children to
/// match, and returns the new states.
pub(crate) fn settle(
  boxes: &mut [LayoutBox],
  states: &HashMap<BoxKey, ScrollState>,
  measure: &dyn Measure,
) -> HashMap<BoxKey, ScrollState> {
  let mut next = HashMap::new();
  // Parents come first, so an outer element is settled before the ones
  // inside it, which then move with it.
  for i in 0..boxes.len() {
    let Content::Element(e) = &boxes[i].content else {
      continue;
    };
    if !e.style.scroll {
      continue;
    }
    let cursor = e.text_cursor;
    let padding_clips = cursor.is_some() && e.style.clip;
    let request = e.scroll_to;
    let key = boxes[i].key.clone();
    let old = states.get(&key).cloned().unwrap_or_default();
    let Point { x: ox, y: oy } = old.offset;
    let c = content_box(&boxes[i]);
    // Children were moved by `sign * ox` across: right, right to left.
    let mirrored = boxes[i].direction.is_right_to_left();
    let sign = if mirrored { 1.0 } else { -1.0 };

    // How far the content reaches, as if not scrolled: to the right, or
    // to the left when right to left.
    let (mut left, mut right, mut bottom) =
      (c.x, c.x + c.width, c.y + c.height);
    for &child in &boxes[i].children {
      let r = boxes[child].rect;
      left = left.min(r.x - sign * ox);
      right = right.max(r.x + r.width - sign * ox);
      bottom = bottom.max(r.y + r.height + oy);
    }
    // The caret, as if not scrolled, while it is shown.
    let mut follow = None;
    let mut caret = None;
    if let Some(cursor) = cursor.filter(|c| c.show_caret)
      && let Some(t) = first_text(boxes, i)
      && let Content::Text { text, .. } = &boxes[t].content
    {
      let mut h = DefaultHasher::new();
      text.hash(&mut h);
      follow = Some((cursor, h.finish()));
      if let Some(r) = cursor_geometry(&boxes[t], &cursor, measure).caret {
        let r = Rect::new(r.x - sign * ox, r.y + oy, r.width, r.height);
        left = left.min(r.x);
        right = right.max(r.x + r.width);
        bottom = bottom.max(r.y + r.height);
        caret = Some(r);
      }
    }
    let across = if mirrored {
      c.x - left
    } else {
      right - (c.x + c.width)
    };
    let max = (across.max(0.0), (bottom - (c.y + c.height)).max(0.0));
    // A new request from the element moves it (M16).
    let (mut x, mut y) = (ox, oy);
    let mut applied = old.applied;
    if let Some(r) = request
      && applied != Some(r.serial)
    {
      x = r.x.unwrap_or(x);
      y = r.y.unwrap_or(y);
      applied = Some(r.serial);
    }
    let (mut x, mut y) = (x.clamp(0.0, max.0), y.clamp(0.0, max.1));
    if let Some(r) = caret
      && follow != old.follow
    {
      // How far the children move across, and the least that shows the
      // caret.
      let moved = sign * x;
      if r.x + moved < c.x {
        x = sign * (c.x - r.x);
      } else if r.x + r.width + moved > c.x + c.width {
        x = sign * (c.x + c.width - r.x - r.width);
      }
      if r.y - y < c.y {
        y = r.y - c.y;
      } else if r.y + r.height - y > c.y + c.height {
        y = r.y + r.height - (c.y + c.height);
      }
      x = x.clamp(0.0, max.0);
      y = y.clamp(0.0, max.1);
    }
    if (x, y) != (ox, oy) {
      for child in boxes[i].children.clone() {
        shift(boxes, child, sign * (x - ox), oy - y);
      }
    }
    // Text reaching past an end of a text field keeps the padding there as
    // a margin. An end it does not pass is left alone, for a letter that
    // leans out of its box.
    if padding_clips {
      let before = if mirrored { max.0 - x } else { x };
      let after = max.0 - before;
      let b = &boxes[i].rect;
      let left = if before > 0.5 { c.x } else { b.x };
      let right = if after > 0.5 {
        c.x + c.width
      } else {
        b.x + b.width
      };
      if before > 0.5 || after > 0.5 {
        let area = Rect::new(left, b.y, right - left, b.height);
        for child in boxes[i].children.clone() {
          clip_across(boxes, child, area);
        }
      }
    }
    next.insert(
      key,
      ScrollState {
        offset: Point::new(x, y),
        max: max.into(),
        follow,
        applied,
        mirrored,
      },
    );
  }
  next
}

/// How wide a scrollbar is where it can be grabbed, and while the pointer
/// is over it, in logical pixels.
pub const SCROLLBAR_WIDTH: f32 = 12.0;
/// How wide a scrollbar's thumb is drawn while the pointer is not over it.
pub const SCROLLBAR_THIN: f32 = 4.0;
/// The shortest a thumb gets, so it can always be grabbed.
const MIN_THUMB: f32 = 24.0;

/// A scrollbar on a scrolling element (M15).
#[derive(Clone, Debug, PartialEq)]
pub struct Scrollbar {
  /// The scrolling element.
  pub key: BoxKey,
  /// Which way it runs.
  pub axis: Axis,
  /// What the thumb runs along, in window coordinates.
  pub track: Rect,
  /// The part that is dragged.
  pub thumb: Rect,
  /// The area it may draw into: the element's, inside every clipping
  /// parent.
  pub clip: Rect,
  /// The box drawn last inside the element, as an index into
  /// [`Layout::boxes`]: the bar is drawn after it, over the content and
  /// under any layer.
  pub after: usize,
  /// How far one page moves: the size of what can be seen.
  pub page: f32,
}

/// A scrollbar as a window draws it now (M35, D0044): how far it has
/// widened under the pointer, and how far it has faded in, each from 0 to
/// 1.
#[derive(Clone, Debug, PartialEq)]
pub struct ShownScrollbar {
  /// Where it is.
  pub bar: Scrollbar,
  /// 0 while thin, 1 while wide, as under the pointer or dragged.
  pub wide: f32,
  /// 0 while hidden, 1 while fully shown.
  pub shown: f32,
}

impl Scrollbar {
  /// The scroll offset that puts the thumb's start at `start`, measured
  /// along the track from its start, given the largest offset `max`.
  pub fn offset_for(
    &self,
    start: f32,
    max: f32,
  ) -> f32 {
    let (track, thumb) = if self.axis == Axis::Vertical {
      (self.track.height, self.thumb.height)
    } else {
      (self.track.width, self.thumb.width)
    };
    let room = (track - thumb).max(0.0);
    if room <= 0.0 {
      0.0
    } else {
      (start / room).clamp(0.0, 1.0) * max
    }
  }
}

/// The last box inside box `i`, itself if it has no children.
fn last_inside(
  boxes: &[LayoutBox],
  i: usize,
) -> usize {
  match boxes[i].children.last() {
    Some(&c) => last_inside(boxes, c),
    None => i,
  }
}

impl Layout {
  /// The scrollbars to show: one for each direction in which a scrolling
  /// element's content is larger than it is, unless the element turns
  /// them off (`Style::scrollbars`). Inner bars come before outer ones.
  pub fn scrollbars(&self) -> Vec<Scrollbar> {
    let mut bars = Vec::new();
    for (i, b) in self.boxes.iter().enumerate().rev() {
      let Content::Element(e) = &b.content else {
        continue;
      };
      if !e.style.scroll || !e.style.scrollbars {
        continue;
      }
      let Some(state) = self.scroll.get(&b.key) else {
        continue;
      };
      let border = e.style.border.width;
      let inner = Rect::new(
        b.rect.x + border,
        b.rect.y + border,
        (b.rect.width - 2.0 * border).max(0.0),
        (b.rect.height - 2.0 * border).max(0.0),
      );
      let view = content_box(b);
      let clip = b.rect.intersect(&b.clip);
      let after = last_inside(&self.boxes, i);
      let both = state.max.x > 0.5 && state.max.y > 0.5;
      // Where two bars meet, each stops short of the other.
      let corner = if both { SCROLLBAR_WIDTH } else { 0.0 };
      let thumb = |track: f32, view: f32, max: f32, offset: f32| {
        let length =
          (track * view / (view + max)).clamp(MIN_THUMB.min(track), track);
        let start = if max > 0.0 {
          offset / max * (track - length)
        } else {
          0.0
        };
        (start, length)
      };
      // The vertical bar is at the end: on the left, right to left.
      let end = if state.mirrored {
        inner.x
      } else {
        inner.x + inner.width - SCROLLBAR_WIDTH
      };
      if state.max.y > 0.5 && inner.height > 0.0 {
        let track = Rect::new(
          end,
          inner.y,
          SCROLLBAR_WIDTH,
          (inner.height - corner).max(0.0),
        );
        let (start, length) =
          thumb(track.height, view.height, state.max.y, state.offset.y);
        bars.push(Scrollbar {
          key: b.key.clone(),
          axis: Axis::Vertical,
          track,
          thumb: Rect::new(track.x, track.y + start, track.width, length),
          clip,
          after,
          page: view.height,
        });
      }
      if state.max.x > 0.5 && inner.width > 0.0 {
        // It stops short of the vertical bar, on whichever side it is.
        let track = Rect::new(
          if state.mirrored {
            inner.x + corner
          } else {
            inner.x
          },
          inner.y + inner.height - SCROLLBAR_WIDTH,
          (inner.width - corner).max(0.0),
          SCROLLBAR_WIDTH,
        );
        let (start, length) =
          thumb(track.width, view.width, state.max.x, state.left_offset());
        bars.push(Scrollbar {
          key: b.key.clone(),
          axis: Axis::Horizontal,
          track,
          thumb: Rect::new(track.x + start, track.y, length, track.height),
          clip,
          after,
          page: view.width,
        });
      }
    }
    bars
  }

  /// The scrollbar under the window point (`x`, `y`), if nothing else is
  /// drawn over it there.
  pub fn scrollbar_at(
    &self,
    x: f32,
    y: f32,
  ) -> Option<Scrollbar> {
    let top = self.top_at(x, y)?;
    self.scrollbars().into_iter().find(|bar| {
      let owner = self.index_of(&bar.key);
      bar.track.contains(x, y)
        && bar.clip.contains(x, y)
        // The topmost box there is the element or inside it, not a layer.
        && owner.is_some_and(|o| (o..=bar.after).contains(&top))
    })
  }

  /// Scrolls the element `key` to `x` across and `y` down, leaving an axis
  /// that is `None` as it is (M15). `x` is measured from the left, as
  /// [`Layout::scroll_extent`] gives it, even right to left. Returns true
  /// when it moved; it shows after the next [`Layout::update`].
  pub fn scroll_to(
    &mut self,
    key: &BoxKey,
    x: Option<f32>,
    y: Option<f32>,
  ) -> bool {
    let Some(state) = self.scroll.get_mut(key) else {
      return false;
    };
    let Point { x: ox, y: oy } = state.offset;
    let moved = (
      x.map_or(ox, |x| state.across(x))
        .clamp(0.0, state.max.x),
      y.unwrap_or(oy).clamp(0.0, state.max.y),
    );
    if moved == (ox, oy) {
      return false;
    }
    state.offset = moved.into();
    self.done = None;
    true
  }

  /// Scrolls the deepest scrolling element under the window point (`x`,
  /// `y`) by (`dx`, `dy`) logical pixels: positive shows more of what is
  /// right and below. When it is already as far as it goes, the element
  /// around it scrolls instead. Returns true when something scrolled; it
  /// shows after the next [`Layout::update`].
  pub fn scroll_by(
    &mut self,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
  ) -> bool {
    // The scrolling elements from the topmost box under the point up.
    let mut under: Vec<BoxKey> = Vec::new();
    let mut at = self.top_at(x, y);
    while let Some(i) = at {
      let b = &self.boxes[i];
      if matches!(&b.content, Content::Element(e) if e.style.scroll) {
        under.push(b.key.clone());
      }
      at = self.parents[i];
    }
    for key in under {
      let Some(state) = self.scroll.get_mut(&key) else {
        continue;
      };
      let Point { x: ox, y: oy } = state.offset;
      // Right to left, showing more of the right is going back.
      let dx = if state.mirrored { -dx } else { dx };
      let moved = Point::new(
        (ox + dx).clamp(0.0, state.max.x),
        (oy + dy).clamp(0.0, state.max.y),
      );
      if moved != Point::new(ox, oy) {
        state.offset = moved;
        self.done = None;
        return true;
      }
    }
    false
  }

  /// Scrolls each scrolling element around the element `key`, the
  /// innermost first, just enough to show it whole, or its start when it
  /// is larger than the room (M35). Windows do this when focus
  /// moves, so a focused tab or row is never out of sight. Returns true
  /// when something moved; it shows after the next [`Layout::update`].
  pub fn reveal(
    &mut self,
    key: &BoxKey,
  ) -> bool {
    let Some(i) = self.index_of(key) else {
      return false;
    };
    let target = self.boxes[i].rect;
    // How far the moves so far have shifted the target.
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut moved = false;
    let mut at = self.parents[i];
    while let Some(p) = at {
      at = self.parents[p];
      let b = &self.boxes[p];
      if !matches!(&b.content, Content::Element(e) if e.style.scroll) {
        continue;
      }
      let room = content_box(b);
      let key = b.key.clone();
      let Some((from, _)) = self.scroll_extent(&key) else {
        continue;
      };
      let need = |start: f32, size: f32, lo: f32, len: f32| {
        if start < lo || size > len {
          start - lo
        } else if start + size > lo + len {
          start + size - (lo + len)
        } else {
          0.0
        }
      };
      let dx = need(target.x - sx, target.width, room.x, room.width);
      let dy = need(target.y - sy, target.height, room.y, room.height);
      if (dx != 0.0 || dy != 0.0)
        && self.scroll_to(&key, Some(from.x + dx), Some(from.y + dy))
      {
        moved = true;
        let (now, _) = self.scroll_extent(&key).unwrap_or((from, from));
        sx += now.x - from.x;
        sy += now.y - from.y;
      }
    }
    moved
  }

  /// How far the scrolling element `key` is scrolled, and the largest
  /// offset its content allows, or `None` when it does not scroll (M15).
  /// Across is measured from the left, even right to left.
  pub fn scroll_extent(
    &self,
    key: &BoxKey,
  ) -> Option<(Point, Point)> {
    self
      .scroll
      .get(key)
      .map(|s| (Point::new(s.left_offset(), s.offset.y), s.max))
  }

  /// Where the element `key` is scrolled to, and the size of its box
  /// inside its border and padding: what can be seen (M16). Across is
  /// measured from the element's start: its right, right to left.
  pub fn viewport(
    &self,
    key: &BoxKey,
  ) -> Option<dovetail_core::Viewport> {
    let b = &self.boxes[self.index_of(key)?];
    let c = content_box(b);
    let (x, y) = self.scroll_offset(key);
    Some(dovetail_core::Viewport { x, y, width: c.width, height: c.height })
  }

  /// How far the element `key` is scrolled, or (0, 0).
  pub fn scroll_offset(
    &self,
    key: &BoxKey,
  ) -> (f32, f32) {
    self
      .scroll
      .get(key)
      .map_or((0.0, 0.0), |s| s.offset.into())
  }
}
