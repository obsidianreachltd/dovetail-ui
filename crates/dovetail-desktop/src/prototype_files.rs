//! Platform pieces for `prototypes/file-drop` (M21), whose report answers
//! the open questions in the M21 plan. The `unsafe` code they need lives
//! in `platform/` (D0013); this is its safe face.
//!
//! Not a lasting interface: M21's real one replaces it once D0032 is
//! decided.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

#[cfg(target_os = "macos")]
use crate::platform::macos_files;
#[cfg(windows)]
use crate::platform::windows_files;
#[cfg(all(unix, not(target_os = "macos")))]
use crate::platform::x11_windows;

/// What a drag of files from the system did over a window. Points are in
/// physical pixels from the window's top-left corner.
#[derive(Clone, Debug, PartialEq)]
pub enum SystemDrop {
  /// Files came over the window.
  Enter {
    /// The files.
    files: Vec<PathBuf>,
    /// Where.
    point: (f64, f64),
  },
  /// The files moved over the window.
  Over {
    /// Where.
    point: (f64, f64),
  },
  /// The files left the window, or the drag was given up.
  Leave,
  /// The files were let go over the window.
  Drop {
    /// The files.
    files: Vec<PathBuf>,
    /// Where.
    point: (f64, f64),
  },
}

/// How a drag out of the application ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragOutEnd {
  /// Another program took a copy.
  Taken,
  /// Let go somewhere that does not take files.
  Refused,
  /// Given up with Escape.
  Cancelled,
}

fn raw(window: &Window) -> Option<RawWindowHandle> {
  window.window_handle().ok().map(|h| h.as_raw())
}

/// Which loop runs a drag out on Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragLoop {
  /// The shell's `SHDoDragDrop`, with its own drop source and a picture of
  /// the files.
  Shell,
  /// OLE's `DoDragDrop`, with our drop source and no picture.
  Ole,
}

/// Our own drop target on a window. It is taken away when this is dropped.
pub struct DropTarget {
  #[cfg(windows)]
  _target: windows_files::DropTarget,
}

/// Registers a drop target of our own on `window`, which must be made
/// without winit's (`with_drag_and_drop(false)`). `handler` is told what
/// the drag does, and answers whether the files would be taken at that
/// point. Windows only.
///
/// # Errors
///
/// On other systems, and when OLE refuses.
pub fn register_drop_target(
  window: &Window,
  handler: impl Fn(SystemDrop) -> bool + 'static,
) -> Result<DropTarget, String> {
  #[cfg(windows)]
  {
    let Some(RawWindowHandle::Win32(h)) = raw(window) else {
      return Err("no Win32 window".into());
    };
    windows_files::register_drop_target(h.hwnd.get(), Box::new(handler))
      .map(|t| DropTarget { _target: t })
      .map_err(|e| format!("RegisterDragDrop failed: {e:#x}"))
  }
  #[cfg(not(windows))]
  {
    let _ = (window, handler);
    Err("only on Windows".into())
  }
}

/// Tells `handler` where files dragged over `window` are on every move,
/// and refuses the drop where it answers false, by adding
/// `draggingUpdated:` to winit's window delegate. Entering, leaving and
/// dropping still come as winit's file events. macOS only: false
/// elsewhere.
pub fn track_drags(
  window: &Arc<Window>,
  handler: impl Fn(SystemDrop) -> bool + 'static,
) -> bool {
  #[cfg(target_os = "macos")]
  {
    let Some(RawWindowHandle::AppKit(h)) = raw(window) else {
      return false;
    };
    let (for_height, for_scale) = (Arc::clone(window), Arc::clone(window));
    macos_files::track_drags(
      h.ns_view.as_ptr(),
      Box::new(move || {
        let size = for_height.inner_size();
        f64::from(size.height) / for_height.scale_factor()
      }),
      Box::new(move |drop| {
        let scale = for_scale.scale_factor();
        handler(match drop {
          SystemDrop::Over { point } => SystemDrop::Over {
            point: (point.0 * scale, point.1 * scale),
          },
          other => other,
        })
      }),
    )
  }
  #[cfg(not(target_os = "macos"))]
  {
    let _ = (window, handler);
    false
  }
}

/// Where the pointer is in `window`, in physical pixels from its top-left
/// corner, read from the system rather than from window events. `None`
/// where the system does not say, as on Wayland.
pub fn pointer_in(window: &Window) -> Option<(f64, f64)> {
  match raw(window)? {
    #[cfg(windows)]
    RawWindowHandle::Win32(h) => windows_files::pointer_in(h.hwnd.get()),
    #[cfg(target_os = "macos")]
    RawWindowHandle::AppKit(h) => {
      let scale = window.scale_factor();
      let height = f64::from(window.inner_size().height) / scale;
      macos_files::pointer_in(h.ns_view.as_ptr(), height)
        .map(|(x, y)| (x * scale, y * scale))
    },
    #[cfg(all(unix, not(target_os = "macos")))]
    RawWindowHandle::Xlib(h) => x11_windows::pointer_in(h.window),
    #[cfg(all(unix, not(target_os = "macos")))]
    RawWindowHandle::Xcb(h) => {
      x11_windows::pointer_in(std::ffi::c_ulong::from(h.window.get()))
    },
    _ => None,
  }
}

/// Drags `files` out of `window` to other programs, until the buttons are
/// let go. With no button held, they drop at once where the pointer is.
/// Windows only for now.
///
/// # Errors
///
/// On other systems, and when the shell refuses.
pub fn drag_out(
  window: &Window,
  files: &[&Path],
  drag_loop: DragLoop,
) -> Result<DragOutEnd, String> {
  #[cfg(windows)]
  {
    let Some(RawWindowHandle::Win32(h)) = raw(window) else {
      return Err("no Win32 window".into());
    };
    let drag_loop = match drag_loop {
      DragLoop::Shell => windows_files::DragLoop::Shell,
      DragLoop::Ole => windows_files::DragLoop::Ole,
    };
    windows_files::drag_out(h.hwnd.get(), files, drag_loop)
      .map_err(|e| format!("dragging out failed: {e:#x}"))
  }
  #[cfg(not(windows))]
  {
    let _ = (window, files, drag_loop);
    Err("not yet on this system".into())
  }
}

/// Moves the pointer to `point`, in physical pixels in `window`, for
/// automatic checks. Windows only: false elsewhere.
pub fn move_pointer(
  window: &Window,
  point: (i32, i32),
) -> bool {
  match raw(window) {
    #[cfg(windows)]
    Some(RawWindowHandle::Win32(h)) => {
      windows_files::move_pointer(h.hwnd.get(), point)
    },
    _ => {
      let _ = point;
      false
    },
  }
}

/// Presses or lets go of the primary button where the pointer is, as real
/// input, for automatic checks. Windows only: false elsewhere.
pub fn press_primary(down: bool) -> bool {
  #[cfg(windows)]
  {
    windows_files::press_primary(down)
  }
  #[cfg(not(windows))]
  {
    let _ = down;
    false
  }
}

/// Whether `window` is the one in front, as the system says. Windows
/// only: false elsewhere.
pub fn is_in_front(window: &Window) -> bool {
  match raw(window) {
    #[cfg(windows)]
    Some(RawWindowHandle::Win32(h)) => windows_files::is_in_front(h.hwnd.get()),
    _ => false,
  }
}

/// Starts listening for files the system asks the application to open.
/// Call it after the event loop is made and before it runs. macOS only:
/// false elsewhere, where files come on the command line.
pub fn listen_for_open_files() -> bool {
  #[cfg(target_os = "macos")]
  {
    macos_files::listen_for_open_files()
  }
  #[cfg(not(target_os = "macos"))]
  {
    false
  }
}

/// Calls `handler` with files the system asks the application to open,
/// starting with any that came before. macOS only.
pub fn on_open_files(handler: impl Fn(Vec<PathBuf>) + 'static) {
  #[cfg(target_os = "macos")]
  {
    macos_files::on_open_files(Box::new(handler));
  }
  #[cfg(not(target_os = "macos"))]
  {
    let _ = handler;
  }
}

/// A named pipe that later copies of the application write to. Windows
/// only; elsewhere a Unix socket needs no `unsafe`.
pub struct Pipe {
  #[cfg(windows)]
  pipe: windows_files::Pipe,
}

impl Pipe {
  /// Makes the pipe `\\.\pipe\name`. `None` when another copy has it, or
  /// on other systems.
  pub fn create(name: &str) -> Option<Pipe> {
    #[cfg(windows)]
    {
      windows_files::Pipe::create(name).map(|pipe| Pipe { pipe })
    }
    #[cfg(not(windows))]
    {
      let _ = name;
      None
    }
  }

  /// Waits for the next copy to write, and gives what it wrote.
  pub fn next(&self) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
      self.pipe.next()
    }
    #[cfg(not(windows))]
    {
      None
    }
  }
}
