//! Pointer cursors (M32, decision D0040): each window shows the cursor its
//! session chooses, through winit, on every system.

use dovetail_core::CursorIcon;
use winit::window::{CursorIcon as WinitIcon, Window};

use super::Shell;

impl Shell {
  /// Gives each window's session the cursor of the drag in progress, if
  /// any, and sets the cursor of each window whose choice changed. Run
  /// once after each batch of events, when sessions have updated.
  ///
  /// Every window gets the drag's cursor, because the system shows the
  /// cursor of the window that holds the pointer, which is not always the
  /// one under it.
  pub(super) fn show_cursors(&mut self) {
    let drag = self.drag.as_ref().map(|d| d.data().cursor());
    for entry in self.windows.values_mut() {
      let Some(ui) = entry.ui.as_mut() else {
        continue;
      };
      ui.session.set_drag_cursor(drag);
      if let Some(icon) = ui.session.take_cursor_change() {
        show(&entry.window, icon);
      }
    }
  }
}

/// Shows `icon` over `window`.
fn show(
  window: &Window,
  icon: CursorIcon,
) {
  match winit_icon(icon) {
    Some(shape) => {
      window.set_cursor_visible(true);
      window.set_cursor(shape);
    },
    None => window.set_cursor_visible(false),
  }
}

/// winit's shape of the same name; `None` for [`CursorIcon::Hidden`].
fn winit_icon(icon: CursorIcon) -> Option<WinitIcon> {
  Some(match icon {
    CursorIcon::Hidden => return None,
    CursorIcon::Default => WinitIcon::Default,
    CursorIcon::ContextMenu => WinitIcon::ContextMenu,
    CursorIcon::Help => WinitIcon::Help,
    CursorIcon::Pointer => WinitIcon::Pointer,
    CursorIcon::Progress => WinitIcon::Progress,
    CursorIcon::Wait => WinitIcon::Wait,
    CursorIcon::Cell => WinitIcon::Cell,
    CursorIcon::Crosshair => WinitIcon::Crosshair,
    CursorIcon::Text => WinitIcon::Text,
    CursorIcon::VerticalText => WinitIcon::VerticalText,
    CursorIcon::Alias => WinitIcon::Alias,
    CursorIcon::Copy => WinitIcon::Copy,
    CursorIcon::Move => WinitIcon::Move,
    CursorIcon::NoDrop => WinitIcon::NoDrop,
    CursorIcon::NotAllowed => WinitIcon::NotAllowed,
    CursorIcon::Grab => WinitIcon::Grab,
    CursorIcon::Grabbing => WinitIcon::Grabbing,
    CursorIcon::EResize => WinitIcon::EResize,
    CursorIcon::NResize => WinitIcon::NResize,
    CursorIcon::NeResize => WinitIcon::NeResize,
    CursorIcon::NwResize => WinitIcon::NwResize,
    CursorIcon::SResize => WinitIcon::SResize,
    CursorIcon::SeResize => WinitIcon::SeResize,
    CursorIcon::SwResize => WinitIcon::SwResize,
    CursorIcon::WResize => WinitIcon::WResize,
    CursorIcon::EwResize => WinitIcon::EwResize,
    CursorIcon::NsResize => WinitIcon::NsResize,
    CursorIcon::NeswResize => WinitIcon::NeswResize,
    CursorIcon::NwseResize => WinitIcon::NwseResize,
    CursorIcon::ColResize => WinitIcon::ColResize,
    CursorIcon::RowResize => WinitIcon::RowResize,
    CursorIcon::AllScroll => WinitIcon::AllScroll,
    CursorIcon::ZoomIn => WinitIcon::ZoomIn,
    CursorIcon::ZoomOut => WinitIcon::ZoomOut,
    // A shape added to core later shows the arrow until it is mapped.
    _ => WinitIcon::Default,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Every shape core has.
  const ALL: [CursorIcon; 35] = [
    CursorIcon::Default,
    CursorIcon::ContextMenu,
    CursorIcon::Help,
    CursorIcon::Pointer,
    CursorIcon::Progress,
    CursorIcon::Wait,
    CursorIcon::Cell,
    CursorIcon::Crosshair,
    CursorIcon::Text,
    CursorIcon::VerticalText,
    CursorIcon::Alias,
    CursorIcon::Copy,
    CursorIcon::Move,
    CursorIcon::NoDrop,
    CursorIcon::NotAllowed,
    CursorIcon::Grab,
    CursorIcon::Grabbing,
    CursorIcon::EResize,
    CursorIcon::NResize,
    CursorIcon::NeResize,
    CursorIcon::NwResize,
    CursorIcon::SResize,
    CursorIcon::SeResize,
    CursorIcon::SwResize,
    CursorIcon::WResize,
    CursorIcon::EwResize,
    CursorIcon::NsResize,
    CursorIcon::NeswResize,
    CursorIcon::NwseResize,
    CursorIcon::ColResize,
    CursorIcon::RowResize,
    CursorIcon::AllScroll,
    CursorIcon::ZoomIn,
    CursorIcon::ZoomOut,
    CursorIcon::Hidden,
  ];

  #[test]
  fn each_shape_is_winits_shape_of_the_same_name() {
    for icon in ALL {
      match winit_icon(icon) {
        Some(shape) => assert_eq!(shape.name(), icon.name(), "{icon:?}"),
        None => assert_eq!(icon, CursorIcon::Hidden),
      }
    }
  }
}
