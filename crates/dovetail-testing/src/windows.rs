//! Tests that use real windows (M20, decision D0026).
//!
//! Most tests need no window: use [`TestUi`](crate::TestUi). Use these for
//! what a real window adds: the system's window, the GPU drawing frames,
//! and the desktop's own handling of input.
//!
//! winit allows one event loop for each process, and on macOS it must run
//! on the main thread, which `#[test]` functions do not. So window tests
//! go in a test program of their own, with `harness = false`, whose `main`
//! calls [`run_window_tests`]:
//!
//! ```toml
//! [[test]]
//! name = "windows"
//! harness = false
//! ```
//!
//! ```no_run
//! use dovetail_core::Role;
//! use dovetail_testing::windows::{TestWindows, run_window_tests};
//! use dovetail_testing::role;
//! # fn app() -> dovetail_core::View { unimplemented!() }
//!
//! fn opens(t: &mut TestWindows) {
//!   let w = t.open("App", (400.0, 300.0), app());
//!   t.click(w, role(Role::Button).label("OK"));
//! }
//!
//! fn main() -> std::process::ExitCode {
//!   run_window_tests(&[("opens", opens)])
//! }
//! ```
//!
//! They open windows, so they run only with `--ignored`:
//! `cargo test --test windows -- --ignored`. A word after `--` runs only
//! the tests whose names hold it.
//!
//! Input goes to the window itself, never through the system, so a test
//! cannot type into another program. The windows ignore the real mouse, so
//! one over them cannot change what a test sees. Each window is brought to
//! the front when it opens. Time is real.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use dovetail_core::{
  CursorIcon, KeyCode, KeyEvent, Modifiers, NamedKey, Point, PointerButton,
  PointerKind, View, WindowPlace, WindowState,
};
use dovetail_desktop::{Context, Pumped, WindowId, WindowOptions, WindowStats};
use dovetail_session::AccessTree;

use crate::{Find, FindError, Found, PATIENCE, Show, ShowProps, find};

/// A window a test opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TestWindow(WindowId);

/// Real windows, driven by a test. One serves every test in a program.
///
/// This test opens a window with a text field, types in it, and checks
/// the text. It does not run here, as it opens a window:
///
/// ```no_run
/// use dovetail::prelude::*;
/// use dovetail_core::Role;
/// use dovetail_testing::role;
/// use dovetail_testing::windows::TestWindows;
///
/// #[component]
/// fn Search() -> View {
///   let words = use_state(String::new);
///   ui! { TextField { label: "Search", autofocus: true, bind: words } }
/// }
///
/// fn types(t: &mut TestWindows) {
///   let w = t.open("Search", (400.0, 120.0), ui! { Search {} });
///   t.type_text(w, "parts");
///   let field = t.find(w, role(Role::TextInput).label("Search"));
///   assert_eq!(field.value(), Some("parts"));
///   t.close(w);
/// }
/// ```
#[derive(Debug)]
pub struct TestWindows {
  pumped: Pumped,
  /// What is logged on the test's thread while it runs (M29).
  log: dovetail_core::log::Capture,
}

/// A window test: it gets the windows, and panics to fail.
pub type WindowTest = fn(&mut TestWindows);

impl TestWindows {
  /// Makes the event loop. The windows start in English, whatever the
  /// system's language, so a test reads the same words on every machine
  /// (M22). [`TestWindows::set_locale`] changes it.
  ///
  /// # Panics
  ///
  /// When the system has no windows to give, or one was made already in
  /// this process.
  pub fn new() -> Self {
    let log = dovetail_core::log::capture();
    let pumped = Pumped::new()
      .unwrap_or_else(|e| panic!("could not start the windows: {e}"));
    let mut windows = Self { pumped, log };
    windows.set_locale(dovetail_core::Locale::ENGLISH);
    windows
  }

  /// Runs `work` with the desktop's [`Context`] on the next turn of the
  /// loop, for what these functions do not cover.
  ///
  /// # Panics
  ///
  /// When the loop has ended.
  pub fn with<R: 'static>(
    &mut self,
    work: impl FnOnce(&mut Context<'_>) -> R + 'static,
  ) -> R {
    self
      .pumped
      .with(work)
      .unwrap_or_else(|e| panic!("the windows stopped: {e}"))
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

  /// Makes `locale` the system's language and formats for the windows'
  /// components (M22), as a user of it would have them. The windows
  /// follow at their next frame.
  pub fn set_locale(
    &mut self,
    locale: dovetail_core::Locale,
  ) {
    self.with(move |_| {
      dovetail_core::set_system_settings(dovetail_core::SystemSettings {
        locale,
        format_locale: locale,
        ..dovetail_core::system_settings()
      });
    });
  }

  /// Opens a window titled `title`, `size` logical pixels inside, showing
  /// `root`. It is brought to the front, and this waits for its first
  /// frame.
  ///
  /// # Panics
  ///
  /// When it cannot open, or draws no frame within [`PATIENCE`].
  #[track_caller]
  pub fn open(
    &mut self,
    title: &str,
    size: impl Into<dovetail_core::Size>,
    root: View,
  ) -> TestWindow {
    let options = WindowOptions::new(title).with_size(size);
    self.open_with(options, root)
  }

  /// Opens a window with `options`, such as size limits or a state (M19),
  /// showing `root`, as [`TestWindows::open`] does.
  ///
  /// # Panics
  ///
  /// When it cannot open, or draws no frame within [`PATIENCE`].
  #[track_caller]
  pub fn open_with(
    &mut self,
    options: WindowOptions,
    root: View,
  ) -> TestWindow {
    let root = View::component::<Show>(ShowProps { view: root });
    let id = self
      .with(move |cx| {
        let id = cx.open_ui_window(options, root)?;
        // A precaution: one macOS run did not draw windows opened after
        // the last one closed (D0026).
        cx.focus_window(id);
        Ok::<_, dovetail_desktop::Error>(id)
      })
      .unwrap_or_else(|e| panic!("could not open a window: {e}"));
    let w = TestWindow(id);
    self.wait_until("the window's first frame", move |t| {
      t.stats(w).presented > 0
    });
    w
  }

  /// The state a window says it is in (M19).
  ///
  /// # Panics
  ///
  /// When the window is not open.
  #[track_caller]
  pub fn state(
    &mut self,
    w: TestWindow,
  ) -> WindowState {
    self
      .with(move |cx| cx.window_state(w.0))
      .expect("the window is open")
  }

  /// Asks for a window to be put in `state`, and waits until it says it
  /// is (M19).
  ///
  /// # Panics
  ///
  /// When it is not in that state within [`PATIENCE`].
  #[track_caller]
  pub fn set_state(
    &mut self,
    w: TestWindow,
    state: WindowState,
  ) {
    self.with(move |cx| cx.set_window_state(w.0, state));
    self.wait_until(&format!("the window to be {state:?}"), move |t| {
      t.state(w) == state
    });
  }

  /// Where a window is, and the size of its drawing area, in logical
  /// pixels (M19).
  ///
  /// # Panics
  ///
  /// When the window is not open.
  #[track_caller]
  pub fn place(
    &mut self,
    w: TestWindow,
  ) -> WindowPlace {
    self
      .with(move |cx| cx.window_place(w.0))
      .expect("the window is open")
  }

  /// Asks for a window's drawing area to be `size` logical pixels. The
  /// system may refuse or change it: read [`TestWindows::place`].
  pub fn set_size(
    &mut self,
    w: TestWindow,
    size: impl Into<dovetail_core::Size>,
  ) {
    let size = size.into();
    self.with(move |cx| {
      cx.set_window_size(w.0, size);
    });
  }

  /// The one open window titled `title`, such as a window a component
  /// opened, waiting for it to open and draw its first frame (M19).
  ///
  /// # Panics
  ///
  /// When none is open with that title within [`PATIENCE`].
  #[track_caller]
  pub fn window_titled(
    &mut self,
    title: &str,
  ) -> TestWindow {
    let title = title.to_string();
    let mut found = None;
    self.wait_until(&format!("a window titled {title:?}"), |t| {
      let wanted = title.clone();
      found = t.with(move |cx| {
        cx.windows()
          .into_iter()
          .find(|w| cx.window_title(*w).as_deref() == Some(wanted.as_str()))
      });
      found.is_some_and(|w| t.stats(TestWindow(w)).presented > 0)
    });
    TestWindow(found.expect("found"))
  }

  /// Makes `root` the application's root, a tree with no window whose
  /// [`Window`](dovetail_core::Window)s open now, as `run_windows` does
  /// (M19). [`View::Empty`] takes the root away, which closes its windows.
  pub fn set_root(
    &mut self,
    root: View,
  ) {
    self.with(move |cx| cx.set_root(root));
  }

  /// Moves a window's top-left corner to `position`, in logical pixels.
  /// Wayland ignores this (M19).
  pub fn set_position(
    &mut self,
    w: TestWindow,
    position: impl Into<Point>,
  ) {
    let position: Point = position.into();
    self.with(move |cx| cx.set_window_position(w.0, position));
  }

  /// Asks a window to close as the user would, with its close button:
  /// its components are asked first (M19).
  pub fn request_close(
    &mut self,
    w: TestWindow,
  ) {
    self.with(move |cx| cx.request_close(w.0));
  }

  /// Asks the application to quit, as Quit in macOS's menu does: each
  /// window's components are asked first (D0055). Once all agree, the
  /// windows close and [`would_end`](Self::would_end) is true.
  pub fn request_quit(&mut self) {
    self.with(|cx| cx.request_quit());
    // One more turn, in which the windows are asked.
    self.with(|_| ());
  }

  /// The modal window that blocks a window, if one does (M19).
  pub fn blocked_by(
    &mut self,
    w: TestWindow,
  ) -> Option<TestWindow> {
    self.with(move |cx| cx.blocked_by(w.0).map(TestWindow))
  }

  /// Puts a window in front of the program's others, as a click on it
  /// does, without giving it the keyboard (D0059). Only on Windows:
  /// elsewhere it does nothing.
  pub fn raise(
    &mut self,
    w: TestWindow,
  ) {
    self.with(move |cx| cx.raise_window(w.0));
  }

  /// Whether the system shows window `a` in front of window `b` (D0059).
  /// Only on Windows: elsewhere it is `None`.
  pub fn is_in_front_of(
    &mut self,
    a: TestWindow,
    b: TestWindow,
  ) -> Option<bool> {
    self.with(move |cx| cx.is_in_front_of(a.0, b.0))
  }

  /// True while a window is open.
  pub fn is_open(
    &mut self,
    w: TestWindow,
  ) -> bool {
    self.with(move |cx| cx.windows().contains(&w.0))
  }

  /// Closes a window.
  pub fn close(
    &mut self,
    w: TestWindow,
  ) {
    self.with(move |cx| cx.close_window(w.0));
  }

  /// The windows open now, including those components opened.
  pub fn windows(&mut self) -> Vec<TestWindow> {
    self.with(|cx| cx.windows().into_iter().map(TestWindow).collect())
  }

  /// Closes every window, so the next test starts with none.
  pub fn close_all(&mut self) {
    for w in self.windows() {
      self.close(w);
    }
  }

  /// What a window has received from the system and the GPU.
  pub fn stats(
    &mut self,
    w: TestWindow,
  ) -> WindowStats {
    self.with(move |cx| cx.window_stats(w.0).unwrap_or_default())
  }

  // Finding.

  /// A window's accessibility tree, as last laid out.
  ///
  /// # Panics
  ///
  /// When the window is not open.
  #[track_caller]
  pub fn access_tree(
    &mut self,
    w: TestWindow,
  ) -> AccessTree {
    self
      .with(move |cx| cx.ui_session(w.0).map(|s| s.access_tree()))
      .unwrap_or_else(|| panic!("the window {w:?} is not open"))
  }

  /// A window's accessibility tree as text, one element a line.
  pub fn describe(
    &mut self,
    w: TestWindow,
  ) -> String {
    find::dump(&self.access_tree(w))
  }

  /// Every element in the window that matches `search`.
  pub fn find_all(
    &mut self,
    w: TestWindow,
    search: Find,
  ) -> Vec<Found> {
    find::search(&self.access_tree(w), None, &search)
  }

  /// The one element in the window that matches `search`, or why there
  /// is not exactly one.
  ///
  /// # Errors
  ///
  /// [`FindError`] when no element matches, or more than one does.
  pub fn try_find(
    &mut self,
    w: TestWindow,
    search: Find,
  ) -> Result<Found, FindError> {
    find::one(&self.access_tree(w), None, &search)
  }

  /// The one element in the window that matches `search`.
  ///
  /// # Panics
  ///
  /// When nothing or more than one matches, as
  /// [`TestUi::find`](crate::TestUi::find) does.
  #[track_caller]
  pub fn find(
    &mut self,
    w: TestWindow,
    search: Find,
  ) -> Found {
    self
      .try_find(w, search)
      .unwrap_or_else(|e| panic!("{e}"))
  }

  /// True when anything in the window matches `search`.
  pub fn has(
    &mut self,
    w: TestWindow,
    search: Find,
  ) -> bool {
    !self.find_all(w, search).is_empty()
  }

  /// The element with keyboard focus in the window, if one has it.
  pub fn focused(
    &mut self,
    w: TestWindow,
  ) -> Option<Found> {
    find::focused(&self.access_tree(w))
  }

  // Input. Each waits for the window to draw the result.

  /// The middle of the element `search` finds, where a click reaches it.
  #[track_caller]
  fn click_point(
    &mut self,
    w: TestWindow,
    search: Find,
  ) -> Point {
    let tree = self.access_tree(w);
    self
      .with(move |cx| {
        let session = cx.ui_session(w.0)?;
        Some(find::click_point(&tree, session.layout(), &search))
      })
      .unwrap_or_else(|| panic!("the window {w:?} is not open"))
      .unwrap_or_else(|e| panic!("{e}"))
  }

  /// Clicks the middle of the element `search` finds.
  ///
  /// # Panics
  ///
  /// As [`TestWindows::find`], when a click there would not reach the
  /// element, or when the window draws no frame.
  #[track_caller]
  pub fn click(
    &mut self,
    w: TestWindow,
    search: Find,
  ) {
    let at = self.click_point(w, search);
    self.click_at(w, at);
  }

  /// Clicks a point in the window, in logical pixels.
  #[track_caller]
  pub fn click_at(
    &mut self,
    w: TestWindow,
    at: impl Into<Point>,
  ) {
    let Point { x, y } = at.into();
    self.act(w, move |cx| cx.click(w.0, x, y));
  }

  /// Clicks the element `search` finds twice, quickly.
  ///
  /// # Panics
  ///
  /// As [`TestWindows::click`].
  #[track_caller]
  pub fn double_click(
    &mut self,
    w: TestWindow,
    search: Find,
  ) {
    let Point { x, y } = self.click_point(w, search);
    self.act(w, move |cx| {
      cx.click(w.0, x, y);
      cx.click(w.0, x, y);
    });
  }

  /// Clicks the element `search` finds with the second button.
  ///
  /// # Panics
  ///
  /// As [`TestWindows::click`].
  #[track_caller]
  pub fn right_click(
    &mut self,
    w: TestWindow,
    search: Find,
  ) {
    let at = self.click_point(w, search);
    let none = Modifiers::default();
    self.act(w, move |cx| {
      let second = PointerButton::Secondary;
      cx.pointer_button(w.0, PointerKind::Down, at, none, second);
      cx.pointer_button(w.0, PointerKind::Up, at, none, second);
    });
  }

  /// Moves the pointer onto the element `search` finds.
  #[track_caller]
  pub fn hover(
    &mut self,
    w: TestWindow,
    search: Find,
  ) {
    let at = self.find(w, search).centre();
    let none = Modifiers::default();
    self.act(w, move |cx| {
      cx.pointer_button(
        w.0,
        PointerKind::Move,
        at,
        none,
        PointerButton::Primary,
      )
    });
  }

  /// The pointer's shape window `w` shows now (M32); `None` while the
  /// pointer is outside it.
  ///
  /// # Panics
  ///
  /// When the window is not open.
  #[track_caller]
  pub fn cursor_icon(
    &mut self,
    w: TestWindow,
  ) -> Option<CursorIcon> {
    self
      .with(move |cx| cx.ui_session(w.0).map(|s| s.cursor_icon()))
      .unwrap_or_else(|| panic!("the window {w:?} is not open"))
  }

  /// Moves the pointer onto the element `search` finds in window `w`, and
  /// gives the pointer's shape there (M32).
  ///
  /// # Panics
  ///
  /// As [`TestWindows::find`], or when the window is not open.
  #[track_caller]
  pub fn cursor_over(
    &mut self,
    w: TestWindow,
    search: Find,
  ) -> CursorIcon {
    self.hover(w, search);
    self
      .cursor_icon(w)
      .expect("the pointer is in the window")
  }

  /// Takes the pointer out of the window.
  #[track_caller]
  pub fn leave(
    &mut self,
    w: TestWindow,
  ) {
    self.act(w, move |cx| cx.pointer_leave(w.0));
  }

  /// Presses the main button at `from`, moves to `to` in a few steps, and
  /// lets go there.
  #[track_caller]
  pub fn drag(
    &mut self,
    w: TestWindow,
    from: impl Into<Point>,
    to: impl Into<Point>,
  ) {
    let from: Point = from.into();
    let to: Point = to.into();
    let none = Modifiers::default();
    self.act(w, move |cx| {
      cx.pointer(w.0, PointerKind::Down, from.x, from.y, none);
      for i in 1..=4u8 {
        let t = f32::from(i) / 4.0;
        let at = (from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        cx.pointer(w.0, PointerKind::Move, at.0, at.1, none);
      }
      cx.pointer(w.0, PointerKind::Up, to.x, to.y, none);
    });
  }

  /// Drags `files` over the element `search` finds, as if from another
  /// program, through the window (M21): its drop targets are offered a
  /// drag of `DroppedFiles`. True when one would take them there. They
  /// stay over the window until [`TestWindows::drop_files`] or
  /// [`TestWindows::files_left`].
  #[track_caller]
  pub fn drag_files_over(
    &mut self,
    w: TestWindow,
    search: Find,
    files: &[std::path::PathBuf],
  ) -> bool {
    let at = self.find(w, search).centre();
    let files = files.to_vec();
    self.act(w, move |cx| cx.drag_files_over(w.0, at.into(), &files))
  }

  /// The files dragged over a window with
  /// [`TestWindows::drag_files_over`] leave it.
  #[track_caller]
  pub fn files_left(
    &mut self,
    w: TestWindow,
  ) {
    self.act(w, |cx| cx.files_left());
  }

  /// Drops `files` on the element `search` finds, as if dragged there from
  /// another program, through the window (M21): they come over it, then
  /// are let go. True when a drop target took them.
  #[track_caller]
  pub fn drop_files(
    &mut self,
    w: TestWindow,
    search: Find,
    files: &[std::path::PathBuf],
  ) -> bool {
    let at = self.find(w, search).centre();
    let files = files.to_vec();
    self.act(w, move |cx| cx.drop_files(w.0, at.into(), &files))
  }

  /// Presses the main button on the element `search` finds, and holds it
  /// there until [`TestWindows::pointer_up`], as a long press does (M25).
  /// Returns where it pressed.
  ///
  /// # Panics
  ///
  /// As [`TestWindows::click`].
  #[track_caller]
  pub fn pointer_down(
    &mut self,
    w: TestWindow,
    search: Find,
  ) -> Point {
    let at = self.click_point(w, search);
    self.pointer_down_at(w, at);
    at
  }

  /// Presses the main button at `at`, in logical pixels from the window's
  /// corner, and holds it there until [`TestWindows::pointer_up`] (M32).
  #[track_caller]
  pub fn pointer_down_at(
    &mut self,
    w: TestWindow,
    at: impl Into<Point>,
  ) {
    let Point { x, y } = at.into();
    let none = Modifiers::default();
    self.act(w, move |cx| {
      cx.pointer(w.0, PointerKind::Move, x, y, none);
      cx.pointer(w.0, PointerKind::Down, x, y, none);
    });
  }

  /// Lets go of the main button at `at`, after [`TestWindows::pointer_down`].
  #[track_caller]
  pub fn pointer_up(
    &mut self,
    w: TestWindow,
    at: impl Into<Point>,
  ) {
    let Point { x, y } = at.into();
    let none = Modifiers::default();
    self.act(w, move |cx| cx.pointer(w.0, PointerKind::Up, x, y, none));
  }

  /// Turns the wheel over the element `search` finds, by (`dx`, `dy`)
  /// logical pixels. True when something used it.
  #[track_caller]
  pub fn scroll(
    &mut self,
    w: TestWindow,
    search: Find,
    dx: f32,
    dy: f32,
  ) -> bool {
    let at = self.find(w, search).centre();
    self.act(w, move |cx| cx.wheel(w.0, at, (dx, dy)))
  }

  /// Presses a key in the window. True when the window used it.
  #[track_caller]
  pub fn press(
    &mut self,
    w: TestWindow,
    event: KeyEvent,
  ) -> bool {
    self.act(w, move |cx| cx.key(w.0, &event))
  }

  /// Presses a named key, such as Tab or Enter.
  #[track_caller]
  pub fn key(
    &mut self,
    w: TestWindow,
    key: NamedKey,
  ) -> bool {
    self.press(w, KeyEvent::named(key))
  }

  /// Types `text` one character at a time; `\n` presses Enter and `\t`
  /// presses Tab.
  #[track_caller]
  pub fn type_text(
    &mut self,
    w: TestWindow,
    text: &str,
  ) {
    let keys: Vec<KeyEvent> = text
      .chars()
      .map(|c| match c {
        '\n' => KeyEvent::named(NamedKey::Enter),
        '\t' => KeyEvent::named(NamedKey::Tab),
        c => KeyEvent::character(c),
      })
      .collect();
    self.act(w, move |cx| {
      for key in &keys {
        cx.key(w.0, key);
      }
    });
  }

  /// Presses Command+`key` on macOS, Ctrl+`key` elsewhere.
  #[track_caller]
  pub fn shortcut(
    &mut self,
    w: TestWindow,
    key: char,
  ) -> bool {
    self.press(
      w,
      KeyEvent::new(KeyCode::Character(key.to_string()), Modifiers::COMMAND),
    )
  }

  /// Puts `text` on the clipboard, which tests keep in memory, and pastes
  /// it with the shortcut.
  #[track_caller]
  pub fn paste(
    &mut self,
    w: TestWindow,
    text: &str,
  ) -> bool {
    dovetail_core::set_clipboard_text(text)
      .expect("the clipboard took the text");
    self.shortcut(w, 'v')
  }

  /// What is on the clipboard.
  pub fn clipboard(&self) -> Option<String> {
    dovetail_core::clipboard_text()
  }

  // The system's shell (M23).

  /// The notifications the application showed and has not withdrawn,
  /// oldest first.
  pub fn notifications(&self) -> Vec<dovetail_core::host::NotificationSpec> {
    crate::shell::notifications()
      .into_iter()
      .map(|(_, n)| n)
      .collect()
  }

  /// Clicks the newest notification titled `title`, or with `button`, the
  /// button labelled so, and waits for the loop to hand the click over.
  ///
  /// # Panics
  ///
  /// When no such notification or button is shown.
  #[track_caller]
  pub fn click_notification(
    &mut self,
    title: &str,
    button: Option<&str>,
  ) {
    crate::shell::queue_notification_click(title, button);
    self.wait_for_shell();
  }

  /// The tray icon the application shows, if any.
  pub fn tray(&self) -> Option<dovetail_core::TraySpec> {
    crate::shell::tray()
  }

  /// Clicks the tray icon.
  ///
  /// # Panics
  ///
  /// When none is shown.
  #[track_caller]
  pub fn click_tray(&mut self) {
    crate::shell::queue_tray_click();
    self.wait_for_shell();
  }

  /// Chooses the item labelled `label` from the tray icon's menu.
  ///
  /// # Panics
  ///
  /// When there is no tray icon, or no such item, or it is disabled.
  #[track_caller]
  pub fn choose_from_tray(
    &mut self,
    label: &str,
  ) {
    crate::shell::queue_tray_choice(label);
    self.wait_for_shell();
  }

  /// What the application's taskbar buttons or dock icon show.
  pub fn taskbar(&self) -> dovetail_core::TaskbarState {
    dovetail_core::taskbar().0
  }

  /// True when the application, if it were not a test, would end now: no
  /// windows are open, its exit policy ends it after its last, and no
  /// tray icon keeps it running; or it was asked to quit, and every window
  /// agreed.
  pub fn would_end(&mut self) -> bool {
    self.with(|cx| cx.would_end())
  }

  /// Lets the loop go round until the events queued are handed over.
  #[track_caller]
  fn wait_for_shell(&mut self) {
    self.wait_until("the click to be handed over", |_| {
      !dovetail_core::host::shell_events_waiting()
    });
    // One more turn, to show what the click changed.
    self.with(|_| ());
  }

  // Waiting.

  /// Runs `work`, then waits until the window has drawn a frame after it,
  /// or has closed, as a click on a window's own Close button closes it.
  #[track_caller]
  fn act<R: 'static>(
    &mut self,
    w: TestWindow,
    work: impl FnOnce(&mut Context<'_>) -> R + 'static,
  ) -> R {
    let before = self.stats(w).presented;
    let out = self.with(move |cx| {
      let out = work(cx);
      cx.request_redraw(w.0);
      out
    });
    self.wait_until("the window to draw what changed", move |t| {
      !t.is_open(w) || t.stats(w).presented > before
    });
    out
  }

  /// Waits, in real time, until `done` is true, letting the loop go round
  /// meanwhile.
  ///
  /// # Panics
  ///
  /// When `done` is still false after [`PATIENCE`]. The message names
  /// `what`, and says what each window has received from the system and
  /// the GPU, so a window that never draws can be traced (D0026).
  #[track_caller]
  pub fn wait_until(
    &mut self,
    what: &str,
    mut done: impl FnMut(&mut TestWindows) -> bool,
  ) {
    let start = Instant::now();
    loop {
      if done(self) {
        return;
      }
      if start.elapsed() > PATIENCE {
        let report = self.report();
        panic!("timed out after {PATIENCE:?} waiting for {what}.\n{report}");
      }
      if let Err(e) = self.pumped.pump() {
        panic!("the windows stopped while waiting for {what}: {e}");
      }
    }
  }

  /// Waits `time`, in real time, letting the loop go round.
  pub fn pause(
    &mut self,
    time: Duration,
  ) {
    let start = Instant::now();
    self.wait_until("a pause", move |_| start.elapsed() >= time);
  }

  /// One line for each window: what it has received.
  fn report(&mut self) -> String {
    let rows = self.with(|cx| {
      cx.windows()
        .into_iter()
        .map(|id| {
          let s = cx.window_stats(id).unwrap_or_default();
          // Where it is, and in what state, for waits on places (M19).
          let place = cx.window_place(id);
          format!(
            "  {:?}: {} redraw requests, {} frames shown, {} skipped, \
             hidden {:?}, focused {:?}, at {:?}, size {:?}, {:?}",
            cx.window_title(id).unwrap_or_default(),
            s.redraws,
            s.presented,
            s.skipped,
            s.occluded,
            s.focused,
            place.and_then(|p| p.position),
            place.map(|p| p.size),
            cx.window_state(id)
          )
        })
        .collect::<Vec<_>>()
    });
    if rows.is_empty() {
      "No windows are open.".into()
    } else {
      format!("The windows have received:\n{}", rows.join("\n"))
    }
  }
}

impl Default for TestWindows {
  fn default() -> Self {
    Self::new()
  }
}

/// Runs window tests in turn on one event loop, as `main` of a test
/// program with `harness = false`, and prints results as `cargo test`
/// does.
///
/// Without `--ignored` (or `--include-ignored`) it runs none, since they
/// open windows. A word that does not start with `-` runs only the tests
/// whose names hold it. A test fails when it panics or leaves a window
/// open; the next test starts with none open either way.
pub fn run_window_tests(tests: &[(&str, WindowTest)]) -> ExitCode {
  let args: Vec<String> = std::env::args().skip(1).collect();
  if !args
    .iter()
    .any(|a| a == "--ignored" || a == "--include-ignored")
  {
    println!(
      "\nrunning 0 tests (these open windows: run them with -- --ignored)\n"
    );
    return ExitCode::SUCCESS;
  }
  let filter: Vec<&String> = args
    .iter()
    .filter(|a| !a.starts_with('-'))
    .collect();
  let chosen: Vec<&(&str, WindowTest)> = tests
    .iter()
    .filter(|(name, _)| {
      filter.is_empty() || filter.iter().any(|f| name.contains(f.as_str()))
    })
    .collect();
  println!("\nrunning {} tests", chosen.len());
  let start = Instant::now();
  let mut windows = TestWindows::new();
  let mut failed = Vec::new();
  for (name, test) in &chosen {
    let begun = Instant::now();
    let outcome = catch_unwind(AssertUnwindSafe(|| test(&mut windows)))
      .map_err(|p| {
        p.downcast_ref::<String>()
          .cloned()
          .or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_owned()))
          .unwrap_or_else(|| "panicked".into())
      });
    let left = catch_unwind(AssertUnwindSafe(|| windows.windows().len()))
      .unwrap_or_default();
    let outcome = outcome.and_then(|()| match left {
      0 => Ok(()),
      n => Err(format!("left {n} windows open")),
    });
    // The next test starts with no windows, whatever this one did.
    let _ = catch_unwind(AssertUnwindSafe(|| windows.close_all()));
    match outcome {
      Ok(()) => println!("test {name} ... ok ({:.0?})", begun.elapsed()),
      Err(e) => {
        println!("test {name} ... FAILED");
        failed.push((*name, e));
      },
    }
  }
  if !failed.is_empty() {
    println!("\nfailures:");
    for (name, e) in &failed {
      println!("\n---- {name} ----\n{e}");
    }
  }
  println!(
    "\ntest result: {}. {} passed; {} failed; finished in {:.2}s\n",
    if failed.is_empty() { "ok" } else { "FAILED" },
    chosen.len() - failed.len(),
    failed.len(),
    start.elapsed().as_secs_f64()
  );
  if failed.is_empty() {
    ExitCode::SUCCESS
  } else {
    ExitCode::FAILURE
  }
}
