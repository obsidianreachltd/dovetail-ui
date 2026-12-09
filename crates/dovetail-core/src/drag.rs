//! Drag and drop (M10, decision D0016).
//!
//! A pointer handler starts a drag with [`start_drag`], usually once the
//! pointer has moved a few pixels with the button held. From then on the
//! window sends [`DropEvent`]s to the elements with an
//! [`Element::on_drop`](crate::Element::on_drop) handler under the pointer,
//! in this window or in another Dovetail window, and the source element
//! gets no more pointer events. When the button is let go, the target
//! under the pointer gets the drop, and the source is told how the drag
//! ended.
//!
//! A source can also be told where the pointer is on each move
//! ([`start_drag_watched`]), and a window can follow the pointer while the
//! drag lasts, as a torn-off dock tab's does (M32).

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use crate::cursor::CursorIcon;
use crate::geometry::Point;
use crate::reactive::Owned;
use crate::view::Callback;
use crate::window::HostWindow;

/// What is being dragged: a value of any type, such as a panel's id.
/// Targets look inside with [`DragData::get`]. Two are equal only if they
/// are the same value with the same cursor.
///
/// While it is dragged the pointer shows [`CursorIcon::Grabbing`], unless
/// [`DragData::with_cursor`] gives another (M32).
#[derive(Clone)]
pub struct DragData {
  value: Rc<dyn Any>,
  cursor: CursorIcon,
}

impl DragData {
  /// Wraps `value`.
  pub fn new<T: 'static>(value: T) -> DragData {
    DragData {
      value: Rc::new(value),
      cursor: CursorIcon::Grabbing,
    }
  }

  /// The value, if it is a `T`.
  pub fn get<T: 'static>(&self) -> Option<&T> {
    self.value.downcast_ref()
  }

  /// Shows `cursor` while the data is dragged, instead of
  /// [`CursorIcon::Grabbing`] (M32), such as [`CursorIcon::Copy`] for a
  /// drag that copies.
  pub fn with_cursor(
    mut self,
    cursor: CursorIcon,
  ) -> DragData {
    self.cursor = cursor;
    self
  }

  /// The pointer's shape while the data is dragged (M32).
  pub fn cursor(&self) -> CursorIcon {
    self.cursor
  }
}

impl PartialEq for DragData {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    Rc::ptr_eq(&self.value, &other.value) && self.cursor == other.cursor
  }
}

impl fmt::Debug for DragData {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.debug_struct("DragData")
      .field("cursor", &self.cursor)
      .finish_non_exhaustive()
  }
}

/// How a drag ended, as its source is told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DragEnd {
  /// A target took the drop.
  Dropped,
  /// The drag was given up with Escape, or let go over a window but not
  /// over anything that takes it.
  Cancelled,
  /// Let go outside every Dovetail window, or, while a window follows the
  /// drag ([`follow_drag`]), anywhere no target takes it. `screen` is the
  /// point on the screen, in logical pixels, when the system says where
  /// windows are (Wayland does not).
  Outside {
    /// Where on the screen it was let go.
    screen: Option<(f32, f32)>,
  },
}

/// A drag that has been started and not yet picked up by the window.
#[derive(Debug)]
pub struct StartedDrag {
  /// What is dragged.
  pub data: DragData,
  /// Told how the drag ended.
  pub on_end: Callback<DragEnd>,
  /// Told where the pointer is after each move, if the source asked
  /// (M32).
  pub on_move: Option<Callback<DragMove>>,
}

/// Where a drag is, told to its source after each move of the pointer
/// (M32), once the targets under it have been told.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct DragMove {
  /// The pointer on the screen, in logical pixels, when the system says
  /// where windows are (Wayland does not).
  pub screen: Option<Point>,
  /// True when a drop target under the pointer would take the drag.
  pub taken: bool,
}

impl DragMove {
  /// A move to `screen`, taken by a target or not.
  pub fn new(
    screen: Option<Point>,
    taken: bool,
  ) -> Self {
    Self { screen, taken }
  }
}

thread_local! {
  static STARTED: RefCell<Option<StartedDrag>> = const { RefCell::new(None) };
  static FOLLOWER: Cell<Option<(HostWindow, Point)>> = const { Cell::new(None) };
  static FOLLOWED: Cell<bool> = const { Cell::new(false) };
}

/// Starts dragging `data`. Call it from a pointer handler while the button
/// is held. `on_end` is told how the drag ends.
pub fn start_drag(
  data: DragData,
  on_end: Callback<DragEnd>,
) {
  end_drag_follow();
  STARTED.with_borrow_mut(|s| {
    *s = Some(StartedDrag { data, on_end, on_move: None });
  });
}

/// Starts dragging `data`, as [`start_drag`] does, and tells `on_move`
/// where the pointer is after each move (M32). A dock tab uses it to tear
/// off once the pointer leaves its tab bar.
pub fn start_drag_watched(
  data: DragData,
  on_move: Callback<DragMove>,
  on_end: Callback<DragEnd>,
) {
  end_drag_follow();
  STARTED.with_borrow_mut(|s| {
    *s = Some(StartedDrag { data, on_end, on_move: Some(on_move) });
  });
}

/// Makes `window` follow the pointer until the drag in progress ends,
/// held at `grip`, a point in its drawing area in logical pixels (M32).
/// The window is looked past when finding the window and the drop target
/// under the pointer. A [`Window`](crate::Window) does this when its
/// `follows_drag` is set. Systems that do not let a program place its
/// windows, such as Wayland, leave the window where it is.
pub fn follow_drag(
  window: HostWindow,
  grip: Point,
) {
  FOLLOWER.set(Some((window, grip)));
  FOLLOWED.set(true);
}

/// Says that a window will follow the drag in progress, before it has
/// opened (M32). From then on, letting go where no target takes the drag
/// ends it as [`DragEnd::Outside`], as the window is where the user put
/// it. A dock tab calls this when it tears off.
pub fn mark_drag_followed() {
  FOLLOWED.set(true);
}

/// True when a window follows the drag in progress, or will once it opens.
pub fn drag_followed() -> bool {
  FOLLOWED.get()
}

/// The window that follows the drag in progress, and where it is held.
/// The desktop reads it on each move.
pub fn drag_follower() -> Option<(HostWindow, Point)> {
  FOLLOWER.get()
}

/// Forgets the window that followed a drag. The session calls it when the
/// drag ends.
pub fn end_drag_follow() {
  FOLLOWER.set(None);
  FOLLOWED.set(false);
}

/// The drag started since the last call, if any. The window calls this
/// after each pointer event.
pub fn take_started_drag() -> Option<StartedDrag> {
  STARTED.with_borrow_mut(Option::take)
}

/// What a drag did over a drop target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DropKind {
  /// The drag is over the target, at a new point. Return true if the
  /// target would take a drop there.
  Over,
  /// The drag left the target, or ended somewhere else.
  Leave,
  /// The drag was let go over the target. Return true if it was taken.
  Drop,
}

/// A drag over a drop target. The point is relative to the target's
/// top-left corner, and the target's size is given, so it can tell which
/// part of it the pointer is over.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DropEvent {
  /// What happened.
  pub kind: DropKind,
  /// The pointer, across from the target's left edge, in logical pixels.
  pub x: f32,
  /// The pointer, down from the target's top edge, in logical pixels.
  pub y: f32,
  /// The target's width, in logical pixels.
  pub width: f32,
  /// The target's height, in logical pixels.
  pub height: f32,
  /// What is dragged.
  pub data: DragData,
}

impl DropEvent {
  /// A drag of `data` at (`x`, `y`) over a target `width` by `height`.
  pub fn new(
    kind: DropKind,
    (x, y): (f32, f32),
    (width, height): (f32, f32),
    data: DragData,
  ) -> DropEvent {
    DropEvent { kind, x, y, width, height, data }
  }
}

/// Receives drags over an element. For [`DropKind::Over`] and
/// [`DropKind::Drop`] it returns whether it takes the drag at that point;
/// when it does not, the nearest element around it with a handler is asked
/// next.
///
/// It runs as the component that was the [`owner`](crate::owner) when it
/// was made, as a [`Callback`](crate::Callback) does (D0046).
pub struct DropHandler(Rc<Owned<DropFn>>);

/// What a [`DropHandler`] runs.
type DropFn = dyn Fn(&DropEvent) -> bool;

impl DropHandler {
  /// A handler that runs `handler`.
  pub fn new(handler: impl Fn(&DropEvent) -> bool + 'static) -> Self {
    DropHandler(Rc::new(Owned::new(handler)))
  }

  /// Offers `event` to the handler.
  pub fn handle(
    &self,
    event: &DropEvent,
  ) -> bool {
    self.0.with(|run| run(event))
  }
}

impl<F: Fn(&DropEvent) -> bool + 'static> From<F> for DropHandler {
  fn from(handler: F) -> Self {
    DropHandler::new(handler)
  }
}

impl Clone for DropHandler {
  fn clone(&self) -> Self {
    DropHandler(Rc::clone(&self.0))
  }
}

impl PartialEq for DropHandler {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    Rc::ptr_eq(&self.0, &other.0)
  }
}

impl fmt::Debug for DropHandler {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str("DropHandler")
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_drag_grabs_unless_told_otherwise() {
    let data = DragData::new(7u32);
    assert_eq!(data.cursor(), CursorIcon::Grabbing);
    let copy = data.clone().with_cursor(CursorIcon::Copy);
    assert_eq!(copy.cursor(), CursorIcon::Copy);
    assert_eq!(copy.get::<u32>(), Some(&7));
    assert_ne!(data, copy, "the same value with another cursor");
    assert_eq!(data, data.clone());
  }
}
