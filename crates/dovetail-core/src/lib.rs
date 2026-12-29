//! Component contracts, identity, events and reactive state for Dovetail UI.
//!
//! This crate depends on no other Dovetail crate. Everything here can be
//! used from plain Rust; the `ui!` macro (M03) generates the same calls.
//!
//! - A [`Component`] has typed properties and builds a [`View`].
//! - A [`Tree`] holds component instances. Each has a [`ComponentId`] that is
//!   never reused.
//! - [`BuildContext::use_state`] gives a component a [`Signal`]: reactive
//!   state with a `Copy` handle (decision D0010).
//! - Reading a signal while building subscribes the component; changing it
//!   marks the component, and [`Tree::update`] builds it again.
//! - A [`Callback`] carries a typed event from a child to its parent.
//! - [`View::keyed`] keeps list items' instances and state when the list
//!   changes.
//! - Removing a component drops its state and subscriptions.
//!
//! The component tree and its state belong to the UI thread.

#[doc(hidden)]
pub mod __private;
mod animate;
mod appearance;
mod bind;
mod check;
mod clipboard;
mod clock;
mod crash;
mod cursor;
mod date;
mod dialogs;
mod drag;
mod element;
mod files;
mod focus;
mod frame;
mod geometry;
mod identity;
mod input;
mod kept;
mod locale;
pub mod log;
mod log_file;
mod menu;
mod panics;
mod picture;
mod reactive;
mod rich;
mod saved;
mod screen;
mod settings;
mod shell;
mod task;
mod toplevel;
mod tree;
mod view;
mod window;

pub use animate::{Animate, Curve, Transition, use_animated};
pub use appearance::{
  SystemAppearance, set_system_appearance, system_appearance,
};
pub use bind::{Bind, Binding};
pub use check::CheckState;
pub use clipboard::{
  ClipFormat, ClipboardError, clipboard_format, clipboard_text, open_url,
  set_clipboard_formats, set_clipboard_text,
};
pub use clock::now;
pub use crash::{CrashReport, crash_reports, crash_reports_in};
pub use cursor::{CursorHandler, CursorIcon, CursorQuery};
pub use date::{
  Date, MAX_YEAR, MIN_YEAR, Meridiem, ParseDateError, Time, Weekday,
  days_in_month, is_leap_year, today,
};
pub use dialogs::{
  FileDialog, FileDialogKind, FileFilter, NoDialog, show_file_dialog,
};
pub use drag::{
  DragData, DragEnd, DragMove, DropEvent, DropHandler, DropKind, follow_drag,
  mark_drag_followed, start_drag, start_drag_watched,
};
pub use element::{
  Align, Border, Color, Corners, Edges, Element, ElementKind, FontWeight,
  ItemPlace, Justify, Layer, Length, Role, ScrollRequest, Shadow, SortOrder,
  Style, TextCursor, ValueRange, Viewport, WindowStyle,
};
pub use files::{
  Args, DroppedFiles, KeepFileError, add_to_system_recent, app_settings_dir,
  args, on_open_files, open_folder, queue_open_files, settings_dir,
  write_whole,
};
pub use focus::FocusTarget;
pub use frame::{frame_requested, request_frame};
pub use geometry::{Axis, Point, Rect, Size};
pub use identity::{Identity, identity, set_identity};
pub use input::{
  AccessAction, ImeEvent, KeyCode, KeyEvent, KeyHandler, Modifiers, NamedKey,
  PointerButton, PointerEvent, PointerHandler, PointerKind, WheelEvent,
  WheelSource,
};
pub use kept::{Setting, Settings, SettingsReadError, WrongLine};
pub use locale::{LayoutDirection, Locale, LocaleError};
pub use menu::{MenuIcon, MenuItemSpec, MenuKey, MenuModel, MenuSpec};
pub use panics::{PanicReport, Rescue, on_panic};
pub use picture::{Fit, ICON_SCALE, Picture, PictureKind};
pub use reactive::{
  ComponentId, Signal, StateError, create_signal, owner, with_owner,
};
pub use rich::{
  FontFamily, ParagraphStyle, RichText, SpanStyle, TextAlign, TextSpan,
};
pub use saved::{SavedReadError, SavedWindows};
pub use screen::{
  FRAME_ROOM, Monitor, SavedMonitor, SavedWindow, ScreenRect, monitor_at,
  monitors,
};
pub use settings::{
  MAX_TEXT_SCALE, MIN_TEXT_SCALE, SystemSettings, caret_blink,
  double_click_distance, double_click_time, overlay_scrollbars, reduce_motion,
  set_system_settings, system_format_locale, system_locale, system_settings,
  text_scale,
};
pub use shell::{
  IconPixels, Notification, NotificationHandle, NotifyError, ShellEvent,
  SystemIcon, TaskbarProgress, TaskbarState, Tray, TraySpec, notify,
  set_attention, set_badge, set_taskbar_progress, set_tray, taskbar,
  tray_shown,
};
pub use task::{
  Cancelled, Progress, Task, TaskContext, TaskEnd, TaskPriority, spawn_task,
  spawn_task_with,
};
pub use toplevel::{Window, WindowProps};
pub use tree::{
  BuildContext, Invalidation, Tree, Update, context_from, current_component,
  provide_context, use_context, use_state,
};
pub use view::{Callback, Children, Component, ComponentView, View, ViewKey};
pub use window::{
  AppWindow, CloseGuard, HostWindow, WindowLimits, WindowPlace, WindowState,
  app_windows, bring_to_front,
};

/// What a host needs: the desktop crate, the session, and test hosts.
///
/// An application does not call these. A host installs its windows,
/// clipboard, shell, menus and dialogs through them, and drives the
/// frame, tasks and queued events. Test fakes, such as [`MemoryShell`](host::MemoryShell)
/// and [`TestClock`](host::TestClock), are here too. The traits gain methods more
/// often than the rest of the crate; a method added later has a default.
pub mod host {
  pub use crate::clipboard::{
    Clipboard, MemoryClipboard, UrlOpener, set_clipboard, set_url_opener,
  };
  pub use crate::clock::{Clock, TestClock, set_clock};
  pub use crate::date::{DateSource, set_date_source, set_today};
  pub use crate::dialogs::{FileDialogs, file_dialogs, set_file_dialogs};
  pub use crate::drag::{
    StartedDrag, drag_followed, drag_follower, end_drag_follow,
    take_started_drag,
  };
  pub use crate::element::CanvasSource;
  pub use crate::files::{
    FolderOpener, SystemRecent, clear_open_files_handler, deliver_open_files,
    set_folder_opener, set_system_recent,
  };
  pub use crate::focus::{focus_done, pending_focus};
  pub use crate::frame::start_frame;
  pub use crate::log::{Sink as LogSink, set_sink as set_log_sink};
  pub use crate::menu::{NativeMenus, native_menus, set_native_menus};
  pub use crate::panics::{
    install_panic_hook, payload_text, run_rescues, take_panic_report,
  };
  pub use crate::reactive::{RuntimeStats, runtime_stats, set_on_change};
  pub use crate::screen::set_monitors;
  pub use crate::shell::{
    MemoryShell, NotificationSpec, ShellWaker, SystemShell,
    deliver_shell_events, memory_shell, notifications_waiting,
    queue_shell_event, set_shell_waker, set_system_shell, shell_events_waiting,
    system_shell,
  };
  pub use crate::task::{
    next_timer, run_task_messages, set_task_priority_setter, set_task_waker,
    tasks_running, timers_waiting,
  };
  pub use crate::tree::provided_by;
  pub use crate::window::{
    WindowHost, WindowRequest, set_app_windows, set_window_host,
    take_close_request, take_close_requests, take_kept_open, window_host,
  };
}
