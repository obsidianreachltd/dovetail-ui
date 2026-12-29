//! Windows, event loop, input and platform integration for Dovetail UI.
//!
//! This crate wraps winit behind Dovetail's own types, so a change in winit
//! changes only this crate. An application implements [`Application`] and
//! calls [`run`].
//!
//! ```no_run
//! use dovetail_desktop::{run, Application, Context, Frame, WindowId, WindowOptions};
//! use dovetail_render::Color;
//!
//! struct Hello;
//!
//! impl Application for Hello {
//!     fn started(&mut self, cx: &mut Context<'_>) {
//!         cx.open_window(WindowOptions::new("Hello")).expect("window");
//!     }
//!
//!     fn draw(&mut self, _cx: &mut Context<'_>, _window: WindowId, frame: &mut Frame) {
//!         frame.clear(Color::hex(0x1e66f5));
//!     }
//! }
//!
//! run(Hello).expect("event loop");
//! ```
//!
//! Most applications are made of components instead, and run them with
//! [`run_windows`]: each [`Window`](dovetail_core::Window) they show is
//! one of the application's windows.
//!
//! Windows are drawn only when something asks for it (decision D0008): when
//! a window opens, resizes, changes display scale, or when the application
//! calls [`Context::request_redraw`].

mod access;
mod app;
mod appearance;
mod cf_html;
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
mod dbus;
mod dev;
mod dialogs;
mod files;
mod geometry;
pub mod install;
#[cfg(all(unix, not(target_os = "macos")))]
mod linux_shell;
mod logging;
mod platform;
// The pieces the prototypes use, only with the `prototypes` feature.
#[cfg(feature = "prototypes")]
#[doc(hidden)]
pub mod prototype_files;
/// The M27 prototype's name for [`install`].
#[cfg(feature = "prototypes")]
#[doc(hidden)]
pub use install as prototype_package;
#[cfg(feature = "prototypes")]
#[doc(hidden)]
pub mod prototype_print;
#[cfg(feature = "prototypes")]
#[doc(hidden)]
pub mod prototype_shell;
mod settings;
mod shell;
mod system_settings;
mod xbel;

pub use app::{
  Application, Context, Error, ExitPolicy, Frame, Pumped, SystemError,
  WindowId, WindowOptions, WindowStats, run, run_windows, run_windows_with,
};
pub use dovetail_core::{KeyCode, KeyEvent, Modifiers, NamedKey, Size};
pub use dovetail_render::PhysicalSize;
pub use files::{Instance, single_instance};
pub use geometry::WindowInfo;
pub use settings::settings_dir;
pub use shell::toast_activator;

/// Prints `doc` without the print dialog (M24), and says how it ended. For
/// checks by hand and tests; applications print with
/// `dovetail_print::Printing`, which shows the dialog.
///
/// On Windows it prints on the printer named `printer` with its own
/// settings. With `output`, a printer that writes files, such as
/// "Microsoft Print to PDF", writes to it. On macOS it needs `output`, on
/// the main thread: the system saves the job there as a PDF, on paper the
/// size of the first page, whatever `printer` is.
///
/// # Errors
///
/// [`PrintError::System`](dovetail_print::PrintError::System) when there
/// is no such printer, the printer refuses, or this system cannot.
pub fn print_without_dialog(
  printer: &str,
  output: Option<&std::path::Path>,
  doc: &dovetail_print::PrintDocument,
) -> Result<dovetail_print::PrintOutcome, dovetail_print::PrintError> {
  #[cfg(windows)]
  {
    platform::windows_printer::print_to(printer, output, doc)
      .map_err(dovetail_print::PrintError::System)
  }
  #[cfg(target_os = "macos")]
  {
    let _ = printer;
    output
      .ok_or_else(|| "macOS prints without the dialog only to a file.".into())
      .and_then(|path| platform::macos_printer::print_to_file(path, doc))
      .map_err(dovetail_print::PrintError::System)
  }
  #[cfg(not(any(windows, target_os = "macos")))]
  {
    let _ = (printer, output, doc);
    Err(dovetail_print::PrintError::System(
      "Printing without the dialog is for Windows and macOS only.".into(),
    ))
  }
}
