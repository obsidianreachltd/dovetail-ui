//! Tests for Dovetail UI applications (M20, decisions D0026 and D0027).
//!
//! A [`TestUi`] runs a component as a window would, with no window or GPU:
//! it builds and lays out, keeps focus, and answers the pointer and the
//! keyboard through the same code as a real window (`dovetail-session`).
//! A test finds elements by what they are, as screen readers do, acts on
//! them, and checks what changed:
//!
//! ```
//! use dovetail::prelude::*;
//! use dovetail_core::Role;
//! use dovetail_testing::{TestUi, role, text};
//!
//! #[component]
//! fn Counter() -> View {
//!   let count = use_state(|| 0);
//!   ui! {
//!     Column {
//!       Text { value: count.map(|n| format!("Count: {n}")) }
//!       Button { text: "Increment", on_click: move |_| count.update(|n| *n += 1) }
//!     }
//!   }
//! }
//!
//! let mut ui = TestUi::new(ui! { Counter {} });
//! ui.click(role(Role::Button).label("Increment"));
//! ui.find(text("Count: 1"));
//! ```
//!
//! What a test does never reaches the system: keys and clicks go to the
//! session, the clipboard is kept in memory, and time stands still until
//! the test moves it with [`TestUi::advance`].

use dovetail_core::{Point, Size};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use dovetail_core::host::TestClock;
use dovetail_core::{
  BuildContext, Callback, Component, CursorIcon, DragData, DragEnd,
  DroppedFiles, HostWindow, KeyCode, KeyEvent, Modifiers, NamedKey,
  PointerButton, SystemSettings, View, WindowPlace, WindowState,
};
use dovetail_layout::{FixedPitch, Layout, Measure};
use dovetail_session::{AccessTree, Drag, Request, Session, Settings};

mod find;
mod host;
#[cfg(feature = "pictures")]
mod pictures;
mod shell;
#[cfg(feature = "windows")]
pub mod windows;

#[cfg(feature = "pictures")]
pub use dovetail_image::Rgba;
/// What assistive tools are told about a target while files are dragged
/// over it, in the system's language, for tests that check it.
pub use dovetail_session::files_over;
pub use find::{Find, FindError, Found, label, role, text};
pub use host::TestWindowInfo;
#[cfg(feature = "pictures")]
pub use pictures::{ODD_PIXELS_PER_THOUSAND, TOLERANCE};

/// How long [`TestUi::run_tasks`] and [`TestUi::wait_until`] wait, in real
/// time, before they fail.
pub const PATIENCE: Duration = Duration::from_secs(10);

/// How a [`TestUi`] is set up.
///
/// This test runs in a small window with a title of its own:
///
/// ```
/// use dovetail::prelude::*;
/// use dovetail_testing::{Options, TestUi};
///
/// let options = Options {
///   size: (320.0, 240.0).into(),
///   title: "Board".into(),
///   ..Options::default()
/// };
/// let ui = TestUi::with_options(ui! { Text { value: "Empty" } }, options);
/// assert!(ui.describe().starts_with("Window \"Board\""));
/// ```
pub struct Options {
  /// The window's size, in logical pixels.
  pub size: Size,
  /// The display scale: physical pixels for each logical pixel. Only
  /// pictures use it.
  pub scale: f32,
  /// The window's title, which names it for assistive tools.
  pub title: String,
  /// What text is measured with. [`FixedPitch`], the default, gives the
  /// same layout on every system; use the system's fonts to test what
  /// people see.
  pub measure: Box<dyn Measure>,
  /// The system's settings the test starts with: less motion, the text
  /// scale, the caret blink, double-clicks, scroll bars (M18) and the
  /// locale (M22), English unless a test chooses one. A test
  /// changes them with [`dovetail_core::set_system_settings`], and the
  /// window follows at its next update, as a real one does.
  pub settings: SystemSettings,
}

impl std::fmt::Debug for Options {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("Options")
      .field("size", &self.size)
      .field("scale", &self.scale)
      .field("title", &self.title)
      .field("settings", &self.settings)
      .finish_non_exhaustive()
  }
}

impl Options {
  /// The same options, with the system's language and formats both
  /// `locale` (M22), so the window runs as it would for a user of it.
  pub fn in_locale(
    mut self,
    locale: dovetail_core::Locale,
  ) -> Self {
    self.settings.locale = locale;
    self.settings.format_locale = locale;
    self
  }
}

impl Default for Options {
  /// 800 by 600 at scale 1, titled "test", measured with [`FixedPitch`].
  fn default() -> Self {
    Self {
      size: (800.0, 600.0).into(),
      scale: 1.0,
      title: "test".into(),
      measure: Box::new(FixedPitch::default()),
      settings: SystemSettings::default(),
    }
  }
}

/// Shows a fixed view, so any view can be the root.
struct Show;

#[derive(PartialEq)]
struct ShowProps {
  view: View,
}

impl Component for Show {
  type Props = ShowProps;

  fn build(
    props: &ShowProps,
    _: &mut BuildContext<'_>,
  ) -> View {
    props.view.clone()
  }
}

/// A component running as a window would, with no window or GPU.
///
/// Windows its components open with [`dovetail_core::Window`] are kept
/// too, each with a session of its own (M19). [`TestUi::windows`] lists
/// them, and [`TestUi::switch_to`] makes finding, the pointer and the keys
/// act in one of them, as a user who brings it to the front.
pub struct TestUi {
  /// The session of the window in front: the main one, or the one
  /// [`TestUi::switch_to`] chose.
  session: Session,
  size: (f32, f32),
  /// Takes the requests of the components that open windows.
  host: Rc<host::TestHost>,
  /// The windows they opened. The one in front has its session in
  /// `session`, and none here.
  hosted: Vec<host::Hosted>,
  /// The window in front, when it is not the main one, with the main
  /// window's session and size kept meanwhile.
  front: Option<(HostWindow, Session, (f32, f32))>,
  scale: f32,
  clock: Rc<TestClock>,
  #[cfg(feature = "pictures")]
  painting: pictures::Cache,
  /// A drag in progress, which a pointer handler started.
  drag: Option<Drag<()>>,
  /// How the last drag ended.
  drag_end: Option<DragEnd>,
  /// Files dragged over the window as if from another program (M21).
  files_over: Option<Drag<()>>,
  /// When the last frame for animation started, or when a component
  /// first asked for one; `None` while none is asked for.
  last_frame: Option<Instant>,
  /// What is logged on the test's thread while it runs (M29).
  log: dovetail_core::log::Capture,
}

impl std::fmt::Debug for TestUi {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("TestUi")
      .field("session", &self.session)
      .field("size", &self.size)
      .finish_non_exhaustive()
  }
}

/// Today's date in a [`TestUi`], so tests do not change with the day they
/// run (M25, D0030): 2026-01-15, a Thursday.
pub const TEST_TODAY: dovetail_core::Date =
  match dovetail_core::Date::new(2026, 1, 15) {
    Some(d) => d,
    None => panic!("a date"),
  };

/// How long a frame lasts in [`TestUi::advance`]: 60 frames a second of
/// the test's time.
pub const FRAME: Duration = Duration::from_nanos(16_666_667);

impl TestUi {
  /// Runs `root` in a window 800 by 600 logical pixels, and lays it out.
  pub fn new(root: View) -> Self {
    Self::with_options(root, Options::default())
  }

  /// Runs `root` as `options` say, and lays it out.
  ///
  /// This installs, for the test's thread, a clipboard in memory, a clock
  /// that stands still until [`TestUi::advance`] moves it,
  /// `options.settings` as the system's settings, and [`TEST_TODAY`] as
  /// today's date (M25), which a test can change with
  /// `dovetail_core::host::set_today`.
  pub fn with_options(
    root: View,
    options: Options,
  ) -> Self {
    // First, so what the first build logs is kept.
    let log = dovetail_core::log::capture();
    dovetail_core::host::set_clipboard(None);
    let clock = TestClock::install();
    dovetail_core::set_system_settings(options.settings);
    dovetail_core::host::set_today(Some(TEST_TODAY));
    let host = Rc::new(host::TestHost::default());
    dovetail_core::host::set_window_host(Some(Rc::new(host::Queue(
      Rc::clone(&host),
    ))));
    let session = Session::new(
      View::component::<Show>(ShowProps { view: root }),
      options.measure,
      dovetail_session::SessionOptions {
        title: options.title,
        context: None,
        settings: Settings::from(dovetail_core::system_settings()),
      },
    );
    let mut ui = Self {
      session,
      size: options.size.into(),
      host,
      hosted: Vec::new(),
      front: None,
      scale: options.scale,
      clock,
      #[cfg(feature = "pictures")]
      painting: pictures::Cache::default(),
      drag: None,
      drag_end: None,
      files_over: None,
      last_frame: None,
      log,
    };
    ui.update();
    ui
  }

  /// Builds what changed and lays it out again. Every action does this
  /// before it returns, so tests call it only after changing state
  /// themselves.
  pub fn update(&mut self) {
    // Windows opened while building are built in the same update, and
    // windows closed go (M19). A few rounds settle it.
    for _ in 0..8 {
      self.update_sessions();
      let mut focus = Vec::new();
      let served = self.host.serve(&mut self.hosted, &mut focus);
      self.return_from_closed();
      for window in focus {
        if self.hosted.iter().any(|w| w.info.id == window) {
          self.switch_to(window);
        }
      }
      // Components that read the list of windows see it.
      let front = self.front_window();
      dovetail_core::host::set_app_windows(
        self
          .hosted
          .iter()
          .map(|w| dovetail_core::AppWindow {
            id: w.info.id,
            title: w.info.title.clone(),
            state: w.info.state,
            focused: front == Some(w.info.id),
          })
          .collect(),
      );
      if !served && !self.any_needs_update() {
        break;
      }
    }
    // A drag shows its cursor while it lasts, as in a real window (M32).
    let drag = self.drag.as_ref().map(|d| d.data().cursor());
    self.session.set_drag_cursor(drag);
    // Frames for animation are counted from the last, or from when a
    // component first asked.
    let now = dovetail_core::now();
    if !dovetail_core::frame_requested() {
      self.last_frame = None;
    } else if self.last_frame.is_none_or(|at| at + FRAME < now) {
      self.last_frame = Some(now);
    }
  }

  /// Builds and lays out every window's session.
  fn update_sessions(&mut self) {
    let settings = Settings::from(dovetail_core::system_settings());
    // The main window first, wherever it is, so what it declares reaches
    // the windows it opened in the same update.
    let (main, front) = match &mut self.front {
      Some((_, main, size)) => {
        ((main, *size), Some((&mut self.session, self.size)))
      },
      None => ((&mut self.session, self.size), None),
    };
    let sessions = std::iter::once(main).chain(front).chain(
      self
        .hosted
        .iter_mut()
        .filter_map(|w| Some((w.session.as_mut()?, w.info.place.size.into()))),
    );
    for (session, size) in sessions {
      // The window follows the system's settings, as a real one does when
      // they change.
      session.set_settings(settings);
      // What layout reports can change the tree again; a few rounds settle
      // it, as a window does over a few frames.
      for _ in 0..3 {
        session.update(Some(size));
        if !session.needs_update() {
          break;
        }
      }
    }
  }

  fn any_needs_update(&self) -> bool {
    self.session.needs_update()
      || self
        .front
        .as_ref()
        .is_some_and(|f| f.1.needs_update())
      || self
        .hosted
        .iter()
        .filter_map(|w| w.session.as_ref())
        .any(Session::needs_update)
  }

  /// The window whose session holds component `id`: `Some(None)` for the
  /// main one.
  fn window_holding(
    &self,
    id: dovetail_core::ComponentId,
  ) -> Option<Option<HostWindow>> {
    let (main, front) = match &self.front {
      Some((window, main, _)) => (main, Some((*window, &self.session))),
      None => (&self.session, None),
    };
    if main.contains(id) {
      return Some(None);
    }
    if let Some((window, session)) = front
      && session.contains(id)
    {
      return Some(Some(window));
    }
    self
      .hosted
      .iter()
      .find(|w| w.session.as_ref().is_some_and(|s| s.contains(id)))
      .map(|w| Some(w.info.id))
  }

  /// The modal window that blocks `window` (`None` for the main one), if
  /// one does (M19).
  pub fn blocked_by(
    &self,
    window: Option<HostWindow>,
  ) -> Option<HostWindow> {
    self
      .hosted
      .iter()
      .filter(|w| w.info.modal)
      .find(|w| {
        w.context
          .and_then(|c| self.window_holding(c))
          .is_some_and(|owner| owner == window)
      })
      .map(|w| w.info.id)
  }

  /// When the window in front is blocked by a modal window, brings that
  /// one to the front instead, as a press on a blocked window does, and
  /// says so.
  fn refused(&mut self) -> bool {
    match self.blocked_by(self.front_window()) {
      Some(modal) => {
        self.switch_to(modal);
        true
      },
      None => false,
    }
  }

  /// When the window in front has closed, the main one is in front again.
  fn return_from_closed(&mut self) {
    // A new title for the window in front reaches its session.
    if let Some((id, ..)) = &self.front
      && let Some(w) = self.hosted.iter().find(|w| w.info.id == *id)
      && w.info.title != self.session.title()
    {
      self.session.set_title(w.info.title.clone());
    }
    if let Some((id, ..)) = &self.front
      && !self.hosted.iter().any(|w| w.info.id == *id)
      && let Some((_, main, size)) = self.front.take()
    {
      self.session = main;
      self.size = size;
    }
  }

  /// Gives the window in front a new size, in logical pixels, and lays it
  /// out.
  pub fn set_size(
    &mut self,
    size: impl Into<Size>,
  ) {
    let size: Size = size.into();
    self.size = (size.width, size.height);
    if let Some(w) = self.front_hosted() {
      w.info.place.size = size;
    }
    self.update();
  }

  // Windows (M19).

  /// The windows the components have open, in the order they opened.
  pub fn windows(&self) -> Vec<TestWindowInfo> {
    self
      .hosted
      .iter()
      .map(|w| w.info.clone())
      .collect()
  }

  /// The one open window titled `title`.
  ///
  /// # Panics
  ///
  /// When none or more than one has that title. The message lists the
  /// windows open.
  #[track_caller]
  pub fn window_titled(
    &self,
    title: &str,
  ) -> HostWindow {
    let found: Vec<HostWindow> = self
      .hosted
      .iter()
      .filter(|w| w.info.title == title)
      .map(|w| w.info.id)
      .collect();
    match found[..] {
      [one] => one,
      _ => panic!(
        "expected one window titled {title:?}, found {}. Open: {:?}",
        found.len(),
        self
          .hosted
          .iter()
          .map(|w| w.info.title.as_str())
          .collect::<Vec<_>>()
      ),
    }
  }

  /// The window in front, or `None` for the main one.
  pub fn front_window(&self) -> Option<HostWindow> {
    self.front.as_ref().map(|f| f.0)
  }

  /// Brings `window` to the front: finding, the pointer and the keys act
  /// in it until [`TestUi::switch_to_main`] or another `switch_to`. When it
  /// closes, the main window is in front again.
  ///
  /// # Panics
  ///
  /// When `window` is not open.
  #[track_caller]
  pub fn switch_to(
    &mut self,
    window: HostWindow,
  ) {
    if self.front_window() == Some(window) {
      return;
    }
    self.switch_to_main();
    let w = self
      .hosted
      .iter_mut()
      .find(|w| w.info.id == window)
      .unwrap_or_else(|| panic!("window {window:?} is not open"));
    let session = w
      .session
      .take()
      .expect("a window in the back has its session");
    let size = w.info.place.size;
    let main = std::mem::replace(&mut self.session, session);
    let main_size = std::mem::replace(&mut self.size, size.into());
    self.front = Some((window, main, main_size));
  }

  /// Brings the main window to the front again.
  pub fn switch_to_main(&mut self) {
    let Some((id, main, size)) = self.front.take() else {
      return;
    };
    let session = std::mem::replace(&mut self.session, main);
    self.size = size;
    if let Some(w) = self.hosted.iter_mut().find(|w| w.info.id == id) {
      w.session = Some(session);
    }
  }

  fn front_hosted(&mut self) -> Option<&mut host::Hosted> {
    let id = self.front_window()?;
    self.hosted.iter_mut().find(|w| w.info.id == id)
  }

  #[track_caller]
  fn hosted(
    &mut self,
    window: HostWindow,
  ) -> &mut host::Hosted {
    self
      .hosted
      .iter_mut()
      .find(|w| w.info.id == window)
      .unwrap_or_else(|| panic!("window {window:?} is not open"))
  }

  /// Closes `window` as the user would, from its title bar: its component
  /// is asked, and decides.
  ///
  /// # Panics
  ///
  /// When `window` is not open.
  #[track_caller]
  pub fn close(
    &mut self,
    window: HostWindow,
  ) {
    // A window a modal window blocks cannot be closed.
    if self.blocked_by(Some(window)).is_some() {
      return;
    }
    let ask = self.hosted(window).on_close.clone();
    ask.call(());
    self.update();
  }

  /// Puts `window` in `state` as the user would, as with its maximise
  /// button, and tells its component.
  ///
  /// # Panics
  ///
  /// When `window` is not open.
  #[track_caller]
  pub fn set_state(
    &mut self,
    window: HostWindow,
    state: WindowState,
  ) {
    let w = self.hosted(window);
    w.info.state = state;
    let tell = w.on_state.clone();
    tell.call(state);
    self.update();
  }

  /// Moves or resizes `window` as the user would, and tells its
  /// component.
  ///
  /// # Panics
  ///
  /// When `window` is not open.
  #[track_caller]
  pub fn set_place(
    &mut self,
    window: HostWindow,
    place: WindowPlace,
  ) {
    let w = self.hosted(window);
    w.info.place = WindowPlace {
      position: place.position,
      size: w.info.limits.clamp(place.size),
    };
    let place = w.info.place;
    let tell = w.on_place.clone();
    if self.front_window() == Some(window) {
      self.size = place.size.into();
    }
    tell.call(place);
    self.update();
  }

  /// The display scale: physical pixels for each logical pixel.
  pub fn scale(&self) -> f32 {
    self.scale
  }

  /// The session underneath, for what these functions do not cover.
  pub fn session(&self) -> &Session {
    &self.session
  }

  /// The session underneath, to change, for what these functions do not
  /// cover.
  pub fn session_mut(&mut self) -> &mut Session {
    &mut self.session
  }

  /// The layout, as last updated.
  pub fn layout(&self) -> &Layout {
    self.session.layout()
  }

  // Finding.

  /// The accessibility tree, as last laid out.
  pub fn access_tree(&self) -> AccessTree {
    self.session.access_tree()
  }

  /// The accessibility tree as text, one element a line, indented under
  /// its parent: for messages, and to see what a test can find.
  pub fn describe(&self) -> String {
    find::dump(&self.access_tree())
  }

  /// Every element that matches `search`, in the tree's order.
  pub fn find_all(
    &self,
    search: Find,
  ) -> Vec<Found> {
    find::search(&self.access_tree(), None, &search)
  }

  /// The one element that matches `search`, or why there is not exactly
  /// one.
  ///
  /// # Errors
  ///
  /// [`FindError`] when no element matches, or more than one does.
  pub fn try_find(
    &self,
    search: Find,
  ) -> Result<Found, FindError> {
    find::one(&self.access_tree(), None, &search)
  }

  /// The one element that matches `search`.
  ///
  /// # Panics
  ///
  /// When nothing or more than one matches. The message names the search,
  /// and lists the matches or what the window has.
  ///
  /// What it finds tells the test what assistive tools are told, such as
  /// whether a button can be used:
  ///
  /// ```
  /// use dovetail::prelude::*;
  /// use dovetail_core::Role;
  /// use dovetail_testing::{TestUi, role};
  ///
  /// let ui = TestUi::new(ui! { Button { text: "Save", enabled: false } });
  /// let save = ui.find(role(Role::Button).label("Save"));
  /// assert!(save.is_disabled());
  /// ```
  #[track_caller]
  pub fn find(
    &self,
    search: Find,
  ) -> Found {
    self
      .try_find(search)
      .unwrap_or_else(|e| panic!("{e}"))
  }

  /// The one element inside `within` that matches `search`.
  ///
  /// # Panics
  ///
  /// As [`TestUi::find`].
  #[track_caller]
  pub fn find_within(
    &self,
    within: &Found,
    search: Find,
  ) -> Found {
    find::one(&self.access_tree(), Some(within.node().id), &search)
      .unwrap_or_else(|e| panic!("{e}"))
  }

  /// True when anything matches `search`.
  pub fn has(
    &self,
    search: Find,
  ) -> bool {
    !self.find_all(search).is_empty()
  }

  /// The element with keyboard focus, if one has it.
  pub fn focused(&self) -> Option<Found> {
    find::focused(&self.access_tree())
  }

  // The pointer.

  /// The middle of the element `search` finds, where a click reaches it.
  #[track_caller]
  fn click_point(
    &self,
    search: Find,
  ) -> Point {
    find::click_point(&self.access_tree(), self.layout(), &search)
      .unwrap_or_else(|e| panic!("{e}"))
  }

  /// Moves the pointer to the middle of the element `search` finds, and
  /// clicks it with the main button.
  ///
  /// # Panics
  ///
  /// As [`TestUi::find`], or when a click there would not reach the element:
  /// it is outside the window, covered, or scrolled away.
  #[track_caller]
  pub fn click(
    &mut self,
    search: Find,
  ) {
    let at = self.click_point(search);
    self.click_at(at);
  }

  /// Clicks at a point in the window, in logical pixels.
  pub fn click_at(
    &mut self,
    at: impl Into<Point>,
  ) {
    let at: Point = at.into();
    self.pointer_down(at, PointerButton::Primary, Modifiers::default());
    self.pointer_up(PointerButton::Primary, Modifiers::default());
  }

  /// Clicks the element `search` finds twice, quickly, in the same place.
  ///
  /// # Panics
  ///
  /// As [`TestUi::find`], or when a click there would not reach the element:
  /// it is outside the window, covered, or scrolled away.
  #[track_caller]
  pub fn double_click(
    &mut self,
    search: Find,
  ) {
    let at = self.click_point(search);
    self.click_at(at);
    self.click_at(at);
  }

  /// Clicks the element `search` finds with the second button, which
  /// opens a context menu.
  ///
  /// # Panics
  ///
  /// As [`TestUi::find`], or when a click there would not reach the element:
  /// it is outside the window, covered, or scrolled away.
  #[track_caller]
  pub fn right_click(
    &mut self,
    search: Find,
  ) {
    let at = self.click_point(search);
    self.pointer_down(at, PointerButton::Secondary, Modifiers::default());
    self.pointer_up(PointerButton::Secondary, Modifiers::default());
  }

  /// Moves the pointer onto the element `search` finds, with no button
  /// held.
  ///
  /// # Panics
  ///
  /// As [`TestUi::find`].
  #[track_caller]
  pub fn hover(
    &mut self,
    search: Find,
  ) {
    let at = self.find(search).centre();
    self.move_to(at, Modifiers::default());
  }

  /// The pointer's shape the window shows now (M32); `None` while the
  /// pointer is outside it. See [`Session::cursor_icon`](dovetail_session::Session::cursor_icon)
  /// for how it is chosen.
  pub fn cursor_icon(&self) -> Option<CursorIcon> {
    self.session.cursor_icon()
  }

  /// Moves the pointer onto the middle of the element `search` finds, and
  /// gives the pointer's shape there (M32): the cursor that element asks
  /// for, or the one round it.
  ///
  /// # Panics
  ///
  /// As [`TestUi::find`].
  #[track_caller]
  pub fn cursor_over(
    &mut self,
    search: Find,
  ) -> CursorIcon {
    self.hover(search);
    self
      .cursor_icon()
      .expect("the pointer is in the window")
  }

  /// Holds the modifier keys `modifiers`, and no others, without pressing
  /// a key (M32), as a cursor over a link may change while Ctrl is held.
  pub fn hold(
    &mut self,
    modifiers: Modifiers,
  ) {
    self.session.set_modifiers(modifiers);
    self.update();
  }

  /// Moves the pointer to a point in the window, in logical pixels.
  pub fn move_to(
    &mut self,
    at: impl Into<Point>,
    modifiers: Modifiers,
  ) {
    let at: Point = at.into();
    self.session.set_pointer(at.into());
    if self.drag.is_some() {
      self.drag_moved(true);
    } else {
      self.session.pointer_moved(modifiers);
      self.pick_up_drag();
    }
    self.update();
  }

  /// Takes the pointer out of the window.
  pub fn leave(&mut self) {
    if self.drag.is_some() {
      // A drag follows the pointer outside the window.
      self.drag_moved(false);
    } else {
      self.session.pointer_left();
    }
    self.update();
  }

  /// Presses `button` at a point in the window, in logical pixels.
  pub fn pointer_down(
    &mut self,
    at: impl Into<Point>,
    button: PointerButton,
    modifiers: Modifiers,
  ) {
    let at: Point = at.into();
    // A window a modal window blocks refuses presses (M19).
    if self.refused() {
      self.update();
      return;
    }
    self.session.set_pointer(at.into());
    if self.drag.is_none() {
      self.session.pointer_moved(modifiers);
    }
    self.session.press(modifiers, button);
    self.pick_up_drag();
    self.update();
  }

  /// Lets go of `button` where the pointer is.
  pub fn pointer_up(
    &mut self,
    button: PointerButton,
    modifiers: Modifiers,
  ) {
    if button == PointerButton::Primary && self.drag.is_some() {
      // As a window does, the drag is told where the pointer is first, so
      // it drops on what is there now that the views have been built
      // again.
      let Point { x, y } = self.session.pointer();
      let inside = x >= 0.0 && y >= 0.0 && x < self.size.0 && y < self.size.1;
      self.drag_moved(inside);
      if let Some(drag) = self.drag.take() {
        self.drag_end = Some(drag.release(|()| Some(&self.session)));
      }
    }
    self.session.release(modifiers, button);
    self.update();
  }

  /// True while something is being dragged.
  pub fn dragging(&self) -> bool {
    self.drag.is_some()
  }

  /// How the last drag ended, as its source was told.
  pub fn drag_end(&self) -> Option<DragEnd> {
    self.drag_end
  }

  /// Picks up a drag that a pointer handler started, if one did. Its press
  /// then does not click.
  fn pick_up_drag(&mut self) {
    let Some(drag) = Drag::take_started() else {
      return;
    };
    if let Some(old) = self.drag.take() {
      old.cancel(|()| Some(&self.session));
    }
    self.session.cancel_press();
    self.drag = Some(drag);
    self.drag_end = None;
    self.drag_moved(true);
  }

  /// Tells the drag where the pointer is: in the window, or outside it.
  /// The window is taken to be at the screen's top-left corner.
  fn drag_moved(
    &mut self,
    inside: bool,
  ) {
    let Some(mut drag) = self.drag.take() else {
      return;
    };
    let pointer: (f32, f32) = self.session.pointer().into();
    let at = inside.then_some(((), &self.session, pointer));
    // The window is at the screen's top-left corner, so a source that
    // follows the drag on the screen, as a torn-off dock tab does (M32),
    // sees where it goes.
    drag.moved(at, Some(pointer), |()| Some(&self.session));
    self.drag = Some(drag);
  }

  /// Presses the main button at `from`, moves to `to` in a few steps, and
  /// lets go there: a slider's thumb or a splitter follows, and a drag and
  /// drop that a handler starts ends with a drop at `to`
  /// ([`TestUi::drag_end`] says how).
  pub fn drag(
    &mut self,
    from: impl Into<Point>,
    to: impl Into<Point>,
  ) {
    let from: Point = from.into();
    let to: Point = to.into();
    let none = Modifiers::default();
    self.pointer_down(from, PointerButton::Primary, none);
    const STEPS: u8 = 4;
    for i in 1..=STEPS {
      let t = f32::from(i) / f32::from(STEPS);
      let at = (from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
      self.move_to(at, none);
    }
    self.pointer_up(PointerButton::Primary, none);
  }

  /// Drags `files` over the element `search` finds, as if from another
  /// program (M21): the drop targets there are offered a drag of
  /// [`DroppedFiles`], from the nearest out. True when one would take
  /// them. The files stay over the window until [`TestUi::drop_files`] or
  /// [`TestUi::files_left`].
  ///
  /// # Panics
  ///
  /// As [`TestUi::find`].
  #[track_caller]
  pub fn drag_files_over(
    &mut self,
    search: Find,
    files: &[PathBuf],
  ) -> bool {
    let at = self.find(search).centre();
    let mut drag = match self.files_over.take() {
      Some(d) => d,
      None => Drag::new(
        DragData::new(DroppedFiles(files.to_vec())),
        Callback::new(|_| {}),
      ),
    };
    drag.moved(Some(((), &self.session, at.into())), None, |()| {
      Some(&self.session)
    });
    let taken = drag.taken_here();
    self.files_over = Some(drag);
    self.update();
    taken
  }

  /// The files dragged over the window with [`TestUi::drag_files_over`]
  /// leave it: the target they were over is told.
  pub fn files_left(&mut self) {
    if let Some(drag) = self.files_over.take() {
      drag.cancel(|()| Some(&self.session));
    }
    self.update();
  }

  /// Drops `files` on the element `search` finds, as if dragged there
  /// from another program (M21): they come over it, then are let go.
  /// True when a drop target took them.
  ///
  /// # Panics
  ///
  /// As [`TestUi::find`].
  #[track_caller]
  pub fn drop_files(
    &mut self,
    search: Find,
    files: &[PathBuf],
  ) -> bool {
    self.drag_files_over(search, files);
    let Some(drag) = self.files_over.take() else {
      return false;
    };
    let end = drag.release(|()| Some(&self.session));
    self.update();
    end == DragEnd::Dropped
  }

  /// Turns the wheel over the element `search` finds, by (`dx`, `dy`)
  /// logical pixels; positive shows more of what is right and below. True
  /// when something used it.
  ///
  /// # Panics
  ///
  /// As [`TestUi::find`].
  #[track_caller]
  pub fn scroll(
    &mut self,
    search: Find,
    dx: f32,
    dy: f32,
  ) -> bool {
    let at = self.find(search).centre();
    if self.blocked_by(self.front_window()).is_some() {
      return false;
    }
    self.session.set_pointer(at.into());
    let used = self.session.wheel(
      dx,
      dy,
      dovetail_core::WheelSource::Smooth,
      Modifiers::default(),
    );
    self.update();
    used
  }

  /// Pinches on a trackpad over the element `search` finds, as macOS sends
  /// it (D0065): a `magnification` of 0.1 makes what is under the fingers a
  /// tenth larger, and less than 0 makes it smaller. An element with
  /// `on_wheel` gets it as the wheel with Ctrl. True when something used
  /// it.
  ///
  /// # Panics
  ///
  /// As [`TestUi::find`].
  #[track_caller]
  pub fn pinch(
    &mut self,
    search: Find,
    magnification: f32,
  ) -> bool {
    let at = self.find(search).centre();
    if self.blocked_by(self.front_window()).is_some() {
      return false;
    }
    self.session.set_pointer(at.into());
    let used = self
      .session
      .pinch(magnification, Modifiers::default());
    self.update();
    used
  }

  // The keyboard.

  /// Gives keyboard focus to the element `search` finds, as an assistive
  /// tool can.
  ///
  /// # Panics
  ///
  /// As [`TestUi::find`].
  #[track_caller]
  pub fn focus(
    &mut self,
    search: Find,
  ) {
    let found = self.find(search);
    if let Some(key) = found.key() {
      self
        .session
        .carry_out(Request::Focus(key.clone()));
    }
    self.update();
  }

  /// Presses a key, as the keyboard would. True when the window used it.
  pub fn press(
    &mut self,
    event: KeyEvent,
  ) -> bool {
    // Escape gives up a drag.
    if event.is(NamedKey::Escape)
      && let Some(drag) = self.drag.take()
    {
      drag.cancel(|()| Some(&self.session));
      self.drag_end = Some(DragEnd::Cancelled);
      self.update();
      return true;
    }
    // A window a modal window blocks refuses keys (M19).
    if self.blocked_by(self.front_window()).is_some() {
      return false;
    }
    let used = self.session.key(&event);
    self.update();
    used
  }

  /// Presses a named key, such as Tab or Enter, with no modifiers.
  pub fn key(
    &mut self,
    key: NamedKey,
  ) -> bool {
    self.press(KeyEvent::named(key))
  }

  /// Types `text` one character at a time; `\n` presses Enter and `\t`
  /// presses Tab.
  ///
  /// Keys go to the element with focus, so a test focuses a field first:
  ///
  /// ```
  /// use dovetail::prelude::*;
  /// use dovetail_core::Role;
  /// use dovetail_testing::{TestUi, role};
  ///
  /// #[component]
  /// fn Search() -> View {
  ///   let words = use_state(String::new);
  ///   ui! { TextField { label: "Search", bind: words } }
  /// }
  ///
  /// let mut ui = TestUi::new(ui! { Search {} });
  /// let field = role(Role::TextInput).label("Search");
  /// ui.focus(field.clone());
  /// ui.type_text("parts");
  /// assert_eq!(ui.find(field).value(), Some("parts"));
  /// ```
  pub fn type_text(
    &mut self,
    text: &str,
  ) {
    for c in text.chars() {
      match c {
        '\n' => self.key(NamedKey::Enter),
        '\t' => self.key(NamedKey::Tab),
        c => self.press(KeyEvent::character(c)),
      };
    }
  }

  /// Presses the usual shortcut modifier with `key`: Command+`key` on
  /// macOS, Ctrl+`key` elsewhere, as Ctrl+S saves.
  pub fn shortcut(
    &mut self,
    key: char,
  ) -> bool {
    self.press(KeyEvent::new(
      KeyCode::Character(key.to_string()),
      Modifiers::COMMAND,
    ))
  }

  /// Puts `text` on the clipboard and pastes it with the shortcut.
  pub fn paste(
    &mut self,
    text: &str,
  ) -> bool {
    dovetail_core::set_clipboard_text(text)
      .expect("the clipboard took the text");
    self.shortcut('v')
  }

  /// What is on the clipboard, as a copy or cut left it.
  pub fn clipboard(&self) -> Option<String> {
    dovetail_core::clipboard_text()
  }

  // Time.

  /// The time on the test's clock.
  pub fn now(&self) -> Instant {
    dovetail_core::now()
  }

  /// Runs the rescues registered with `on_panic`, as the desktop does
  /// after a panic, and returns their notes for the report (M29). A test
  /// checks with it what its state saves, without panicking. Nothing ends.
  pub fn rescue(&self) -> Vec<String> {
    dovetail_core::host::run_rescues()
  }

  /// The messages logged on the test's thread since it began, at `level`
  /// or more important, oldest first (M29). `Level::Warning` gives
  /// warnings and errors. Every level is collected, whatever
  /// `DOVETAIL_LOG` keeps. Messages from other threads, such as a task's
  /// work, are not.
  pub fn logged(
    &self,
    level: dovetail_core::log::Level,
  ) -> Vec<dovetail_core::log::Record> {
    self.log.at_least(level)
  }

  /// Moves the clock forward by `time`. On the way, in order:
  ///
  /// - timers fire as they fall due, as a tooltip's wait;
  /// - while a component asks for frames, a frame every [`FRAME`] builds
  ///   it again, as a window at 60 frames a second does;
  /// - the window's own changes happen: the caret blinks, and overlay
  ///   scroll bars hide.
  ///
  /// Then the window lays out again.
  ///
  /// This notice hides itself after five seconds. The test moves the clock
  /// instead of waiting:
  ///
  /// ```
  /// use std::time::Duration;
  /// use dovetail::prelude::*;
  /// use dovetail::Task;
  /// use dovetail_testing::{TestUi, text};
  ///
  /// #[component]
  /// fn Notice() -> View {
  ///   let shown = use_state(|| true);
  ///   // Started once, in the first build, so it ends with `Notice`.
  ///   use_state(|| Task::after(Duration::from_secs(5), Callback::new(move |()| shown.set(false))));
  ///   if shown.get() { ui! { Text { value: "Saved" } } } else { View::fragment([]) }
  /// }
  ///
  /// let mut ui = TestUi::new(ui! { Notice {} });
  /// ui.advance(Duration::from_secs(4));
  /// assert!(ui.has(text("Saved")));
  /// ui.advance(Duration::from_secs(1));
  /// assert!(!ui.has(text("Saved")));
  /// ```
  pub fn advance(
    &mut self,
    time: Duration,
  ) {
    let target = dovetail_core::now() + time;
    // Each frame and deadline on the way, in order. Each sets the next one
    // later, so this ends; the limit is a guard.
    for _ in 0..1_000_000 {
      let now = dovetail_core::now();
      let frame = dovetail_core::frame_requested()
        .then(|| self.last_frame.unwrap_or(now) + FRAME);
      let deadline = self.session.next_deadline();
      let Some(at) = frame
        .into_iter()
        .chain(deadline)
        .min()
        .filter(|at| *at <= target)
      else {
        break;
      };
      self
        .clock
        .advance(at.saturating_duration_since(now));
      let now = dovetail_core::now();
      if frame == Some(at) {
        self.last_frame = Some(now);
        dovetail_core::host::start_frame();
      }
      if deadline.is_some_and(|d| d <= now) {
        self.session.tick(now);
      }
      self.update();
    }
    self
      .clock
      .advance(target.saturating_duration_since(dovetail_core::now()));
    self.update();
  }

  /// Waits, in real time, for the tasks running on other threads to end,
  /// and gives their results to their callbacks. Timers wait for
  /// [`TestUi::advance`] instead.
  ///
  /// # Panics
  ///
  /// When they have not ended after [`PATIENCE`].
  #[track_caller]
  pub fn run_tasks(&mut self) {
    let start = Instant::now();
    loop {
      dovetail_core::host::run_task_messages();
      self.update();
      let left = dovetail_core::host::tasks_running()
        - dovetail_core::host::timers_waiting();
      if left == 0 {
        return;
      }
      assert!(
        start.elapsed() < PATIENCE,
        "{left} tasks still running after {PATIENCE:?}"
      );
      std::thread::sleep(Duration::from_millis(5));
    }
  }

  /// Waits, in real time, until `done` is true, running tasks' callbacks
  /// meanwhile. For work on other threads; move the clock with
  /// [`TestUi::advance`] for timers.
  ///
  /// # Panics
  ///
  /// When `done` is still false after [`PATIENCE`]. The message names
  /// `what`, and shows what the window has.
  #[track_caller]
  pub fn wait_until(
    &mut self,
    what: &str,
    mut done: impl FnMut(&TestUi) -> bool,
  ) {
    let start = Instant::now();
    loop {
      if done(self) {
        return;
      }
      if start.elapsed() > PATIENCE {
        panic!(
          "timed out after {PATIENCE:?} waiting for {what}. The window \
           has:\n{}",
          self.describe()
        );
      }
      std::thread::sleep(Duration::from_millis(5));
      dovetail_core::host::run_task_messages();
      self.update();
    }
  }
}

impl Drop for TestUi {
  fn drop(&mut self) {
    // The next test on this thread starts with the real time, and the
    // usual settings, and with no host for windows.
    dovetail_core::host::set_window_host(None);
    dovetail_core::host::set_clock(None);
    dovetail_core::set_system_settings(SystemSettings::default());
  }
}
