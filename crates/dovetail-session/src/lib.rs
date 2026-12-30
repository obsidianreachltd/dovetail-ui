//! One window's component tree, layout, focus and input, with no window
//! (M20, decision D0027).
//!
//! A [`Session`] holds what a window shows and how it answers input: the
//! component tree and its layout, keyboard focus, the element under the
//! pointer, a press in progress, scroll bars and the caret. It has no
//! window, GPU or system behind it. `dovetail-desktop` gives each window
//! a session and turns the system's events into calls on it; tests make
//! one directly, so they run the same code as a real window.
//!
//! What a session would read from the system is given to it instead, in
//! [`Settings`] and the [`Measure`] it lays text out with.
//!
//! A window with one box that counts its presses, clicked with no window:
//!
//! ```
//! use std::cell::Cell;
//! use std::rc::Rc;
//!
//! use dovetail_core::{
//!   BuildContext, Callback, Component, Element, ElementKind, Modifiers,
//!   PointerButton, View,
//! };
//! use dovetail_layout::FixedPitch;
//! use dovetail_session::{Session, SessionOptions};
//!
//! /// A box that counts its presses.
//! struct Counter;
//!
//! impl Component for Counter {
//!   type Props = Rc<Cell<u32>>;
//!
//!   fn build(presses: &Rc<Cell<u32>>, _: &mut BuildContext<'_>) -> View {
//!     let presses = Rc::clone(presses);
//!     Element::new(ElementKind::Box)
//!       .on_press(Callback::new(move |()| presses.set(presses.get() + 1)))
//!       .children([View::text("Press me")])
//!       .into()
//!   }
//! }
//!
//! let presses = Rc::new(Cell::new(0));
//! let mut session = Session::new(
//!   View::component::<Counter>(Rc::clone(&presses)),
//!   Box::new(FixedPitch::default()),
//!   SessionOptions::default(),
//! );
//! session.update(Some((200.0, 100.0)));
//!
//! let none = Modifiers::default();
//! session.set_pointer((5.0, 5.0));
//! session.pointer_moved(none);
//! session.press(none, PointerButton::Primary);
//! session.release(none, PointerButton::Primary);
//! assert_eq!(presses.get(), 1);
//! ```

use dovetail_core::{Axis, Point, WheelSource};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use dovetail_core::{
  AccessAction, Callback, CloseGuard, ComponentId, CursorIcon, Element,
  ImeEvent, KeyEvent, Modifiers, NamedKey, PointerButton, PointerEvent,
  PointerKind, SystemSettings, Tree, View, Viewport, WheelEvent, WindowStyle,
};
use dovetail_layout::{
  BoxKey, Content, Layout, LineMove, Measure, Rect, ShownScrollbar,
};

dovetail_locale::messages!(complete);

mod access;
mod cursor;
mod drag;

pub use access::{
  AccessId, AccessKind, AccessNode, AccessTree, Actions, Numeric, Scroll,
  TextField, Toggle, access_tree, files_over, named_by_contents,
};
pub use drag::Drag;

/// How far one notch of the mouse wheel scrolls, in logical pixels.
pub const WHEEL_STEP: f32 = 48.0;

/// How far the wheel turns to zoom to twice the size, in logical pixels:
/// what `Camera::wheel_factor` in `dovetail-controls` takes it for.
const WHEEL_DOUBLING: f32 = 5.0 * WHEEL_STEP;
/// The most one pinch event shrinks what is under it.
const SMALLEST_PINCH: f32 = 0.1;

/// How long scrollbars that show only while scrolling stay after it stops.
const BARS_SHOWN_FOR: Duration = Duration::from_millis(1000);
/// How long a scrollbar takes to fade in or out, or to widen or narrow
/// (M35, D0044): the theme's short motion.
const BAR_MOTION: Duration = Duration::from_millis(120);
/// How often a window is drawn while a scrollbar fades or widens.
const FRAME: Duration = Duration::from_millis(16);

/// A value moving from `from` to `to`, starting at `start` (M35).
#[derive(Clone, Copy, Debug)]
struct Fade {
  from: f32,
  to: f32,
  start: Instant,
}

impl Fade {
  fn still(value: f32) -> Fade {
    Fade {
      from: value,
      to: value,
      start: dovetail_core::now(),
    }
  }

  /// Where it is at `now`, over `length`, eased out.
  fn value(
    &self,
    now: Instant,
    length: Duration,
  ) -> f32 {
    let gone = now.saturating_duration_since(self.start);
    if length.is_zero() || gone >= length {
      return self.to;
    }
    let t = gone.as_secs_f32() / length.as_secs_f32();
    let eased = 1.0 - (1.0 - t) * (1.0 - t);
    self.from + (self.to - self.from) * eased
  }

  fn moving(
    &self,
    now: Instant,
    length: Duration,
  ) -> bool {
    self.value(now, length) != self.to
  }

  /// Turns it towards `to` from where it is now.
  fn toward(
    &mut self,
    to: f32,
    now: Instant,
    length: Duration,
  ) {
    if self.to != to {
      *self = Fade {
        from: self.value(now, length),
        to,
        start: now,
      };
    }
  }
}
/// How many times an update builds and lays out while what layout reports
/// changes the tree (M16).
const LAYOUT_PASSES: usize = 4;

/// What a session is told about the system, instead of asking it. The
/// window gives it new settings with [`Session::set_settings`] when the
/// system's change (M18).
///
/// A session told that the caret does not blink and motion is reduced:
///
/// ```
/// # use dovetail_core::View;
/// # use dovetail_core::{BuildContext, Component};
/// # /// Shows a fixed view.
/// # struct Show;
/// # impl Component for Show {
/// #   type Props = View;
/// #   fn build(view: &View, _: &mut BuildContext<'_>) -> View {
/// #     view.clone()
/// #   }
/// # }
/// use dovetail_layout::FixedPitch;
/// use dovetail_session::{Session, SessionOptions, Settings};
///
/// let mut settings = Settings::default();
/// settings.caret_blink = None;
/// settings.reduce_motion = true;
/// let options = SessionOptions { settings, ..SessionOptions::default() };
/// let view = View::component::<Show>(View::text("Hello"));
/// let session = Session::new(view, Box::new(FixedPitch::default()), options);
/// assert_eq!(session.settings().caret_blink, None);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Settings {
  /// How long the caret stays on, and then off; `None` when it does not
  /// blink.
  pub caret_blink: Option<Duration>,
  /// Presses closer together than this in time count as one double click.
  pub double_click_time: Duration,
  /// Presses closer together than this, in logical pixels across and
  /// down, count as one double click.
  pub double_click_distance: f32,
  /// Whether scroll bars show only while scrolling or under the pointer
  /// (D0044).
  pub overlay_scrollbars: bool,
  /// Less motion: scroll bars fade and widen at once (M18, M35).
  pub reduce_motion: bool,
}

impl From<SystemSettings> for Settings {
  /// The system's settings that a session uses.
  fn from(system: SystemSettings) -> Settings {
    Settings {
      caret_blink: system.caret_blink,
      double_click_time: system.double_click_time,
      double_click_distance: system.double_click_distance,
      overlay_scrollbars: system.overlay_scrollbars,
      reduce_motion: system.reduce_motion,
    }
  }
}

impl Default for Settings {
  /// The default system settings: a caret that blinks every 530 ms, 500
  /// ms and 4 pixels for a double click, and scroll bars that always
  /// show.
  fn default() -> Self {
    SystemSettings::default().into()
  }
}

/// What an action from an assistive tool asks the window to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
  /// Move keyboard focus to this element.
  Focus(BoxKey),
  /// Press this element.
  Click(BoxKey),
  /// Edit the text of this element.
  Edit(BoxKey, AccessAction),
}

/// What [`Session::update`] found, for the window to act on.
#[derive(Clone, Debug, Default)]
pub struct Update {
  /// The area whose boxes changed, in logical pixels.
  pub damage: Option<Rect>,
  /// An element asked for focus and it moved here, so the window should
  /// come to the front.
  pub focus_requested: bool,
  /// The title the elements ask for, when it changed.
  pub title: Option<String>,
  /// The window style the outermost theme asks for, when it changed.
  pub style: Option<WindowStyle>,
}

/// One window's component tree, layout, focus and input state.
///
/// Two buttons: Tab moves focus to the first, and Enter presses it.
///
/// ```
/// use std::cell::Cell;
/// use std::rc::Rc;
///
/// use dovetail_core::{
///   Callback, Element, ElementKind, KeyEvent, NamedKey, Role, View,
/// };
/// use dovetail_layout::FixedPitch;
/// use dovetail_session::{Session, SessionOptions};
/// # use dovetail_core::{BuildContext, Component};
/// # /// Shows a fixed view.
/// # struct Show;
/// # impl Component for Show {
/// #   type Props = View;
/// #   fn build(view: &View, _: &mut BuildContext<'_>) -> View {
/// #     view.clone()
/// #   }
/// # }
///
/// let pressed = Rc::new(Cell::new(None));
/// let button = |name: &'static str| -> View {
///   let pressed = Rc::clone(&pressed);
///   Element::new(ElementKind::Box)
///     .role(Role::Button)
///     .focusable(true)
///     .on_press(Callback::new(move |()| pressed.set(Some(name))))
///     .children([View::text(name)])
///     .into()
/// };
/// let view = Element::new(ElementKind::Row)
///   .children([button("Open"), button("Save")])
///   .into();
/// let mut session = Session::new(
///   View::component::<Show>(view),
///   Box::new(FixedPitch::default()),
///   SessionOptions::default(),
/// );
/// session.update(Some((300.0, 100.0)));
///
/// assert!(session.key(&KeyEvent::named(NamedKey::Tab)));
/// assert!(session.key(&KeyEvent::named(NamedKey::Enter)));
/// assert_eq!(pressed.get(), Some("Open"));
/// ```
pub struct Session {
  /// The drop target that files from another program are over, which
  /// assistive tools are told (M21). Set through a shared reference, by
  /// the drag.
  files_over: std::cell::RefCell<Option<BoxKey>>,
  settings: Settings,
  measure: Box<dyn Measure>,
  /// The window's title, which names it for assistive tools.
  title: String,
  tree: Tree,
  layout: Layout,
  /// The pointer, in logical pixels; NaN when it is outside.
  pointer: (f32, f32),
  /// The element with a press handler under the pointer when it was
  /// pressed. Kept by its key, not its handler: the element may be built
  /// again, with a new handler, before the button is let go.
  pressed: Option<BoxKey>,
  /// The pressed element while the pointer is over it, as last told to
  /// its pressed handler (M32).
  shown_pressed: Option<BoxKey>,
  /// The element with keyboard focus.
  focus: Option<BoxKey>,
  /// Focus came from the keyboard, so the focus ring is shown.
  focus_visible: bool,
  /// The focused element last scrolled into view (M35).
  revealed: Option<BoxKey>,
  /// The element with a pointer handler that the pointer went down on,
  /// and the click count. It receives moves and the release.
  captured: Option<(BoxKey, u32, PointerButton)>,
  /// The buttons held, whatever they were pressed on. A drag keeps its
  /// button here until it is let go.
  held: Vec<PointerButton>,
  /// The element last told of a move with no button held, and where in it
  /// the pointer was.
  followed: Option<(BoxKey, (f32, f32))>,
  /// Where Up and Down keep the caret across, while they are pressed one
  /// after another (M26).
  line_goal: Option<f32>,
  /// When and where the last press was, and its click count, for double
  /// clicks.
  last_click: Option<(Instant, (f32, f32), u32)>,
  /// The blinking caret is in its on half.
  caret_on: bool,
  /// When the caret next turns on or off, while it blinks.
  blink_at: Option<Instant>,
  /// Elements that had focus before, most recent last, to give focus back
  /// to when the focused element goes away.
  focus_history: Vec<BoxKey>,
  /// The elements that ask for focus when they appear, as last laid out.
  autofocused: HashSet<BoxKey>,
  /// The window has the keyboard: it is in front. Carets show only then.
  active: bool,
  /// The sizes last told to elements with a size handler.
  sizes: HashMap<BoxKey, (f32, f32)>,
  /// The viewports last told to elements with a scroll handler (M16).
  viewports: HashMap<BoxKey, Viewport>,
  /// The close guard of an element in the window, as last laid out (M11).
  guard: Option<(CloseGuard, Callback<()>)>,
  /// How the window looks, from its outermost theme (M14).
  style: WindowStyle,
  /// The elements with a hover handler under the pointer, as last told
  /// (M15).
  hovered: Vec<BoxKey>,
  /// The elements under the pointer that were told it moved onto them
  /// (D0062).
  entered: Vec<BoxKey>,
  /// Where the pointer was when it last moved; NaN when it is outside.
  moved_to: (f32, f32),
  /// The elements with a focus-within handler that hold focus, as last
  /// told (M15).
  within: Vec<BoxKey>,
  /// The scrollbar under the pointer, by element and direction (M15).
  bar_hot: Option<(BoxKey, Axis)>,
  /// The scrollbar whose thumb is being dragged, and how far along the
  /// thumb it was grabbed (M15).
  bar_drag: Option<(BoxKey, Axis, f32)>,
  /// When scrollbars that show only while scrolling hide again (M15).
  bars_hide_at: Option<Instant>,
  /// How far scrollbars have faded in (M35, D0044).
  bars_shown: Fade,
  /// How far each scrollbar that is or was under the pointer has widened
  /// (M35).
  bars_wide: HashMap<(BoxKey, Axis), Fade>,
  /// The modifier keys held, as last told (M32).
  modifiers: Modifiers,
  /// The cursor of a drag from this window, while it lasts (M32).
  drag_cursor: Option<CursorIcon>,
  /// The cursor chosen for the window; `None` with the pointer outside
  /// (M32).
  cursor_icon: Option<CursorIcon>,
  /// The cursor last given to the window to show (M32).
  cursor_shown: Option<CursorIcon>,
}

impl std::fmt::Debug for Session {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("Session")
      .field("title", &self.title)
      .field("focus", &self.focus)
      .finish_non_exhaustive()
  }
}

/// How a [`Session`] starts: its window's title, the component it is
/// built inside, and the system's settings.
#[derive(Clone, Debug, Default)]
pub struct SessionOptions {
  /// The window's title.
  pub title: String,
  /// The component whose provided values the session's components see,
  /// as a window opened by a component does.
  pub context: Option<ComponentId>,
  /// The system's settings.
  pub settings: Settings,
}

impl Session {
  /// Mounts `root`, a component view, as a window does when it opens.
  /// `measure` measures its text. Nothing is built or laid out until
  /// [`Session::update`].
  ///
  /// # Panics
  ///
  /// If `root` is not a component view.
  pub fn new(
    root: View,
    measure: Box<dyn Measure>,
    options: SessionOptions,
  ) -> Self {
    let SessionOptions { title, context, settings } = options;
    // Bars that hide start hidden (D0044).
    let bars_shown = Fade::still(if settings.overlay_scrollbars {
      0.0
    } else {
      1.0
    });
    let mut tree = Tree::new();
    tree.mount_within(root, context);
    Self {
      settings,
      measure,
      title,
      tree,
      layout: Layout::new(),
      pointer: (f32::NAN, f32::NAN),
      pressed: None,
      shown_pressed: None,
      focus: None,
      focus_visible: false,
      revealed: None,
      captured: None,
      held: Vec::new(),
      followed: None,
      line_goal: None,
      last_click: None,
      caret_on: true,
      blink_at: None,
      focus_history: Vec::new(),
      autofocused: HashSet::new(),
      files_over: std::cell::RefCell::new(None),
      active: true,
      sizes: HashMap::new(),
      viewports: HashMap::new(),
      guard: None,
      style: WindowStyle::default(),
      hovered: Vec::new(),
      entered: Vec::new(),
      moved_to: (f32::NAN, f32::NAN),
      within: Vec::new(),
      bar_hot: None,
      bar_drag: None,
      bars_hide_at: None,
      bars_shown,
      bars_wide: HashMap::new(),
      modifiers: Modifiers::default(),
      drag_cursor: None,
      cursor_icon: None,
      cursor_shown: None,
    }
  }

  /// Builds what changed, and lays it out in `size` logical pixels, when
  /// the window shows anything (`None` while it is minimised).
  ///
  /// Sizes and scroll positions told after layout can change what is
  /// built, as a long list makes the rows that came into sight (M16,
  /// D0022): it builds and lays out again, a few times at most. Anything
  /// left waits for the next update.
  pub fn update(
    &mut self,
    size: Option<(f32, f32)>,
  ) -> Update {
    self.tree.update();
    let Some((width, height)) = size else {
      return Update::default();
    };
    let mut update = Update::default();
    // The window runs in its language's direction, unless a `Localised`
    // inside chooses another (M22).
    self
      .layout
      .set_direction(dovetail_locale::direction_of(
        dovetail_core::system_locale(),
      ));
    let mut again = false;
    for pass in 0..LAYOUT_PASSES {
      if pass > 0 {
        if !self.tree.needs_update() && !again {
          break;
        }
        self.tree.update();
      }
      let changes =
        self
          .layout
          .update(&self.tree, width, height, self.measure.as_ref());
      if let Some(d) = changes.damage_bounds() {
        update.damage = Some(update.damage.map_or(d, |old| old.union(&d)));
      }
      self.settle_focus();
      self.update_focus_within();
      self.update_hover();
      self.update_entered(false);
      self.update_pressed();
      self.follow_pointer(false);
      update.focus_requested |= self.take_focus_request();
      // Newly focused, it is scrolled into view, which shows after
      // another pass.
      again = self.reveal_focus();
      self.report_sizes();
      self.report_scrolls();
    }
    // What is under a still pointer may have changed (M32).
    self.refresh_cursor();
    update.title = self.read_lifecycle();
    update.style = self.read_style();
    // The caret blinks while the window is in front and the focused
    // element shows one; otherwise it stays on, or off in the background.
    let blinking = self.active && self.has_caret();
    match (blinking, self.settings.caret_blink) {
      (true, Some(rate)) => {
        if self.blink_at.is_none() {
          self.blink_at = Some(dovetail_core::now() + rate);
        }
      },
      _ => {
        self.caret_on = true;
        self.blink_at = None;
      },
    }
    update
  }

  /// True when something changed that the next update must build.
  pub fn needs_update(&self) -> bool {
    self.tree.needs_update()
  }

  /// The layout, as last updated.
  pub fn layout(&self) -> &Layout {
    &self.layout
  }

  /// What the session lays text out with.
  pub fn measure(&self) -> &dyn Measure {
    self.measure.as_ref()
  }

  /// The window's title: the one it opened with, or the last one its
  /// elements asked for.
  pub fn title(&self) -> &str {
    &self.title
  }

  /// True when component `id` is in this window's tree, as the component
  /// that opened a modal window is in its owner's (M19).
  pub fn contains(
    &self,
    id: dovetail_core::ComponentId,
  ) -> bool {
    self.tree.contains(id)
  }

  /// Sets the title, as a component that opened the window can.
  pub fn set_title(
    &mut self,
    title: impl Into<String>,
  ) {
    self.title = title.into();
  }

  /// The window style the outermost theme asks for, as last updated.
  pub fn style(&self) -> WindowStyle {
    self.style
  }

  /// The close guard of an element in the window, as last updated (M11).
  pub fn close_guard(&self) -> Option<(CloseGuard, Callback<()>)> {
    self.guard.clone()
  }

  /// The element with keyboard focus.
  pub fn focus(&self) -> Option<&BoxKey> {
    self.focus.as_ref()
  }

  /// The element with keyboard focus, as last laid out.
  pub fn focused_element(&self) -> Option<&Element> {
    self.layout.element(self.focus.as_ref()?)
  }

  /// The pointer, in logical pixels; NaN when it is outside the window.
  pub fn pointer(&self) -> Point {
    self.pointer.into()
  }

  /// Moves the pointer without telling anything, as before a press or a
  /// wheel at a new place.
  pub fn set_pointer(
    &mut self,
    at: (f32, f32),
  ) {
    self.pointer = at;
  }

  /// True when the window has the keyboard: it is in front.
  pub fn active(&self) -> bool {
    self.active
  }

  /// The window came to the front or went behind. The caret shows again.
  pub fn set_active(
    &mut self,
    active: bool,
  ) {
    self.active = active;
    self.wake_caret();
  }

  /// Whether the caret is drawn now: in front, and in its on half.
  pub fn caret_visible(&self) -> bool {
    self.active && self.caret_on
  }

  /// While the caret blinks, whether it is in its on half; `None` when it
  /// does not blink.
  pub fn caret_blink(&self) -> Option<bool> {
    self.blink_at.map(|_| self.caret_on)
  }

  /// The settings the session follows now.
  pub fn settings(&self) -> Settings {
    self.settings
  }

  /// Gives the session new settings, when the system's change. A new
  /// blink rate starts at once, and the caret stays on when blinking
  /// stops. True when the window must be drawn again: the caret or the
  /// scroll bars may look different.
  pub fn set_settings(
    &mut self,
    settings: Settings,
  ) -> bool {
    if settings == self.settings {
      return false;
    }
    let old = std::mem::replace(&mut self.settings, settings);
    if old.caret_blink != settings.caret_blink {
      self.caret_on = true;
      self.blink_at = match settings.caret_blink {
        Some(rate) if self.blink_at.is_some() => {
          Some(dovetail_core::now() + rate)
        },
        _ => None,
      };
    }
    if !settings.overlay_scrollbars {
      self.bars_hide_at = None;
    }
    self.steer_bars();
    old.caret_blink != settings.caret_blink
      || old.overlay_scrollbars != settings.overlay_scrollbars
  }

  /// When the session next changes by itself: the caret blinks, or
  /// scrollbars hide.
  pub fn next_deadline(&self) -> Option<Instant> {
    let now = dovetail_core::now();
    let frame = self.bars_moving(now).then(|| now + FRAME);
    [self.blink_at, self.bars_hide_at, frame]
      .into_iter()
      .flatten()
      .min()
  }

  /// Carries out what is due by `now`: the caret turns on or off, and
  /// scrollbars hide. True when the window must be drawn again.
  pub fn tick(
    &mut self,
    now: Instant,
  ) -> bool {
    let mut changed = false;
    if let Some(rate) = self.settings.caret_blink
      && self.blink_at.is_some_and(|at| at <= now)
    {
      self.caret_on = !self.caret_on;
      self.blink_at = Some(now + rate);
      changed = true;
    }
    if self.bars_hide_at.is_some_and(|at| at <= now) {
      self.bars_hide_at = None;
      self.steer_bars();
      changed = true;
    }
    // A scrollbar fading or widening is drawn again each frame.
    if self.bars_moving(now) {
      changed = true;
    }
    let length = self.bar_motion();
    self
      .bars_wide
      .retain(|_, f| f.to > 0.0 || f.moving(now, length));
    changed
  }

  /// Scrolls the focused element into view once each time focus moves to
  /// it (M35). Returns true when something scrolled.
  fn reveal_focus(&mut self) -> bool {
    if self.focus == self.revealed {
      return false;
    }
    self.revealed = self.focus.clone();
    match &self.focus {
      Some(key) => self.layout.reveal(key),
      None => false,
    }
  }

  /// Moves focus to `focus`, telling the element that loses it and the one
  /// that gains it.
  fn set_focus(
    &mut self,
    focus: Option<BoxKey>,
  ) {
    if focus == self.focus {
      return;
    }
    let old = std::mem::replace(&mut self.focus, focus);
    if let Some(old) = &old {
      self.focus_history.retain(|k| k != old);
      self.focus_history.push(old.clone());
      if self.focus_history.len() > 32 {
        self.focus_history.remove(0);
      }
    }
    let tell = |key: &Option<BoxKey>, focused: bool| {
      if let Some(on_focus) = key
        .as_ref()
        .and_then(|k| self.layout.element(k))
        .and_then(|e| e.on_focus.as_ref())
      {
        on_focus.call(focused);
      }
    };
    tell(&old, false);
    tell(&self.focus, true);
    self.update_focus_within();
  }

  /// Tells elements with a hover handler that the pointer came onto them
  /// or left them (M15). Run after the pointer moves and after layout,
  /// since things can move under a still pointer.
  fn update_hover(&mut self) {
    let (x, y) = self.pointer;
    let now = if x.is_nan() || y.is_nan() {
      Vec::new()
    } else {
      self.layout.hover_targets_at(x, y)
    };
    if now == self.hovered {
      return;
    }
    let before = std::mem::replace(&mut self.hovered, now);
    self.tell_changes(&before, |e| e.on_hover.as_ref(), true);
  }

  /// Tells elements that ask that the pointer moved onto them (D0062).
  /// After layout, with `moved` false, it tells nothing: it forgets those no
  /// longer under the pointer, so they are told again when it comes back.
  fn update_entered(
    &mut self,
    moved: bool,
  ) {
    let (x, y) = self.pointer;
    let now = if x.is_nan() || y.is_nan() {
      Vec::new()
    } else {
      self.layout.pointer_enter_targets_at(x, y)
    };
    if !moved {
      self.entered.retain(|k| now.contains(k));
      return;
    }
    let before = std::mem::replace(&mut self.entered, now);
    for key in self
      .entered
      .iter()
      .filter(|k| !before.contains(k))
    {
      if let Some(h) = self
        .layout
        .element(key)
        .and_then(|e| e.on_pointer_enter.as_ref())
      {
        h.call(());
      }
    }
  }

  /// Tells the pressed element's pressed handler whether it looks pressed:
  /// while the first button is held and the pointer is over it (M32).
  fn update_pressed(&mut self) {
    let (x, y) = self.pointer;
    let now = self.pressed.clone().filter(|p| {
      !x.is_nan() && self.layout.press_target_at(x, y).as_ref() == Some(p)
    });
    if now == self.shown_pressed {
      return;
    }
    let before = std::mem::replace(&mut self.shown_pressed, now.clone());
    for (key, on) in [(before, false), (now, true)] {
      if let Some(h) = key
        .and_then(|k| self.layout.element(&k))
        .and_then(|e| e.on_pressed.clone())
      {
        h.call(on);
      }
    }
  }

  /// Tells elements with a focus-within handler that focus came into them
  /// or went out (M15).
  fn update_focus_within(&mut self) {
    let now = self
      .focus
      .as_ref()
      .map(|f| self.layout.focus_within_targets(f))
      .unwrap_or_default();
    if now == self.within {
      return;
    }
    let before = std::mem::replace(&mut self.within, now);
    self.tell_changes(&before, |e| e.on_focus_within.as_ref(), false);
  }

  /// Calls `handler` with `false` on elements in `before` that are not in
  /// the new list, then with `true` on new ones.
  fn tell_changes(
    &self,
    before: &[BoxKey],
    handler: impl Fn(&Element) -> Option<&Callback<bool>>,
    hover: bool,
  ) {
    let now = if hover { &self.hovered } else { &self.within };
    let call = |key: &BoxKey, on: bool| {
      if let Some(h) = self.layout.element(key).and_then(&handler) {
        h.call(on);
      }
    };
    for key in before.iter().filter(|k| !now.contains(k)) {
      call(key, false);
    }
    for key in now.iter().filter(|k| !before.contains(k)) {
      call(key, true);
    }
  }

  /// A button went down where the pointer is. True when focus or a
  /// scrollbar changed, so the window must be drawn again.
  pub fn press(
    &mut self,
    modifiers: Modifiers,
    button: PointerButton,
  ) -> bool {
    let before = (self.focus.clone(), self.focus_visible);
    self.modifiers = modifiers;
    if !self.held.contains(&button) {
      self.held.push(button);
    }
    self.press_inner(modifiers, button);
    self.update_pressed();
    self.refresh_cursor();
    (self.focus.clone(), self.focus_visible) != before || self.bar_hot.is_some()
  }

  fn press_inner(
    &mut self,
    modifiers: Modifiers,
    button: PointerButton,
  ) {
    self.wake_caret();
    let (x, y) = self.pointer;
    if self.captured.is_some() || self.bar_drag.is_some() {
      // Another button is already held; this one is ignored.
      return;
    }
    if button == PointerButton::Primary && self.press_scrollbar(x, y) {
      return;
    }
    if button == PointerButton::Primary {
      // A click focuses what it lands on, without showing the ring.
      self.set_focus(self.layout.focusable_at(x, y));
      self.focus_visible = false;
      self.pressed = self.layout.press_target_at(x, y);
    }

    let now = dovetail_core::now();
    let clicks = match self.last_click {
      Some((at, (px, py), n))
        if now.duration_since(at) <= self.settings.double_click_time
          && (px - x).abs() <= self.settings.double_click_distance
          && (py - y).abs() <= self.settings.double_click_distance =>
      {
        n + 1
      },
      _ => 1,
    };
    self.last_click = Some((now, (x, y), clicks));
    if button == PointerButton::Secondary
      && let Some(on_menu) = self
        .layout
        .context_menu_target_at(x, y)
        .and_then(|k| self.layout.element(&k))
        .and_then(|e| e.on_context_menu.clone())
    {
      on_menu.call((x, y).into());
    }
    self.captured = self
      .layout
      .pointer_target_at(x, y)
      .map(|key| (key, clicks, button));
    self.send_pointer(PointerKind::Down, modifiers);
  }

  /// Forgets the press in progress, as when a drag starts from it: the
  /// pressed element gets no more pointer events, and does not click.
  pub fn cancel_press(&mut self) {
    self.captured = None;
    self.pressed = None;
    self.update_pressed();
    self.refresh_cursor();
  }

  /// The wheel over the pointer: an element that handles the wheel gets it
  /// (as a canvas zooms); otherwise what is under the pointer scrolls by
  /// (`dx`, `dy`) logical pixels, sideways with Shift. `source` says
  /// what turned it. True when something used it.
  pub fn wheel(
    &mut self,
    dx: f32,
    dy: f32,
    source: WheelSource,
    modifiers: Modifiers,
  ) -> bool {
    let (x, y) = self.pointer;
    if x.is_nan() {
      return false;
    }
    if let Some(key) = self.layout.wheel_target_at(x, y)
      && let (Some(element), Some(rect)) =
        (self.layout.element(&key), self.layout.rect_of(&key))
      && let Some(on_wheel) = element.on_wheel.clone()
    {
      let mut event = WheelEvent::new(x - rect.x, y - rect.y, dx, dy);
      event.source = source;
      event.modifiers = modifiers;
      on_wheel.call(event);
      return true;
    }
    let (dx, dy) = if modifiers.shift && dx == 0.0 {
      (dy, 0.0)
    } else {
      (dx, dy)
    };
    let scrolled = self.layout.scroll_by(x, y, dx, dy);
    if scrolled {
      self.show_bars();
      // Other elements are under the pointer now (M32).
      self.refresh_cursor();
    }
    scrolled
  }

  /// A trackpad pinch over the pointer, on a system that tells it from the
  /// wheel (D0065). `magnification` is how much larger the fingers make
  /// what is under them since the last event: 0.1 is a tenth larger, and
  /// less than 0 is smaller. An element that handles the wheel gets it as
  /// the wheel with Ctrl, as Windows sends a pinch. Nothing scrolls. True
  /// when an element used it.
  pub fn pinch(
    &mut self,
    magnification: f32,
    modifiers: Modifiers,
  ) -> bool {
    let (x, y) = self.pointer;
    // The system may send a magnification that is not a number, and sends
    // 0 as a pinch starts and ends.
    if x.is_nan()
      || !magnification.is_finite()
      || magnification == 0.0
      || self.layout.wheel_target_at(x, y).is_none()
    {
      return false;
    }
    let scale = (1.0 + magnification).max(SMALLEST_PINCH);
    self.wheel(
      0.0,
      -scale.log2() * WHEEL_DOUBLING,
      WheelSource::Smooth,
      Modifiers { control: true, ..modifiers },
    )
  }

  /// A press with the main button on a scrollbar (M15): on the thumb it
  /// starts a drag, and on the track it moves one page towards the
  /// pointer. True when there was a bar there.
  fn press_scrollbar(
    &mut self,
    x: f32,
    y: f32,
  ) -> bool {
    let Some(bar) = self.layout.scrollbar_at(x, y) else {
      return false;
    };
    let Some((Point { x: ox, y: oy }, _)) = self.layout.scroll_extent(&bar.key)
    else {
      return false;
    };
    let (along, start, length) = if bar.axis == Axis::Vertical {
      (y, bar.thumb.y, bar.thumb.height)
    } else {
      (x, bar.thumb.x, bar.thumb.width)
    };
    if (start..start + length).contains(&along) {
      self.bar_drag = Some((bar.key.clone(), bar.axis, along - start));
    } else {
      let page = if along < start { -bar.page } else { bar.page };
      if bar.axis == Axis::Vertical {
        self
          .layout
          .scroll_to(&bar.key, None, Some(oy + page));
      } else {
        self
          .layout
          .scroll_to(&bar.key, Some(ox + page), None);
      }
    }
    self.bar_hot = Some((bar.key, bar.axis));
    self.show_bars();
    true
  }

  /// Drags a scrollbar's thumb to the pointer. True when it moved.
  fn drag_scrollbar(&mut self) -> bool {
    let Some((key, axis, grab)) = self.bar_drag.clone() else {
      return false;
    };
    let (x, y) = self.pointer;
    let Some(bar) = self
      .layout
      .scrollbars()
      .into_iter()
      .find(|b| b.key == key && b.axis == axis)
    else {
      return false;
    };
    let Some((_, Point { x: max_x, y: max_y })) =
      self.layout.scroll_extent(&key)
    else {
      return false;
    };
    self.show_bars();
    if axis == Axis::Vertical {
      let offset = bar.offset_for(y - grab - bar.track.y, max_y);
      self.layout.scroll_to(&key, None, Some(offset))
    } else {
      let offset = bar.offset_for(x - grab - bar.track.x, max_x);
      self.layout.scroll_to(&key, Some(offset), None)
    }
  }

  /// Shows scrollbars that show only while scrolling, for a second.
  fn show_bars(&mut self) {
    if self.settings.overlay_scrollbars {
      self.bars_hide_at = Some(dovetail_core::now() + BARS_SHOWN_FOR);
    }
    self.steer_bars();
  }

  /// How long bars take to fade and widen: none with less motion (M18).
  fn bar_motion(&self) -> Duration {
    if self.settings.reduce_motion {
      Duration::ZERO
    } else {
      BAR_MOTION
    }
  }

  /// Turns the bars' fades towards what they should show now: shown
  /// unless they hide and nothing shows them, and wide under the pointer
  /// or while dragged (M35, D0044).
  fn steer_bars(&mut self) {
    let now = dovetail_core::now();
    let length = self.bar_motion();
    let shown = !self.settings.overlay_scrollbars
      || self.bars_hide_at.is_some()
      || self.bar_drag.is_some()
      || self.bar_hot.is_some();
    self
      .bars_shown
      .toward(if shown { 1.0 } else { 0.0 }, now, length);
    let active = match &self.bar_drag {
      Some((key, axis, _)) => Some((key.clone(), *axis)),
      None => self.bar_hot.clone(),
    };
    for (bar, fade) in &mut self.bars_wide {
      if Some(bar) != active.as_ref() {
        fade.toward(0.0, now, length);
      }
    }
    if let Some(bar) = active {
      self
        .bars_wide
        .entry(bar)
        .or_insert_with(|| Fade::still(0.0))
        .toward(1.0, now, length);
    }
  }

  /// Whether a bar is still fading or widening at `now`.
  fn bars_moving(
    &self,
    now: Instant,
  ) -> bool {
    let length = self.bar_motion();
    self.bars_shown.moving(now, length)
      || self
        .bars_wide
        .values()
        .any(|f| f.moving(now, length))
  }

  /// The scrollbars to paint now, with how far each has widened, as under
  /// the pointer, and faded in (M15, M35).
  pub fn scrollbars(&self) -> Vec<ShownScrollbar> {
    let now = dovetail_core::now();
    let length = self.bar_motion();
    let shown = self.bars_shown.value(now, length);
    // Hidden, and not starting to show.
    if shown <= 0.0 && self.bars_shown.to <= 0.0 {
      return Vec::new();
    }
    self
      .layout
      .scrollbars()
      .into_iter()
      .map(|bar| {
        let wide = self
          .bars_wide
          .get(&(bar.key.clone(), bar.axis))
          .map_or(0.0, |f| f.value(now, length));
        ShownScrollbar { bar, wide, shown }
      })
      .collect()
  }

  /// After a layout: an element that asks for focus and has just appeared
  /// takes it; otherwise, if the focused element went away, focus goes back
  /// to the one focused before it that is still there.
  fn settle_focus(&mut self) {
    let wanting: Vec<BoxKey> = self
      .layout
      .boxes()
      .iter()
      .filter(|b| matches!(&b.content, Content::Element(e) if e.autofocus))
      .map(|b| b.key.clone())
      .collect();
    let new = wanting
      .iter()
      .find(|k| !self.autofocused.contains(*k) && self.layout.can_focus(k))
      .cloned();
    self.autofocused = wanting.into_iter().collect();
    if let Some(key) = new {
      self.set_focus(Some(key));
      self.focus_visible = true;
      return;
    }
    if self
      .focus
      .as_ref()
      .is_some_and(|f| !self.layout.can_focus(f))
    {
      // The focused element is gone: it is not kept in the history.
      self.focus = None;
      while let Some(previous) = self.focus_history.pop() {
        if self.layout.can_focus(&previous) {
          self.set_focus(Some(previous));
          return;
        }
      }
    }
  }

  /// Carries out a request from an assistive tool.
  pub fn carry_out(
    &mut self,
    request: Request,
  ) {
    self.wake_caret();
    match request {
      Request::Focus(key) => {
        if self.layout.can_focus(&key) {
          self.set_focus(Some(key));
          self.focus_visible = true;
        }
      },
      Request::Click(key) => {
        if let Some(on_press) = self
          .layout
          .element(&key)
          .and_then(|e| e.on_press.clone())
        {
          on_press.call(());
        }
      },
      Request::Edit(key, action) => {
        if let Some(on_access) = self
          .layout
          .element(&key)
          .and_then(|e| e.on_access.clone())
        {
          on_access.call(action);
        }
      },
    }
  }

  /// Shows the caret and starts its blink again, as after typing or a
  /// click, so it does not vanish while in use.
  fn wake_caret(&mut self) {
    self.caret_on = true;
    self.blink_at = None;
  }

  /// True when the focused element has a caret showing.
  fn has_caret(&self) -> bool {
    self
      .focused_element()
      .and_then(|e| e.text_cursor)
      .is_some_and(|c| c.show_caret)
  }

  /// True when the focused element takes text from an input method.
  pub fn wants_ime(&self) -> bool {
    self
      .focused_element()
      .is_some_and(|e| e.on_ime.is_some())
  }

  /// Where the focused element's caret is, in logical pixels.
  pub fn caret_rect(&self) -> Option<Rect> {
    self
      .layout
      .caret_rect(self.focus.as_ref()?, self.measure.as_ref())
  }

  /// Passes input method text to the focused element. True when it took
  /// it.
  pub fn ime(
    &mut self,
    event: ImeEvent,
  ) -> bool {
    self.wake_caret();
    match self
      .focused_element()
      .and_then(|e| e.on_ime.as_ref())
    {
      Some(on_ime) => {
        on_ime.call(event);
        true
      },
      None => false,
    }
  }

  /// Passes the pointer to the captured element, if there is one.
  fn send_pointer(
    &self,
    kind: PointerKind,
    modifiers: Modifiers,
  ) {
    let Some((key, clicks, button)) = &self.captured else {
      return;
    };
    let Some(handler) = self
      .layout
      .element(key)
      .and_then(|e| e.on_pointer.as_ref())
    else {
      return;
    };
    let Some(mut event) = self.pointer_event(key, kind, modifiers) else {
      return;
    };
    event.button = *button;
    event.clicks = *clicks;
    handler.handle(&event);
  }

  /// The pointer as element `key` sees it; `None` when it is outside the
  /// window or the element is not laid out.
  fn pointer_event(
    &self,
    key: &BoxKey,
    kind: PointerKind,
    modifiers: Modifiers,
  ) -> Option<PointerEvent> {
    let rect = self.layout.rect_of(key)?;
    let (x, y) = self.pointer;
    if x.is_nan() || y.is_nan() {
      return None;
    }
    let mut event = PointerEvent::new(kind, x - rect.x, y - rect.y);
    event.window_x = x;
    event.window_y = y;
    event.text_at = self
      .layout
      .text_at(key, x, y, self.measure.as_ref());
    event.modifiers = modifiers;
    Some(event)
  }

  /// Tells the element that follows the pointer where it is, while no
  /// button is held and nothing is dragged. With `moved` false, as after
  /// layout or a release, only when that is another element, or another
  /// place in it, than it was last told.
  fn follow_pointer(
    &mut self,
    moved: bool,
  ) {
    if !self.held.is_empty()
      || self.drag_cursor.is_some()
      || self.files_over.borrow().is_some()
    {
      return;
    }
    let (x, y) = self.pointer;
    let target = if x.is_nan() || y.is_nan() {
      None
    } else {
      self.layout.pointer_move_target_at(x, y)
    };
    let Some((key, rect)) =
      target.and_then(|k| self.layout.rect_of(&k).map(|r| (k, r)))
    else {
      self.followed = None;
      return;
    };
    let now = Some((key, (x - rect.x, y - rect.y)));
    if !moved && now == self.followed {
      return;
    }
    self.followed = now;
    let Some((key, _)) = &self.followed else {
      return;
    };
    let handler = self
      .layout
      .element(key)
      .and_then(|e| e.on_pointer_move.clone());
    if let Some(handler) = handler
      && let Some(mut event) =
        self.pointer_event(key, PointerKind::Move, self.modifiers)
    {
      event.clicks = 0;
      handler.handle(&event);
    }
  }

  /// The pointer moved to where [`Session::set_pointer`] last put it. True
  /// when a scrollbar changed, so the window must be drawn again.
  pub fn pointer_moved(
    &mut self,
    modifiers: Modifiers,
  ) -> bool {
    self.modifiers = modifiers;
    self.send_pointer(PointerKind::Move, modifiers);
    self.update_hover();
    // Systems also send moves to where the pointer already is, as when a
    // window opens under it.
    let moved = self.pointer != self.moved_to;
    self.moved_to = self.pointer;
    self.update_entered(moved);
    self.update_pressed();
    self.follow_pointer(true);
    let (x, y) = self.pointer;
    let hot = match &self.bar_drag {
      Some((key, axis, _)) => Some((key.clone(), *axis)),
      None if x.is_nan() => None,
      None => self
        .layout
        .scrollbar_at(x, y)
        .map(|b| (b.key, b.axis)),
    };
    let changed = hot != self.bar_hot;
    self.bar_hot = hot;
    self.steer_bars();
    let dragged = self.drag_scrollbar();
    self.refresh_cursor();
    dragged || changed
  }

  /// The pointer left the window. True when a scrollbar stopped being
  /// under it, so the window must be drawn again.
  pub fn pointer_left(&mut self) -> bool {
    self.pointer = (f32::NAN, f32::NAN);
    self.followed = None;
    self.moved_to = self.pointer;
    self.update_hover();
    self.update_entered(false);
    self.update_pressed();
    self.refresh_cursor();
    let left = self.bar_drag.is_none() && self.bar_hot.take().is_some();
    self.steer_bars();
    left
  }

  /// A button was let go. A click happens when the pointer is released
  /// over the handler it was pressed on.
  pub fn release(
    &mut self,
    modifiers: Modifiers,
    button: PointerButton,
  ) {
    self.modifiers = modifiers;
    self.held.retain(|b| *b != button);
    self.release_inner(modifiers, button);
    self.update_pressed();
    self.follow_pointer(false);
    self.refresh_cursor();
  }

  fn release_inner(
    &mut self,
    modifiers: Modifiers,
    button: PointerButton,
  ) {
    if button == PointerButton::Primary && self.bar_drag.take().is_some() {
      self.steer_bars();
      return;
    }
    if self
      .captured
      .as_ref()
      .is_some_and(|c| c.2 == button)
    {
      self.send_pointer(PointerKind::Up, modifiers);
      self.captured = None;
    }
    if button != PointerButton::Primary {
      return;
    }
    let Some(pressed) = self.pressed.take() else {
      return;
    };
    if self
      .layout
      .press_target_at(self.pointer.0, self.pointer.1)
      .as_ref()
      == Some(&pressed)
      && let Some(on_press) = self
        .layout
        .element(&pressed)
        .and_then(|e| e.on_press.clone())
    {
      on_press.call(());
    }
  }

  /// Offers a key to the window: Tab and Shift+Tab move focus, and other
  /// keys go to the focused element and its parents. Returns whether the
  /// window used the key.
  pub fn key(
    &mut self,
    event: &KeyEvent,
  ) -> bool {
    self.wake_caret();
    self.set_modifiers(event.modifiers);
    let m = event.modifiers;
    let focused = self.focused_element().cloned();
    let is_line_key = |e: &KeyEvent| {
      [
        NamedKey::ArrowUp,
        NamedKey::ArrowDown,
        NamedKey::Home,
        NamedKey::End,
      ]
      .iter()
      .any(|k| e.is(*k))
    };
    // Up and Down keep to where the caret went across before (M26).
    if !(event.is(NamedKey::ArrowUp) || event.is(NamedKey::ArrowDown)) {
      self.line_goal = None;
    }
    // Text that moves its caret by laid-out lines (M26).
    if !m.control
      && !m.alt
      && !m.meta
      && is_line_key(event)
      && let Some(e) = focused.as_ref().filter(|e| e.line_keys)
      && let (Some(cursor), Some(on_access), Some(focus)) =
        (e.text_cursor, e.on_access.clone(), self.focus.clone())
    {
      let how = if event.is(NamedKey::ArrowUp) {
        LineMove::Up
      } else if event.is(NamedKey::ArrowDown) {
        LineMove::Down
      } else if event.is(NamedKey::Home) {
        LineMove::Home
      } else {
        LineMove::End
      };
      let goal = self.line_goal;
      if let Some((to, x)) = self.layout.caret_move(
        &focus,
        cursor.caret,
        how,
        goal,
        self.measure.as_ref(),
      ) {
        if matches!(how, LineMove::Up | LineMove::Down) {
          self.line_goal = Some(x);
        }
        let anchor = if m.shift { cursor.anchor } else { to };
        on_access.call(AccessAction::SetSelection { anchor, caret: to });
        return true;
      }
    }
    // An element that takes Tab gets it first (M26).
    if event.is(NamedKey::Tab)
      && focused.as_ref().is_some_and(|e| e.takes_tab)
      && self
        .layout
        .dispatch_key(self.focus.as_ref(), event)
    {
      return true;
    }
    if event.is(NamedKey::Tab) && !m.control && !m.alt && !m.meta {
      let next = self
        .layout
        .focus_next(self.focus.as_ref(), m.shift);
      self.set_focus(next);
      self.focus_visible = true;
      return true;
    }
    // The Menu key and Shift+F10 open a context menu below the focused
    // element (M15).
    let menu_key = event.is(NamedKey::ContextMenu)
      || (event.is(NamedKey::F10) && m.shift && !m.control && !m.alt);
    if menu_key
      && let Some(focus) = self.focus.clone()
      && let Some(key) = self.layout.context_menu_target_for(&focus)
      && let Some(on_menu) = self
        .layout
        .element(&key)
        .and_then(|e| e.on_context_menu.clone())
    {
      let r = self.layout.rect_of(&focus).unwrap_or_default();
      on_menu.call((r.x, r.y + r.height).into());
      return true;
    }
    self
      .layout
      .dispatch_key(self.focus.as_ref(), event)
  }

  /// The focus ring to draw: just outside the focused element, when focus
  /// came from the keyboard. Its outer rectangle and corners, as shown.
  pub fn focus_ring(&self) -> Option<(Rect, dovetail_core::Corners)> {
    if !self.focus_visible {
      return None;
    }
    let (r, radius) = self.layout.focus_ring(self.focus.as_ref()?)?;
    let out = self.style.focus_ring_gap + self.style.focus_ring_width;
    Some((
      Rect::new(
        r.x - out,
        r.y - out,
        r.width + 2.0 * out,
        r.height + 2.0 * out,
      ),
      dovetail_core::Corners {
        top_left: radius.top_left + out,
        top_right: radius.top_right + out,
        bottom_right: radius.bottom_right + out,
        bottom_left: radius.bottom_left + out,
      },
    ))
  }

  /// After layout: tells elements with a size handler their new size.
  fn report_sizes(&mut self) {
    let mut calls = Vec::new();
    let mut seen = HashMap::new();
    for b in self.layout.boxes() {
      if let Content::Element(e) = &b.content
        && let Some(on_size) = &e.on_size
      {
        let size = (b.rect.width, b.rect.height);
        if self.sizes.get(&b.key) != Some(&size) {
          calls.push((on_size.clone(), size));
        }
        seen.insert(b.key.clone(), size);
      }
    }
    self.sizes = seen;
    for (on_size, size) in calls {
      on_size.call(size.into());
    }
  }

  /// After layout: tells scrolling elements with a scroll handler where
  /// they are scrolled to and how much can be seen, when it changes (M16).
  fn report_scrolls(&mut self) {
    let mut calls = Vec::new();
    let mut seen = HashMap::new();
    for b in self.layout.boxes() {
      if let Content::Element(e) = &b.content
        && let Some(on_scroll) = &e.on_scroll
        && let Some(view) = self.layout.viewport(&b.key)
      {
        if self.viewports.get(&b.key) != Some(&view) {
          calls.push((on_scroll.clone(), view));
        }
        seen.insert(b.key.clone(), view);
      }
    }
    self.viewports = seen;
    for (on_scroll, view) in calls {
      on_scroll.call(view);
    }
  }

  /// After layout: carries out a request to move focus, if this window
  /// shows its target. True when focus moved here.
  fn take_focus_request(&mut self) -> bool {
    let Some(target) = dovetail_core::host::pending_focus() else {
      return false;
    };
    if !self.layout.has_focus_target(target) {
      return false;
    }
    dovetail_core::host::focus_done(target);
    match self.layout.focus_for(target) {
      Some(key) => {
        self.set_focus(Some(key));
        self.focus_visible = true;
        true
      },
      None => false,
    }
  }

  /// After layout: reads the title and close guard that the window's
  /// elements ask for. Returns the new title, when it changed.
  fn read_lifecycle(&mut self) -> Option<String> {
    let mut title = None;
    let mut guard = None;
    for b in self.layout.boxes() {
      if let Content::Element(e) = &b.content {
        if title.is_none() {
          title = e.window_title.clone();
        }
        if guard.is_none() {
          guard = e.close_guard.clone();
        }
      }
    }
    self.guard = guard;
    let title = title.filter(|t| *t != self.title)?;
    self.title = title.clone();
    Some(title)
  }

  /// After layout: the window style the outermost theme asks for, when it
  /// changed.
  fn read_style(&mut self) -> Option<WindowStyle> {
    let style = self
      .layout
      .boxes()
      .iter()
      .find_map(|b| match &b.content {
        Content::Element(e) => e.window_style,
        _ => None,
      })
      .unwrap_or_default();
    (style != self.style).then(|| {
      self.style = style;
      style
    })
  }
}
