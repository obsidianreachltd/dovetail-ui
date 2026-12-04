//! The pointer's shape (M32, decision D0040).
//!
//! The session chooses the cursor the window shows from the elements
//! under the pointer, and chooses again when the pointer moves, a button
//! or a modifier key changes, a drag starts or ends, and after layout.
//! The window asks [`Session::take_cursor_change`] after each of these,
//! and sets its cursor only when the choice changed.

use dovetail_core::{CursorIcon, CursorQuery, Element, Modifiers};
use dovetail_layout::BoxKey;

use crate::Session;

impl Session {
  /// The cursor the window should show now; `None` while the pointer is
  /// outside the window. It is chosen in this order (D0040):
  ///
  /// 1. while a scroll bar's thumb is dragged: the arrow;
  /// 2. while an element holds the pointer, after a press on it: that
  ///    element's cursor, wherever the pointer is;
  /// 3. during drag and drop from this window: the drag's cursor;
  /// 4. over a scroll bar: the arrow;
  /// 5. inside a busy element: [`CursorIcon::Progress`];
  /// 6. inside a disabled element: the arrow;
  /// 7. the nearest element, from the topmost one under the pointer
  ///    outwards, whose [`Element::cursor_at`] gives a cursor or that has
  ///    an [`Element::cursor`];
  /// 8. otherwise the arrow.
  pub fn cursor_icon(&self) -> Option<CursorIcon> {
    self.cursor_icon
  }

  /// The cursor to show, when it changed since the window last set it.
  /// The window calls this after each event and update, and sets its
  /// cursor when it gets one. After the pointer leaves and comes back the
  /// cursor is given again, as the system may have changed it meanwhile.
  pub fn take_cursor_change(&mut self) -> Option<CursorIcon> {
    let now = self.cursor_icon?;
    if self.cursor_shown == Some(now) {
      return None;
    }
    self.cursor_shown = Some(now);
    Some(now)
  }

  /// The modifier keys held changed, as a cursor that depends on them may
  /// too (M32). True when the cursor changed.
  pub fn set_modifiers(
    &mut self,
    modifiers: Modifiers,
  ) -> bool {
    self.modifiers = modifiers;
    self.refresh_cursor()
  }

  /// Something is being dragged from this window and shows `cursor`, from
  /// [`DragData::cursor`](dovetail_core::DragData::cursor); `None` when the
  /// drag ends (M32). True when the cursor changed.
  pub fn set_drag_cursor(
    &mut self,
    cursor: Option<CursorIcon>,
  ) -> bool {
    if self.drag_cursor == cursor {
      return false;
    }
    self.drag_cursor = cursor;
    self.refresh_cursor()
  }

  /// Chooses the cursor again. True when it changed.
  pub(crate) fn refresh_cursor(&mut self) -> bool {
    let now = self.choose_cursor();
    let changed = now != self.cursor_icon;
    self.cursor_icon = now;
    if now.is_none() {
      self.cursor_shown = None;
    }
    changed
  }

  /// The cursor by the order on [`Session::cursor_icon`].
  fn choose_cursor(&self) -> Option<CursorIcon> {
    let (x, y) = self.pointer;
    if x.is_nan() || y.is_nan() {
      return None;
    }
    if self.bar_drag.is_some() {
      return Some(CursorIcon::Default);
    }
    if let Some((key, ..)) = &self.captured {
      let held = self.layout.elements_round(key);
      if !held.is_empty() {
        return Some(self.cursor_on(&held));
      }
    }
    if let Some(cursor) = self.drag_cursor {
      return Some(cursor);
    }
    if self.layout.scrollbar_at(x, y).is_some() {
      return Some(CursorIcon::Default);
    }
    Some(self.cursor_on(&self.layout.elements_at(x, y)))
  }

  /// The cursor over `path`, a list of elements from the nearest out.
  fn cursor_on(
    &self,
    path: &[BoxKey],
  ) -> CursorIcon {
    let elements: Vec<(&BoxKey, &Element)> = path
      .iter()
      .filter_map(|k| Some((k, self.layout.element(k)?)))
      .collect();
    if elements.iter().any(|(_, e)| e.busy) {
      return CursorIcon::Progress;
    }
    if elements.iter().any(|(_, e)| e.disabled) {
      return CursorIcon::Default;
    }
    for (key, element) in &elements {
      if let Some(handler) = &element.cursor_at
        && let Some(query) = self.cursor_query(key)
        && let Some(cursor) = handler.handle(&query)
      {
        return cursor;
      }
      if let Some(cursor) = element.cursor {
        return cursor;
      }
    }
    CursorIcon::Default
  }

  /// Where the pointer is inside element `key`, for its cursor handler.
  fn cursor_query(
    &self,
    key: &BoxKey,
  ) -> Option<CursorQuery> {
    let (x, y) = self.pointer;
    let rect = self.layout.rect_of(key)?;
    let mut query = CursorQuery::new(x - rect.x, y - rect.y);
    query.text_at = self
      .layout
      .text_at(key, x, y, self.measure.as_ref());
    query.modifiers = self.modifiers;
    Some(query)
  }
}
