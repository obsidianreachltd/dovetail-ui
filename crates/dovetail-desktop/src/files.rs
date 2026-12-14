//! Files from the system (M21, D0032): drops from other programs, files a
//! second copy hands to the first, and files the system asks the
//! application to open.
//!
//! - A system drop reaches the window through our own drop target on
//!   Windows, `draggingUpdated:` and winit's file events on macOS, and
//!   winit's file events with the pointer read from the system on X11.
//!   The window turns it into a Dovetail drag of `DroppedFiles`
//!   (`app/system_drop.rs`).
//! - [`single_instance`] makes this copy the first for its name, or hands
//!   its command line to the first and says this copy should end.
//! - Files from other copies, and from macOS's open-file events, are
//!   queued here and given to `dovetail_core::queue_open_files` on the UI
//!   thread.

use std::ffi::{OsStr, OsString};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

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
// Only Windows drags files out yet; the prototype does on every system.
#[cfg_attr(not(any(windows, feature = "prototypes")), allow(dead_code))]
pub enum DragOutEnd {
  /// Another program took a copy.
  Taken,
  /// Let go somewhere that does not take files.
  Refused,
  /// Given up with Escape.
  Cancelled,
}

pub(crate) fn raw(window: &Window) -> Option<RawWindowHandle> {
  window.window_handle().ok().map(|h| h.as_raw())
}

/// Where the pointer is in `window`, in physical pixels from its top-left
/// corner, read from the system rather than from window events. `None`
/// where the system does not say, as on Wayland.
pub(crate) fn pointer_in(window: &Window) -> Option<(f64, f64)> {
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

/// Whether windows get the pointer's place from the system's own drag
/// messages, so a drop can be refused where a target does not take it.
/// Elsewhere the pointer is read while files are over a window.
pub(crate) const EXACT_DROPS: bool = cfg!(any(windows, target_os = "macos"));

/// A window's link to system drops: our drop target on Windows, or
/// `draggingUpdated:` on macOS. Taken away when dropped. The answer the
/// system is given is the window's last: whether a target took the files
/// where they last were. Drops are handled on the next turn of the loop,
/// since the system asks while winit's loop, not ours, runs.
pub(crate) struct WindowDrops {
  #[cfg(windows)]
  _target: windows_files::DropTarget,
  #[cfg(target_os = "macos")]
  view: usize,
  answer: std::rc::Rc<std::cell::Cell<bool>>,
}

impl WindowDrops {
  /// Links `window` to system drops. `handler` queues what the system
  /// says. `None` where the system needs nothing, or when it refuses.
  pub(crate) fn attach(
    window: &std::sync::Arc<Window>,
    handler: impl Fn(SystemDrop) + 'static,
  ) -> Option<WindowDrops> {
    let answer = std::rc::Rc::new(std::cell::Cell::new(false));
    let given = std::rc::Rc::clone(&answer);
    let handler = move |drop: SystemDrop| {
      handler(drop);
      given.get()
    };
    #[cfg(windows)]
    {
      let Some(RawWindowHandle::Win32(h)) = raw(window) else {
        return None;
      };
      match windows_files::register_drop_target(h.hwnd.get(), Box::new(handler))
      {
        Ok(target) => Some(WindowDrops { _target: target, answer }),
        Err(e) => {
          dovetail_core::warning!(
            "files",
            "files cannot be dropped here: {e:#x}"
          );
          None
        },
      }
    }
    #[cfg(target_os = "macos")]
    {
      let Some(RawWindowHandle::AppKit(h)) = raw(window) else {
        return None;
      };
      let view = h.ns_view.as_ptr();
      let (for_height, for_scale) = (
        std::sync::Arc::downgrade(window),
        std::sync::Arc::downgrade(window),
      );
      let tracked = macos_files::track_drags(
        view,
        Box::new(move || {
          for_height.upgrade().map_or(0.0, |w| {
            f64::from(w.inner_size().height) / w.scale_factor()
          })
        }),
        Box::new(move |drop| {
          let scale = for_scale
            .upgrade()
            .map_or(1.0, |w| w.scale_factor());
          handler(match drop {
            SystemDrop::Over { point } => SystemDrop::Over {
              point: (point.0 * scale, point.1 * scale),
            },
            other => other,
          })
        }),
      );
      tracked.then_some(WindowDrops { view: view as usize, answer })
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
      let _ = (window, handler, answer);
      None
    }
  }

  /// Sets the answer the system is given next: whether a target takes the
  /// files where they are.
  pub(crate) fn set_answer(
    &self,
    taken: bool,
  ) {
    self.answer.set(taken);
  }
}

#[cfg(target_os = "macos")]
impl Drop for WindowDrops {
  fn drop(&mut self) {
    macos_files::untrack_drags(self.view as *mut std::ffi::c_void);
  }
}

/// Drags `files` out of `window` to other programs, until the button is
/// let go (Windows). The files must share a folder, as the shell needs.
pub(crate) fn drag_out(
  window: &Window,
  files: &[&Path],
) -> Result<DragOutEnd, String> {
  #[cfg(windows)]
  {
    let Some(RawWindowHandle::Win32(h)) = raw(window) else {
      return Err("no Win32 window".into());
    };
    windows_files::drag_out(h.hwnd.get(), files, windows_files::DragLoop::Shell)
      .map_err(|e| format!("dragging out failed: {e:#x}"))
  }
  #[cfg(not(windows))]
  {
    let _ = (window, files);
    Err("not on this system yet".into())
  }
}

/// Whether files can be dragged out to other programs here.
pub(crate) const DRAG_OUT: bool = cfg!(windows);

// ---------------------------------------------------------------------------
// Files handed to the application from outside its windows.

/// Files waiting for the UI thread, and whether a window should come to
/// the front for them.
struct Inbox {
  files: Vec<PathBuf>,
  forward: bool,
}

static INBOX: Mutex<Inbox> =
  Mutex::new(Inbox { files: Vec::new(), forward: false });

/// Wakes the event loop when files come, once it runs.
type Waker = Box<dyn Fn() + Send>;

static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

/// Queues `files` from another copy or the system for the UI thread. With
/// `forward`, the application's front window comes to the front.
pub(crate) fn hand_in(
  files: Vec<PathBuf>,
  forward: bool,
) {
  if let Ok(mut inbox) = INBOX.lock() {
    inbox.files.extend(files);
    inbox.forward |= forward;
  }
  if let Ok(waker) = WAKER.lock()
    && let Some(wake) = waker.as_ref()
  {
    wake();
  }
}

/// Sets what wakes the event loop when files come.
pub(crate) fn set_waker(wake: Option<Waker>) {
  if let Ok(mut waker) = WAKER.lock() {
    *waker = wake;
  }
}

/// The files waiting, and whether a window should come to the front.
pub(crate) fn take_handed_in() -> (Vec<PathBuf>, bool) {
  INBOX
    .lock()
    .map_or((Vec::new(), false), |mut inbox| {
      (
        std::mem::take(&mut inbox.files),
        std::mem::take(&mut inbox.forward),
      )
    })
}

// ---------------------------------------------------------------------------
// One running copy.

/// The first part of a message from a later copy.
const HEADER: &str = "dovetail-open 1";

/// How long a later copy tries to reach the first before it starts as a
/// copy of its own.
const PATIENCE: Duration = Duration::from_secs(5);

/// The bytes of a part of a message: as they are on Unix, and as UTF-8 on
/// Windows, whose paths are UTF-16 and almost always UTF-8 too.
fn bytes_of(part: &OsStr) -> Vec<u8> {
  #[cfg(unix)]
  {
    use std::os::unix::ffi::OsStrExt;
    part.as_bytes().to_vec()
  }
  #[cfg(not(unix))]
  {
    part.to_string_lossy().into_owned().into_bytes()
  }
}

fn os_of(bytes: &[u8]) -> OsString {
  #[cfg(unix)]
  {
    use std::os::unix::ffi::OsStrExt;
    OsStr::from_bytes(bytes).to_owned()
  }
  #[cfg(not(unix))]
  {
    OsString::from(String::from_utf8_lossy(bytes).into_owned())
  }
}

/// A later copy's message: the header, its folder, then each argument,
/// each ending in a zero byte.
pub(crate) fn encode(
  folder: &Path,
  args: &[OsString],
) -> Vec<u8> {
  let mut message = Vec::new();
  for part in [OsStr::new(HEADER), folder.as_os_str()]
    .into_iter()
    .chain(args.iter().map(OsString::as_os_str))
  {
    message.extend(bytes_of(part));
    message.push(0);
  }
  message
}

/// The folder and arguments in a message, if it is one.
pub(crate) fn decode(message: &[u8]) -> Option<(PathBuf, Vec<OsString>)> {
  let mut parts = message.strip_suffix(&[0])?.split(|b| *b == 0);
  if parts.next()? != HEADER.as_bytes() {
    return None;
  }
  let folder = PathBuf::from(os_of(parts.next()?));
  Some((folder, parts.map(os_of).collect()))
}

/// A name made safe for a pipe or a socket's file.
fn safe_name(name: &str) -> String {
  name
    .chars()
    .map(|c| {
      if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
        c
      } else {
        '_'
      }
    })
    .collect()
}

/// Where a Unix copy's socket is: the user's runtime folder, which only
/// the user can enter, or the temporary folder.
#[cfg(unix)]
fn socket_path(name: &str) -> PathBuf {
  std::env::var_os("XDG_RUNTIME_DIR")
    .filter(|d| !d.is_empty())
    .map_or_else(std::env::temp_dir, PathBuf::from)
    .join(format!("dovetail-{}.sock", safe_name(name)))
}

/// The pipe's name on Windows: one for each user, since pipes are seen
/// by every session on the machine.
#[cfg(windows)]
fn pipe_name(name: &str) -> String {
  let user = std::env::var("USERNAME").unwrap_or_default();
  format!("dovetail-{}-{}", safe_name(name), safe_name(&user))
}

/// The first copy's end, which later copies write to.
struct Listener {
  #[cfg(windows)]
  pipe: windows_files::Pipe,
  #[cfg(unix)]
  socket: std::os::unix::net::UnixListener,
}

impl Listener {
  /// Waits for the next later copy, and gives what it sent.
  fn next(&self) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
      self.pipe.next()
    }
    #[cfg(unix)]
    {
      use std::io::Read;
      let (mut stream, _) = self.socket.accept().ok()?;
      let mut message = Vec::new();
      stream.read_to_end(&mut message).ok()?;
      Some(message)
    }
    #[cfg(not(any(windows, unix)))]
    {
      None
    }
  }
}

enum Start {
  First(Listener),
  Sent,
}

/// Becomes the first copy for `name`, or sends `message` to the first.
fn start(
  name: &str,
  message: &[u8],
) -> io::Result<Start> {
  let give_up = Instant::now() + PATIENCE;
  #[cfg(windows)]
  {
    let name = pipe_name(name);
    if let Some(pipe) = windows_files::Pipe::create(&name) {
      return Ok(Start::First(Listener { pipe }));
    }
    // The first copy has the pipe. It may be busy with another copy for a
    // moment, so try for a while.
    let path = format!(r"\\.\pipe\{name}");
    loop {
      match std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
      {
        Ok(mut pipe) => {
          pipe.write_all(message)?;
          return Ok(Start::Sent);
        },
        Err(e) if Instant::now() > give_up => return Err(e),
        // The first copy ended meanwhile: this one becomes the first.
        Err(_) => {
          if let Some(pipe) = windows_files::Pipe::create(&name) {
            return Ok(Start::First(Listener { pipe }));
          }
          std::thread::sleep(Duration::from_millis(50));
        },
      }
    }
  }
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    let path = socket_path(name);
    loop {
      match UnixStream::connect(&path) {
        Ok(mut stream) => {
          stream.write_all(message)?;
          return Ok(Start::Sent);
        },
        // No first copy, or one that ended without taking its socket
        // away: take its place.
        Err(e)
          if matches!(
            e.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
          ) =>
        {
          let _ = std::fs::remove_file(&path);
          match UnixListener::bind(&path) {
            Ok(socket) => {
              std::fs::set_permissions(
                &path,
                std::fs::Permissions::from_mode(0o600),
              )?;
              return Ok(Start::First(Listener { socket }));
            },
            // Another copy started at the same moment and bound first.
            Err(e) if e.kind() == io::ErrorKind::AddrInUse => {},
            Err(e) => return Err(e),
          }
        },
        Err(e) if Instant::now() > give_up => return Err(e),
        Err(_) => {},
      }
      if Instant::now() > give_up {
        return Err(io::Error::other("no first copy answered"));
      }
      std::thread::sleep(Duration::from_millis(50));
    }
  }
  #[cfg(not(any(windows, unix)))]
  {
    let _ = (name, message, give_up);
    Err(io::Error::other("one copy is not supported here"))
  }
}

/// The name a copy is known by: the one given, the application's id
/// (M27), or the program's file name.
fn copy_name(name: Option<&str>) -> String {
  name
    .map(str::to_owned)
    .or_else(|| {
      dovetail_core::identity()
        .map(|i| i.id)
        .filter(|id| !id.is_empty())
    })
    .or_else(|| {
      std::env::current_exe()
        .ok()?
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
    })
    .unwrap_or_else(|| "dovetail-app".into())
}

/// Which copy of the application this is, from [`single_instance`].
#[must_use = "a copy that handed its files over should end"]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Instance {
  /// The first copy for its name, or one running on its own. It runs.
  First,
  /// A later copy, whose folder and command line went to the first. It
  /// should end.
  HandedOver,
}

/// Keeps one running copy of the application (M21, D0032). Call it at the
/// start of `main`, before the event loop runs.
///
/// - The first copy for `name` gets [`Instance::First`], and runs. Its own
///   command line is its to read, with `dovetail::args()`.
/// - A later copy hands its folder and command line to the first, and
///   gets [`Instance::HandedOver`]: it should end. The first gets the
///   files through `dovetail::on_open_files`, and brings its front window
///   forward.
///
/// `name` is the application's id from its identity (M27) when `None`.
/// A later copy whose first does not answer within a few seconds, or
/// that cannot reach it at all, gets [`Instance::First`] and runs as a
/// copy of its own, so a stuck copy never stops the application starting.
///
/// A `main` that hands files to a copy already running, or else runs:
///
/// ```no_run
/// use dovetail_core::{View, Window, WindowProps};
/// use dovetail_desktop::{Instance, run_windows, single_instance};
///
/// if single_instance(None) == Instance::HandedOver {
///   return;
/// }
/// let root = View::component::<Window>(WindowProps {
///   title: "Notes".into(),
///   ..WindowProps::default()
/// });
/// run_windows(root).expect("the windows ran");
/// ```
pub fn single_instance(name: Option<&str>) -> Instance {
  let name = copy_name(name);
  let folder = std::env::current_dir().unwrap_or_default();
  let args: Vec<OsString> = std::env::args_os().skip(1).collect();
  match start(&name, &encode(&folder, &args)) {
    Ok(Start::Sent) => Instance::HandedOver,
    Ok(Start::First(listener)) => {
      let spawned = std::thread::Builder::new()
        .name("dovetail-copies".into())
        .spawn(move || {
          while let Some(message) = listener.next() {
            if let Some((folder, args)) = decode(&message) {
              let args = dovetail_core::Args::parse(&folder, args);
              hand_in(args.files, true);
            }
          }
        });
      if let Err(e) = spawned {
        dovetail_core::warning!("files", "cannot listen for other copies: {e}");
      }
      Instance::First
    },
    Err(e) => {
      dovetail_core::warning!("files", "running as a copy of its own: {e}");
      Instance::First
    },
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_message_is_read_back() {
    let folder = std::env::temp_dir().join("a folder é");
    let args: Vec<OsString> = vec![
      "--flag".into(),
      "a file.txt".into(),
      "ü/b.txt".into(),
    ];
    let (f, a) = decode(&encode(&folder, &args)).expect("a message");
    assert_eq!(f, folder);
    assert_eq!(a, args);
  }

  #[test]
  fn other_messages_are_refused() {
    assert_eq!(decode(b"something else\0"), None);
    assert_eq!(decode(b"dovetail-open 1\0no end"), None);
    assert_eq!(decode(b""), None);
  }

  #[test]
  fn names_are_made_safe() {
    assert_eq!(safe_name(r"com.example/app\x:y"), "com.example_app_x_y");
  }

  #[test]
  fn files_handed_in_wait_for_the_ui_thread() {
    let _ = take_handed_in();
    hand_in(vec![PathBuf::from("a")], false);
    hand_in(vec![PathBuf::from("b")], true);
    assert_eq!(take_handed_in(), (vec!["a".into(), "b".into()], true));
    assert_eq!(take_handed_in(), (Vec::new(), false));
  }

  /// A socket left by a copy that crashed is replaced, so the next copy
  /// becomes the first (Unix).
  #[cfg(unix)]
  #[test]
  fn a_stale_socket_is_replaced() {
    let name = format!("dovetail-stale-{}", std::process::id());
    let path = socket_path(&name);
    let _ = std::fs::remove_file(&path);
    // Bound and dropped: the file stays, with nobody listening.
    drop(std::os::unix::net::UnixListener::bind(&path).expect("bound"));
    assert!(path.exists());
    assert!(matches!(start(&name, &[]), Ok(Start::First(_))));
    let _ = std::fs::remove_file(&path);
  }

  /// Two copies on this system: the second hands its files to the first,
  /// which gets them through its listener. A copy left over is replaced
  /// (Unix) or stays the first (Windows).
  #[test]
  fn a_second_copy_reaches_the_first() {
    let name = format!("dovetail-test-{}", std::process::id());
    let Ok(Start::First(listener)) = start(&name, &[]) else {
      panic!("the first copy");
    };
    let folder = std::env::temp_dir();
    let message = encode(&folder, &["x.txt".into()]);
    let reader = std::thread::spawn(move || listener.next());
    match start(&name, &message) {
      Ok(Start::Sent) => {},
      _ => panic!("the second copy should reach the first"),
    }
    let got = reader
      .join()
      .expect("the reader")
      .expect("a message");
    let (f, args) = decode(&got).expect("the message");
    assert_eq!(f, folder);
    assert_eq!(args, [OsString::from("x.txt")]);
    #[cfg(unix)]
    let _ = std::fs::remove_file(socket_path(&name));
  }
}
