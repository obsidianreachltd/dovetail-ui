//! Where editable text's caret and selection go, and the place in the text
//! under the pointer (M06).

use dovetail_core::{Element, TextCursor};

use crate::{BoxKey, Content, Layout, LayoutBox, Measure, Rect};

/// The rectangles that show a [`TextCursor`], in window coordinates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CursorGeometry {
  /// One rectangle for each line the selection covers.
  pub selection: Vec<Rect>,
  /// The caret, when it is shown.
  pub caret: Option<Rect>,
  /// Underlines below text an input method is composing, one for each
  /// line it covers.
  pub composing: Vec<Rect>,
}

/// The first text box inside box `index` of `boxes`, or `index` itself
/// when it is text.
pub fn first_text(
  boxes: &[LayoutBox],
  index: usize,
) -> Option<usize> {
  let b = boxes.get(index)?;
  if matches!(b.content, Content::Text { .. }) {
    return Some(index);
  }
  b.children
    .iter()
    .find_map(|&c| first_text(boxes, c))
}

/// Where `cursor` is drawn over `text_box`, a text box laid out with the
/// same `measure`.
pub fn cursor_geometry(
  text_box: &LayoutBox,
  cursor: &TextCursor,
  measure: &dyn Measure,
) -> CursorGeometry {
  let (Content::Text { .. }, Some(lines)) =
    (&text_box.content, &text_box.lines)
  else {
    return CursorGeometry::default();
  };
  let (start, end) = (
    cursor.caret.min(cursor.anchor),
    cursor.caret.max(cursor.anchor),
  );
  let r = text_box.rect;
  let mut geometry = CursorGeometry::default();
  for (i, line) in lines.lines.iter().enumerate() {
    let y = r.y + line.y;
    let h = line.height;
    let (at, line_end) = (line.range.start, line.range.end);
    let size = line.pieces.first().map_or(14.0, |p| p.style.size);
    if start < end && start <= line_end && end > at {
      for (x0, x1) in lines
        .selection(i, start.max(at), end.min(line_end), measure)
        .unwrap_or_default()
      {
        geometry
          .selection
          .push(Rect::new(r.x + x0, y, x1 - x0, h));
      }
      if end > line_end && line.ends_paragraph {
        // The line break is selected too: show a little of it, at the
        // line's end.
        let x = if line.rtl {
          line.x - size * 0.3
        } else {
          line.x + line.width
        };
        geometry
          .selection
          .push(Rect::new(r.x + x, y, size * 0.3, h));
      }
    }
    if let Some((from, to)) = cursor.composing
      && from < to
      && from <= line_end
      && to > at
    {
      // Just above the bottom of the line, under the descenders.
      let thickness = (size / 16.0).max(1.0);
      for (x0, x1) in lines
        .selection(i, from.max(at), to.min(line_end), measure)
        .unwrap_or_default()
      {
        geometry.composing.push(Rect::new(
          r.x + x0,
          y + h - thickness * 2.0,
          x1 - x0,
          thickness,
        ));
      }
    }
  }
  if cursor.show_caret
    && let Some(i) = lines.line_of(cursor.caret)
  {
    let line = &lines.lines[i];
    let x = lines
      .caret_x(i, cursor.caret, measure)
      .unwrap_or(0.0);
    geometry.caret = Some(Rect::new(r.x + x, r.y + line.y, 1.0, line.height));
  }
  geometry
}

/// A move of the caret by laid-out lines (M26).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineMove {
  /// To the line above, at the same place across.
  Up,
  /// To the line below, at the same place across.
  Down,
  /// To the start of the line.
  Home,
  /// To the end of the line, before spaces where it wraps.
  End,
}

impl Layout {
  /// Where the caret of the first text inside the element `key` goes from
  /// byte `caret` for `how`, and how far across it is, from the text's
  /// left edge (M26). `goal` keeps Up and Down to the same place across
  /// as the first of them. `None` when the element holds no text.
  pub fn caret_move(
    &self,
    key: &BoxKey,
    caret: usize,
    how: LineMove,
    goal: Option<f32>,
    measure: &dyn Measure,
  ) -> Option<(usize, f32)> {
    let index = first_text(&self.boxes, self.index_of(key)?)?;
    let b = &self.boxes[index];
    let (Content::Text { text, .. }, Some(lines)) = (&b.content, &b.lines)
    else {
      return None;
    };
    let i = lines.line_of(caret)?;
    let x = match goal {
      Some(x) => x,
      None => lines.caret_x(i, caret, measure)?,
    };
    let line = &lines.lines[i];
    let to = match how {
      LineMove::Up if i == 0 => 0,
      LineMove::Up => lines.byte_in_line(i - 1, x, measure)?,
      LineMove::Down if i + 1 == lines.lines.len() => text.len(),
      LineMove::Down => lines.byte_in_line(i + 1, x, measure)?,
      LineMove::Home => line.range.start,
      LineMove::End if line.ends_paragraph => line.range.end,
      LineMove::End => {
        let t =
          text[line.range.clone()].trim_end_matches([' ', '\u{3000}', '\t']);
        line.range.start + t.len()
      },
    };
    Some((to, x))
  }

  /// The byte of the first text inside the element `key` nearest to the
  /// window point (`x`, `y`): where a click there puts the caret. `None`
  /// when there is no such element or it holds no text.
  pub fn text_at(
    &self,
    key: &BoxKey,
    x: f32,
    y: f32,
    measure: &dyn Measure,
  ) -> Option<usize> {
    let index = first_text(&self.boxes, self.index_of(key)?)?;
    let b = &self.boxes[index];
    let (Content::Text { .. }, Some(lines)) = (&b.content, &b.lines) else {
      return None;
    };
    Some(lines.byte_at(x - b.rect.x, y - b.rect.y, measure))
  }

  /// Where the caret of the element `key` is, shown or not: where an
  /// input method puts its candidate window. `None` when the element has
  /// no text cursor.
  pub fn caret_rect(
    &self,
    key: &BoxKey,
    measure: &dyn Measure,
  ) -> Option<Rect> {
    let index = self.index_of(key)?;
    let Content::Element(e) = &self.boxes[index].content else {
      return None;
    };
    let cursor = TextCursor { show_caret: true, ..e.text_cursor? };
    let text = &self.boxes[first_text(&self.boxes, index)?];
    cursor_geometry(text, &cursor, measure).caret
  }

  /// The element `key`, if it is laid out.
  pub fn element(
    &self,
    key: &BoxKey,
  ) -> Option<&Element> {
    match &self.boxes[self.index_of(key)?].content {
      Content::Element(e) => Some(e),
      Content::Text { .. } | Content::Picture { .. } => None,
    }
  }

  /// Where box `key` is, in window coordinates.
  pub fn rect_of(
    &self,
    key: &BoxKey,
  ) -> Option<Rect> {
    Some(self.boxes[self.index_of(key)?].rect)
  }

  /// The element with a wheel handler under the point: the topmost box
  /// there, or the nearest element above it that has one (M09).
  pub fn wheel_target_at(
    &self,
    x: f32,
    y: f32,
  ) -> Option<BoxKey> {
    let i = self.above(
      self.top_at(x, y)?,
      |b| matches!(&b.content, Content::Element(e) if e.on_wheel.is_some()),
    )?;
    Some(self.boxes[i].key.clone())
  }

  /// The elements with a drop handler under the point, nearest first: the
  /// topmost box there or the nearest element above it that has one, then
  /// each one further out (M10).
  pub fn drop_targets_at(
    &self,
    x: f32,
    y: f32,
  ) -> Vec<BoxKey> {
    let mut out = Vec::new();
    let mut at = self.top_at(x, y);
    while let Some(i) = at {
      if matches!(&self.boxes[i].content, Content::Element(e) if e.on_drop.is_some())
      {
        out.push(self.boxes[i].key.clone());
      }
      at = self.parents[i];
    }
    out
  }

  /// The element with a pointer handler under the point: the topmost box
  /// there, or the nearest element above it that has one.
  pub fn pointer_target_at(
    &self,
    x: f32,
    y: f32,
  ) -> Option<BoxKey> {
    let i = self.above(
      self.top_at(x, y)?,
      |b| matches!(&b.content, Content::Element(e) if e.on_pointer.is_some()),
    )?;
    Some(self.boxes[i].key.clone())
  }

  /// The element to tell of moves with no button held, under the point:
  /// the topmost box there, or the nearest element above it, that has a
  /// handler for them.
  pub fn pointer_move_target_at(
    &self,
    x: f32,
    y: f32,
  ) -> Option<BoxKey> {
    let i = self.above(self.top_at(x, y)?, |b| {
      matches!(&b.content, Content::Element(e) if e.on_pointer_move.is_some())
    })?;
    Some(self.boxes[i].key.clone())
  }

  /// The elements with a hover handler under the point, nearest first:
  /// every one from the topmost box there out (M15). A layer counts as
  /// inside the element it belongs to.
  pub fn hover_targets_at(
    &self,
    x: f32,
    y: f32,
  ) -> Vec<BoxKey> {
    self.elements_with(x, y, |e| e.on_hover.is_some())
  }

  /// The elements to tell that the pointer moved onto them, under the
  /// point, nearest first (D0062). A layer counts as inside the element it
  /// belongs to.
  pub fn pointer_enter_targets_at(
    &self,
    x: f32,
    y: f32,
  ) -> Vec<BoxKey> {
    self.elements_with(x, y, |e| e.on_pointer_enter.is_some())
  }

  /// The elements under the point that `wanted` picks, nearest first.
  fn elements_with(
    &self,
    x: f32,
    y: f32,
    wanted: impl Fn(&Element) -> bool,
  ) -> Vec<BoxKey> {
    let mut found = Vec::new();
    let mut at = self.top_at(x, y);
    while let Some(i) = at {
      if matches!(&self.boxes[i].content, Content::Element(e) if wanted(e)) {
        found.push(self.boxes[i].key.clone());
      }
      at = self.parents[i];
    }
    found
  }

  /// Every element under the point, nearest first: the topmost box there
  /// and each element round it (M32). A layer counts as inside the
  /// element it belongs to.
  pub fn elements_at(
    &self,
    x: f32,
    y: f32,
  ) -> Vec<BoxKey> {
    self.elements_from(self.top_at(x, y))
  }

  /// True when the topmost box at the point is `key`'s or inside it, so a
  /// click there reaches it (M20). A layer counts as inside the element it
  /// belongs to.
  pub fn is_hit_at(
    &self,
    key: &BoxKey,
    x: f32,
    y: f32,
  ) -> bool {
    self
      .top_at(x, y)
      .and_then(|i| self.above(i, |b| b.key == *key))
      .is_some()
  }

  /// The element `key` and every element round it, nearest first (M32).
  /// Empty when it is not laid out.
  pub fn elements_round(
    &self,
    key: &BoxKey,
  ) -> Vec<BoxKey> {
    self.elements_from(self.index_of(key))
  }

  /// Box `at`, if it is an element, and every element round it.
  fn elements_from(
    &self,
    mut at: Option<usize>,
  ) -> Vec<BoxKey> {
    let mut found = Vec::new();
    while let Some(i) = at {
      if matches!(&self.boxes[i].content, Content::Element(_)) {
        found.push(self.boxes[i].key.clone());
      }
      at = self.parents[i];
    }
    found
  }

  /// The elements with a focus-within handler that hold the element
  /// `focus`, nearest first, itself included (M15).
  pub fn focus_within_targets(
    &self,
    focus: &BoxKey,
  ) -> Vec<BoxKey> {
    let mut found = Vec::new();
    let mut at = self.index_of(focus);
    while let Some(i) = at {
      if matches!(&self.boxes[i].content, Content::Element(e) if e.on_focus_within.is_some())
      {
        found.push(self.boxes[i].key.clone());
      }
      at = self.parents[i];
    }
    found
  }
  /// The element with a context menu handler at the point: the topmost
  /// box there, or the nearest element above it that has one (M15).
  pub fn context_menu_target_at(
    &self,
    x: f32,
    y: f32,
  ) -> Option<BoxKey> {
    let i = self.above(
      self.top_at(x, y)?,
      |b| matches!(&b.content, Content::Element(e) if e.on_context_menu.is_some()),
    )?;
    Some(self.boxes[i].key.clone())
  }

  /// The element with a context menu handler that holds the element
  /// `focus`, itself included (M15).
  pub fn context_menu_target_for(
    &self,
    focus: &BoxKey,
  ) -> Option<BoxKey> {
    let i = self.above(
      self.index_of(focus)?,
      |b| matches!(&b.content, Content::Element(e) if e.on_context_menu.is_some()),
    )?;
    Some(self.boxes[i].key.clone())
  }
}
