//! Files dragged from other programs onto windows, and out of them, and
//! files handed to the application from outside its windows (M21, D0032).
//!
//! The system's drag becomes a Dovetail drag of `DroppedFiles`, offered to
//! the drop targets under the pointer as the pointer moves, as Dovetail's
//! own drags are (`dovetail_session::Drag`). The system asks while
//! winit's loop runs, not ours, so what it says is queued and handled on
//! the next turn, and the system is given the window's last answer.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dovetail_core::{Callback, DragData, DragEnd, DroppedFiles};
use winit::window::Window;

use super::multi::DragState;
use super::{Context, Shell, UserEvent, WindowId};
use crate::files::{self, DragOutEnd, SystemDrop, WindowDrops};

type WinitId = winit::window::WindowId;

/// One of winit's own file events (macOS and X11), kept until the loop's
/// turn ends, since winit sends one for each file.
pub(super) enum WinitFile {
  Hovered(PathBuf),
  Dropped(PathBuf),
  Cancelled,
}

/// Files from another program over a window.
struct FilesOver {
  window: WinitId,
  drag: DragState,
  /// Where the pointer was last read, in physical pixels (X11).
  polled: Option<(f64, f64)>,
}

/// What the system said about files, waiting for the loop's turn.
#[derive(Default)]
pub(super) struct SystemDrops {
  /// From our drop targets.
  queue: Rc<RefCell<Vec<(WinitId, SystemDrop)>>>,
  /// From winit.
  winit: Vec<(WinitId, WinitFile)>,
  over: Option<FilesOver>,
}

/// How often the pointer is read while files are over a window, where the
/// system does not say where they are.
const POLL: Duration = Duration::from_millis(16);

impl Shell {
  /// Links a new window to the system's drops, where it needs it.
  pub(super) fn attach_drops(
    &self,
    id: WinitId,
    window: &Arc<Window>,
  ) -> Option<WindowDrops> {
    if self.pumped {
      return None;
    }
    let queue = Rc::clone(&self.files.queue);
    let proxy = self.proxy.clone();
    WindowDrops::attach(window, move |drop| {
      queue.borrow_mut().push((id, drop));
      let _ = proxy.send_event(UserEvent::Files);
    })
  }

  /// Keeps one of winit's file events for the end of the loop's turn.
  pub(super) fn winit_file(
    &mut self,
    id: WinitId,
    event: WinitFile,
  ) {
    self.files.winit.push((id, event));
  }

  /// Handles what the system said about files over windows since the last
  /// turn, and files handed in by other copies or the system.
  pub(super) fn take_system_drops(&mut self) {
    let events = std::mem::take(&mut self.files.winit);
    let mut events = events.into_iter().peekable();
    while let Some((id, event)) = events.next() {
      let mut paths = Vec::new();
      let dropping = match event {
        WinitFile::Cancelled => {
          self.system_said(id, SystemDrop::Leave);
          continue;
        },
        WinitFile::Hovered(p) => {
          paths.push(p);
          false
        },
        WinitFile::Dropped(p) => {
          paths.push(p);
          true
        },
      };
      // The rest of the files in the same event.
      while let Some((_, next)) = events.next_if(|(w, e)| {
        *w == id
          && match e {
            WinitFile::Hovered(_) => !dropping,
            WinitFile::Dropped(_) => dropping,
            WinitFile::Cancelled => false,
          }
      }) {
        if let WinitFile::Hovered(p) | WinitFile::Dropped(p) = next {
          paths.push(p);
        }
      }
      let polled = self
        .files
        .over
        .as_ref()
        .filter(|o| o.window == id)
        .and_then(|o| o.polled);
      let point = self
        .windows
        .get(&id)
        .and_then(|e| files::pointer_in(&e.window))
        .or(polled)
        .unwrap_or_default();
      if dropping {
        self.system_said(id, SystemDrop::Drop { files: paths, point });
      } else if !self
        .files
        .over
        .as_ref()
        .is_some_and(|o| o.window == id)
      {
        self.system_said(id, SystemDrop::Enter { files: paths, point });
      }
    }
    let queued = std::mem::take(&mut *self.files.queue.borrow_mut());
    for (id, drop) in queued {
      self.system_said(id, drop);
    }
    self.take_handed_in();
  }

  /// Files from other copies, or that the system asked the application to
  /// open, go to the application's handler; a window comes forward for
  /// another copy's.
  fn take_handed_in(&mut self) {
    let (handed, forward) = files::take_handed_in();
    dovetail_core::queue_open_files(handed);
    if forward {
      self.bring_front_window_forward();
    }
    dovetail_core::host::deliver_open_files();
  }

  /// Brings the window in front, or the first, forward, restoring it if
  /// it was minimised: for files from another copy (M21) and a click on
  /// a notification (M23).
  pub(in crate::app) fn bring_front_window_forward(&mut self) {
    let front = self
      .windows
      .iter()
      .find(|(_, e)| e.stats.focused == Some(true))
      .map(|(w, _)| *w)
      .or(
        self
          .primary
          .filter(|p| self.windows.contains_key(p)),
      )
      .or_else(|| self.windows.keys().next().copied());
    if let Some(w) = front {
      if let Some(e) = self.windows.get(&w)
        && e.window.is_minimized() == Some(true)
      {
        e.window.set_minimized(false);
      }
      self.bring_to_front(w);
    }
  }

  /// Hands clicks on notifications and the tray icon to their callbacks
  /// (M23). A click on a notification brings the front window forward
  /// first.
  pub(in crate::app) fn take_shell_events(&mut self) {
    let mut forward = false;
    dovetail_core::host::deliver_shell_events(|| forward = true);
    if forward {
      self.bring_front_window_forward();
    }
  }

  /// Shows the taskbar state on every window's button, or the dock icon,
  /// when it or the windows changed (M23).
  pub(in crate::app) fn show_taskbar(&mut self) {
    let (state, number) = dovetail_core::taskbar();
    let shown = (number, self.windows.len(), state.attention);
    if shown == self.taskbar_shown {
      return;
    }
    // Attention is asked for again only when it starts, or for new
    // windows.
    let ask_again = state.attention != self.taskbar_shown.2
      || shown.1 != self.taskbar_shown.1;
    self.taskbar_shown = shown;
    if let Some(system) = &self.system_shell {
      let windows: Vec<&winit::window::Window> = self
        .windows
        .values()
        .map(|e| &*e.window)
        .collect();
      system.show_taskbar(&windows, &state);
    }
    if ask_again {
      let ask = state
        .attention
        .then_some(winit::window::UserAttentionType::Informational);
      for e in self.windows.values() {
        e.window.request_user_attention(ask);
      }
    }
  }

  /// While files are over a window and the system does not say where,
  /// reads the pointer, and gives when to read it next.
  pub(super) fn poll_files_pointer(&mut self) -> Option<Instant> {
    // Tests drag files through the window, not the system, so the real
    // pointer, wherever it is, does not move them.
    if files::EXACT_DROPS || self.pumped {
      return None;
    }
    let over = self.files.over.as_ref()?;
    let id = over.window;
    let point = files::pointer_in(&self.windows.get(&id)?.window);
    if point.is_some() && point != over.polled {
      if let Some(over) = self.files.over.as_mut() {
        over.polled = point;
      }
      if let Some(point) = point {
        self.system_said(id, SystemDrop::Over { point });
      }
    }
    // real time: the pointer is read as it really moves.
    Some(Instant::now() + POLL)
  }

  /// What the system said, in physical pixels, handled in logical ones;
  /// the window's answer to the system is kept for its next question.
  fn system_said(
    &mut self,
    id: WinitId,
    drop: SystemDrop,
  ) {
    let Some(scale) = self
      .windows
      .get(&id)
      .map(|e| e.window.scale_factor())
    else {
      return;
    };
    let logical = |(x, y): (f64, f64)| (x / scale, y / scale);
    let taken = self.files_event(
      id,
      match drop {
        SystemDrop::Enter { files, point } => {
          SystemDrop::Enter { files, point: logical(point) }
        },
        SystemDrop::Over { point } => {
          SystemDrop::Over { point: logical(point) }
        },
        SystemDrop::Leave => SystemDrop::Leave,
        SystemDrop::Drop { files, point } => {
          SystemDrop::Drop { files, point: logical(point) }
        },
      },
    );
    if let Some(entry) = self.windows.get(&id) {
      if let Some(drops) = &entry.drops {
        drops.set_answer(taken);
      }
      // Assistive tools are told which target the files are over.
      entry.window.request_redraw();
    }
  }

  /// Files from another program did `drop` over window `id`, at points in
  /// logical pixels. True when a target takes them there, or took the
  /// drop.
  fn files_event(
    &mut self,
    id: WinitId,
    drop: SystemDrop,
  ) -> bool {
    let over_here = |s: &Shell| {
      s.files
        .over
        .as_ref()
        .is_some_and(|o| o.window == id)
    };
    match drop {
      SystemDrop::Enter { files, point } => {
        self.files_come(id, files);
        self.files_moved(id, point)
      },
      SystemDrop::Over { point } => {
        over_here(self) && self.files_moved(id, point)
      },
      SystemDrop::Leave => {
        self.files_left();
        false
      },
      SystemDrop::Drop { files, point } => {
        if !over_here(self) {
          self.files_come(id, files);
        }
        self.files_moved(id, point);
        let Some(over) = self.files.over.take() else {
          return false;
        };
        over.drag.release(|w| self.session(w)) == DragEnd::Dropped
      },
    }
  }

  /// `files` came over window `id`.
  fn files_come(
    &mut self,
    id: WinitId,
    files: Vec<PathBuf>,
  ) {
    self.files_left();
    self.files.over = Some(FilesOver {
      window: id,
      drag: DragState::new(
        DragData::new(DroppedFiles(files)),
        Callback::new(|_| {}),
      ),
      polled: None,
    });
  }

  /// The files over window `id` moved to `point`, in logical pixels. True
  /// when a target takes them there.
  fn files_moved(
    &mut self,
    id: WinitId,
    (x, y): (f64, f64),
  ) -> bool {
    let Some(mut over) = self.files.over.take() else {
      return false;
    };
    let point = (x as f32, y as f32);
    over
      .drag
      .moved(self.session(id).map(|s| (id, s, point)), None, |w| {
        self.session(w)
      });
    let taken = over.drag.taken_here();
    self.files.over = Some(over);
    taken
  }

  /// The files from another program left, or the drag was given up.
  pub(super) fn files_left(&mut self) {
    if let Some(over) = self.files.over.take() {
      over.drag.cancel(|w| self.session(w));
    }
  }

  /// Window `id` closed: files over it are no longer over anything.
  pub(super) fn forget_files_over(
    &mut self,
    id: WinitId,
  ) {
    if self
      .files
      .over
      .as_ref()
      .is_some_and(|o| o.window == id)
    {
      self.files_left();
    }
  }

  /// A Dovetail drag of `DroppedFiles` left every window: hands it to the
  /// system, so other programs can take the files, and tells the source
  /// how it ended. False, and the drag is kept, where the system cannot
  /// take it or nothing in it is files.
  pub(super) fn drag_files_out(
    &mut self,
    id: WinitId,
    drag: DragState,
  ) -> Result<(), DragState> {
    if !files::DRAG_OUT || self.pumped {
      return Err(drag);
    }
    let Some(dragged) = drag.data().get::<DroppedFiles>() else {
      return Err(drag);
    };
    // The shell's data object needs the files' folder: those in the first
    // file's folder go.
    let folder = dragged.0.first().and_then(|f| f.parent());
    let paths: Vec<&Path> = dragged
      .0
      .iter()
      .filter(|f| f.parent() == folder)
      .map(PathBuf::as_path)
      .collect();
    let Some(window) = self
      .windows
      .get(&id)
      .map(|e| Arc::clone(&e.window))
    else {
      return Err(drag);
    };
    if paths.is_empty() {
      return Err(drag);
    }
    let end = match files::drag_out(&window, &paths) {
      Ok(DragOutEnd::Taken) => DragEnd::Dropped,
      Ok(DragOutEnd::Refused | DragOutEnd::Cancelled) => DragEnd::Cancelled,
      Err(e) => {
        dovetail_core::warning!("files", "files could not be dragged out: {e}");
        DragEnd::Cancelled
      },
    };
    drag.finish(end, |w| self.session(w));
    Ok(())
  }
}

impl Context<'_> {
  /// Drags `files` over window `window` at `at`, in logical pixels, as if
  /// from another program (M21): the drop targets there are offered a
  /// drag of `DroppedFiles`. True when one takes them there. The files
  /// stay over the window until [`Context::drop_files`] or
  /// [`Context::files_left`]. For tests and self-tests.
  pub fn drag_files_over(
    &mut self,
    window: WindowId,
    at: (f32, f32),
    files: &[PathBuf],
  ) -> bool {
    let point = (f64::from(at.0), f64::from(at.1));
    let id = window.0;
    if self
      .shell
      .files
      .over
      .as_ref()
      .is_some_and(|o| o.window == id)
    {
      self
        .shell
        .files_event(id, SystemDrop::Over { point })
    } else {
      self
        .shell
        .files_event(id, SystemDrop::Enter { files: files.to_vec(), point })
    }
  }

  /// The files dragged over a window with [`Context::drag_files_over`]
  /// leave it.
  pub fn files_left(&mut self) {
    self.shell.files_left();
  }

  /// Drops `files` on window `window` at `at`, in logical pixels, as if
  /// dragged there from another program (M21). True when a drop target
  /// took them. For tests and self-tests.
  pub fn drop_files(
    &mut self,
    window: WindowId,
    at: (f32, f32),
    files: &[PathBuf],
  ) -> bool {
    self.drag_files_over(window, at, files);
    self.shell.files_event(
      window.0,
      SystemDrop::Drop {
        files: files.to_vec(),
        point: (f64::from(at.0), f64::from(at.1)),
      },
    )
  }
}
