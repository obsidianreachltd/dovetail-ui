//! Pointer cursors (M32, decision D0040).
//!
//! An element asks for a cursor with [`Element::cursor`](crate::Element::cursor),
//! or works one out from where the pointer is with
//! [`Element::cursor_at`](crate::Element::cursor_at). The session chooses
//! the cursor the window shows from the element under the pointer, and
//! the desktop shows it.

use std::fmt;
use std::rc::Rc;

use crate::input::Modifiers;

/// The shape of the pointer over an element.
///
/// The shapes are those of CSS's `cursor` property, by the same names,
/// and those of winit. Each system shows its own picture for a shape, and
/// shows the arrow for a shape it does not have: on Windows, `Grab`,
/// `Grabbing` and `Move` show the four-way arrow, and `ContextMenu`,
/// `Cell`, `Alias`, `Copy`, `ZoomIn` and `ZoomOut` show the arrow.
///
/// Controls use only shapes that look right on every system:
///
/// | Over | Shape |
/// |---|---|
/// | most things, and anything disabled | [`Default`](CursorIcon::Default) |
/// | text that can be typed in or selected | [`Text`](CursorIcon::Text) |
/// | a link | [`Pointer`](CursorIcon::Pointer) |
/// | a point to pick, such as a colour area | [`Crosshair`](CursorIcon::Crosshair) |
/// | a splitter between columns, or a column's edge | [`ColResize`](CursorIcon::ColResize) |
/// | a splitter between rows | [`RowResize`](CursorIcon::RowResize) |
/// | something busy | [`Progress`](CursorIcon::Progress) |
/// | something being dragged | [`Grabbing`](CursorIcon::Grabbing) |
///
/// Buttons, menu items, tabs, scroll bars and sliders keep the arrow, as
/// on each system.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CursorIcon {
  /// The system's arrow. The default.
  #[default]
  Default,
  /// A context menu is available.
  ContextMenu,
  /// Help is available.
  Help,
  /// A link: usually a pointing hand.
  Pointer,
  /// Work is going on, but the window still answers: usually an arrow
  /// with a spinner.
  Progress,
  /// The window cannot be used until work ends: usually a spinner alone.
  Wait,
  /// A cell, or a set of cells, can be selected.
  Cell,
  /// A cross, for picking a point.
  Crosshair,
  /// Text that can be selected: usually an I-beam.
  Text,
  /// Vertical text that can be selected.
  VerticalText,
  /// A link or shortcut is to be made.
  Alias,
  /// Something is to be copied.
  Copy,
  /// Something is to be moved.
  Move,
  /// A drop is not allowed here.
  NoDrop,
  /// What was asked for will not be done.
  NotAllowed,
  /// Something can be grabbed and dragged: usually an open hand.
  Grab,
  /// Something is being dragged: usually a closed hand.
  Grabbing,
  /// An edge is to be moved right.
  EResize,
  /// An edge is to be moved up.
  NResize,
  /// A corner is to be moved up and right.
  NeResize,
  /// A corner is to be moved up and left.
  NwResize,
  /// An edge is to be moved down.
  SResize,
  /// A corner is to be moved down and right.
  SeResize,
  /// A corner is to be moved down and left.
  SwResize,
  /// An edge is to be moved left.
  WResize,
  /// Something can be resized left and right.
  EwResize,
  /// Something can be resized up and down.
  NsResize,
  /// Something can be resized up-right and down-left.
  NeswResize,
  /// Something can be resized up-left and down-right.
  NwseResize,
  /// A column can be resized left and right.
  ColResize,
  /// A row can be resized up and down.
  RowResize,
  /// Something can be scrolled in any direction.
  AllScroll,
  /// Something can be zoomed in.
  ZoomIn,
  /// Something can be zoomed out.
  ZoomOut,
  /// No pointer is shown, as over a canvas that draws its own.
  Hidden,
}

impl CursorIcon {
  /// The shape's name in CSS, such as `"col-resize"`. [`Hidden`](CursorIcon::Hidden)
  /// is `"none"`.
  pub fn name(self) -> &'static str {
    match self {
      CursorIcon::Default => "default",
      CursorIcon::ContextMenu => "context-menu",
      CursorIcon::Help => "help",
      CursorIcon::Pointer => "pointer",
      CursorIcon::Progress => "progress",
      CursorIcon::Wait => "wait",
      CursorIcon::Cell => "cell",
      CursorIcon::Crosshair => "crosshair",
      CursorIcon::Text => "text",
      CursorIcon::VerticalText => "vertical-text",
      CursorIcon::Alias => "alias",
      CursorIcon::Copy => "copy",
      CursorIcon::Move => "move",
      CursorIcon::NoDrop => "no-drop",
      CursorIcon::NotAllowed => "not-allowed",
      CursorIcon::Grab => "grab",
      CursorIcon::Grabbing => "grabbing",
      CursorIcon::EResize => "e-resize",
      CursorIcon::NResize => "n-resize",
      CursorIcon::NeResize => "ne-resize",
      CursorIcon::NwResize => "nw-resize",
      CursorIcon::SResize => "s-resize",
      CursorIcon::SeResize => "se-resize",
      CursorIcon::SwResize => "sw-resize",
      CursorIcon::WResize => "w-resize",
      CursorIcon::EwResize => "ew-resize",
      CursorIcon::NsResize => "ns-resize",
      CursorIcon::NeswResize => "nesw-resize",
      CursorIcon::NwseResize => "nwse-resize",
      CursorIcon::ColResize => "col-resize",
      CursorIcon::RowResize => "row-resize",
      CursorIcon::AllScroll => "all-scroll",
      CursorIcon::ZoomIn => "zoom-in",
      CursorIcon::ZoomOut => "zoom-out",
      CursorIcon::Hidden => "none",
    }
  }
}

impl fmt::Display for CursorIcon {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str(self.name())
  }
}

/// Where the pointer is inside an element, as a [`CursorHandler`] is
/// asked about it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CursorQuery {
  /// Position from the element's left edge, in logical pixels.
  pub x: f32,
  /// Position from the element's top edge, in logical pixels.
  pub y: f32,
  /// The byte of the element's first text child nearest the pointer, as
  /// in [`PointerEvent::text_at`](crate::PointerEvent::text_at). `None`
  /// when the element has no text.
  pub text_at: Option<usize>,
  /// The modifier keys held.
  pub modifiers: Modifiers,
}

impl CursorQuery {
  /// The pointer at (`x`, `y`) from the element's corner, with no text
  /// under it and no modifiers. Change the fields for others.
  pub fn new(
    x: f32,
    y: f32,
  ) -> CursorQuery {
    CursorQuery {
      x,
      y,
      text_at: None,
      modifiers: Modifiers::default(),
    }
  }
}

/// Works out an element's cursor from where the pointer is inside it, for
/// [`Element::cursor_at`](crate::Element::cursor_at).
///
/// It returns `None` when it has no opinion there: the element's own
/// [`Element::cursor`](crate::Element::cursor) is used, then the elements
/// round it.
///
/// The session calls it while it chooses a cursor, when the pointer moves,
/// a button or a modifier key changes, and after layout: not while a
/// component builds. It must only read, and quickly. It must not set
/// signals.
///
/// Two handlers are equal only if they are the same handler.
pub struct CursorHandler(Rc<CursorFn>);

/// What a [`CursorHandler`] runs.
type CursorFn = dyn Fn(&CursorQuery) -> Option<CursorIcon>;

impl CursorHandler {
  /// A handler that runs `handler`.
  pub fn new(
    handler: impl Fn(&CursorQuery) -> Option<CursorIcon> + 'static
  ) -> Self {
    CursorHandler(Rc::new(handler))
  }

  /// The cursor the handler asks for at `query`, if any.
  pub fn handle(
    &self,
    query: &CursorQuery,
  ) -> Option<CursorIcon> {
    (self.0)(query)
  }
}

impl<F: Fn(&CursorQuery) -> Option<CursorIcon> + 'static> From<F>
  for CursorHandler
{
  fn from(handler: F) -> Self {
    CursorHandler::new(handler)
  }
}

impl Clone for CursorHandler {
  fn clone(&self) -> Self {
    CursorHandler(Rc::clone(&self.0))
  }
}

impl PartialEq for CursorHandler {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    Rc::ptr_eq(&self.0, &other.0)
  }
}

impl fmt::Debug for CursorHandler {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str("CursorHandler")
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_default_is_the_arrow() {
    assert_eq!(CursorIcon::default(), CursorIcon::Default);
  }

  #[test]
  fn names_are_css_names() {
    assert_eq!(CursorIcon::ColResize.name(), "col-resize");
    assert_eq!(CursorIcon::NotAllowed.to_string(), "not-allowed");
    assert_eq!(CursorIcon::Hidden.name(), "none");
  }

  #[test]
  fn a_handler_answers_by_place() {
    let h = CursorHandler::new(|q| (q.x > 10.0).then_some(CursorIcon::Pointer));
    assert_eq!(h.handle(&CursorQuery::new(5.0, 0.0)), None);
    assert_eq!(
      h.handle(&CursorQuery::new(15.0, 0.0)),
      Some(CursorIcon::Pointer)
    );
  }

  #[test]
  fn an_element_asks_for_nothing_until_told() {
    use crate::{Element, ElementKind};
    let plain = Element::new(ElementKind::Box);
    assert_eq!((plain.cursor, plain.busy), (None, false));
    assert!(plain.cursor_at.is_none());
    let asked = Element::new(ElementKind::Box)
      .cursor(CursorIcon::Text)
      .cursor_at(CursorHandler::new(|_| None))
      .busy(true);
    assert_eq!(asked.cursor, Some(CursorIcon::Text));
    assert!(asked.cursor_at.is_some());
    assert!(asked.busy);
  }

  #[test]
  fn handlers_are_equal_only_to_themselves() {
    let a = CursorHandler::new(|_| None);
    let b = CursorHandler::new(|_| None);
    assert_eq!(a, a.clone());
    assert_ne!(a, b);
  }
}
