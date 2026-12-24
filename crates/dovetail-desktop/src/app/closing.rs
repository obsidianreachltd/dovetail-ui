//! Closing windows (M19). On macOS a window closed while it is changing to
//! or from full screen comes back: AppKit finishes the change by showing
//! it again, and nothing is left to close it. So such a window is kept
//! until the change ends, and closed then. The application no longer
//! counts it as open meanwhile.

use std::sync::Arc;
use std::time::{Duration, Instant};

use dovetail_render::WindowSurface;
use winit::window::Window;

use super::{Shell, WindowEntry};

/// How often to look whether a window can close yet.
const LOOK_AGAIN: Duration = Duration::from_millis(20);

/// A window to close once it stops changing to or from full screen.
pub(super) struct Closing {
  /// Kept so the window shows its last frame. It goes before the window.
  _surface: WindowSurface,
  window: Arc<Window>,
}

impl Shell {
  /// Closes a window, at once or when it stops changing to or from full
  /// screen. Its components go at once either way.
  pub(super) fn remove_window(
    &mut self,
    id: winit::window::WindowId,
  ) {
    let Some(entry) = self.windows.remove(&id) else {
      return;
    };
    if crate::platform::changing_full_screen(&entry.window) {
      let WindowEntry { window, surface, .. } = entry;
      self
        .closing
        .push(Closing { _surface: surface, window });
    }
  }

  /// Closes the windows that were changing to or from full screen and have
  /// stopped, and says when to look next if any are left.
  pub(super) fn finish_closing(&mut self) -> Option<Instant> {
    self
      .closing
      .retain(|c| crate::platform::changing_full_screen(&c.window));
    // real time: the system's animation takes real time.
    (!self.closing.is_empty()).then(|| Instant::now() + LOOK_AGAIN)
  }
}
