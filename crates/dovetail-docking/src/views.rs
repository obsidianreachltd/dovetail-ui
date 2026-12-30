//! The dock on screen: [`Dock`] holds the state, [`DockArea`] shows the
//! main window's panels, and each floating stack gets a window of its own,
//! a [`Window`](dovetail::Window) that the dock area shows (M19).

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::rc::Rc;

use dovetail::{
  AccessAction, Align, Animate, Callback, Color, CursorIcon, DragData, DragEnd,
  DragMove, DropEvent, DropHandler, DropKind, Edges, Element, ElementKind,
  FocusTarget, KeyCode, KeyEvent, KeyHandler, Layer, Length, NamedKey,
  PointerButton, PointerHandler, PointerKind, Role, SavedWindow, Signal, Style,
  ValueRange, View, Window, WindowLimits, WindowPlace, WindowProps,
  WindowState, create_signal, start_drag_watched, use_animated, use_state,
};
use dovetail_controls::TabStrip;
use dovetail_image::icons;
use dovetail_locale::tr;
use dovetail_macros::{component, ui};
use dovetail_theme::theme;

use crate::model::{
  Axis, DockLayout, FloatingId, Node, Place, Side, Split, StackAt,
};
use crate::text::{LayoutReadError, PanelId};
use dovetail::{KeepFileError, Point, Size};
use std::sync::Arc;

// Colours from the nearest theme (M14), named for what they are here.
/// Tab bars.
fn bar_colour() -> Color {
  theme().tab_look().bar
}
/// The chosen tab, on the panel's own fill (M35).
fn shown_tab() -> Color {
  theme().dock_look().panel
}
/// A tab under the pointer, or a highlighted menu item (M32, M35): the
/// theme's hover layer over the tab bar.
fn hover_tab() -> Color {
  let t = theme();
  t.state_layer(bar_colour(), ink(), dovetail_theme::Interaction::Hover)
}
/// The text of tabs that are not chosen: quieter than the chosen one's.
fn quiet_ink() -> Color {
  theme().colors.on_surface_variant
}
/// Where a dragged panel will go.
fn preview_colour() -> Color {
  Color { a: 0.28, ..theme().colors.primary }
}
/// Markers and lit drop zones.
fn accent() -> Color {
  theme().colors.primary
}
/// Panel text.
fn ink() -> Color {
  theme().colors.on_surface
}
/// How thick splitters and the dock's edges are, in logical pixels: the
/// gap between panels (M35).
fn splitter() -> f32 {
  theme().dock_look().gap
}
/// How thick the accent line on the focused panel's chosen tab is.
const TAB_LINE: f32 = 2.0;
/// The least a part of a split shrinks to, in logical pixels.
const MIN_PART: f32 = 48.0;
/// How far an arrow key moves a splitter, in logical pixels (M32).
const KEY_STEP: f32 = 16.0;
/// How far a tab moves with the button held before it is dragged.
const DRAG_START: f32 = 6.0;
/// A new floating window's size, when nothing better is known.
const FLOAT_SIZE: (f32, f32) = (360.0, 300.0);
/// Where a torn-off tab's window is held, from its drawing area's top-left
/// corner: over its tab (M32).
const TORN_GRIP: (f32, f32) = (40.0, 16.0);

/// A panel the dock can show: its id, used in the saved layout, the title
/// on its tab, and whether the user can close it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelInfo {
  /// Names the panel in the layout.
  pub id: PanelId,
  /// Shown on its tab.
  pub title: String,
  /// The user can close it from its tab. See [`PanelInfo::closable`].
  pub closable: bool,
}

impl PanelInfo {
  /// A panel called `id`, with the title `title`. Use [`PanelId::new`]
  /// and the fields for an id that is not known when the program is
  /// written.
  ///
  /// # Panics
  ///
  /// When `id` cannot be a [`PanelId`]: it is empty or `-`, has spaces, or
  /// starts with `home=`.
  #[track_caller]
  pub fn new(
    id: &str,
    title: impl Into<String>,
  ) -> PanelInfo {
    let id = PanelId::new(id).unwrap_or_else(|e| panic!("{e}"));
    PanelInfo { id, title: title.into(), closable: false }
  }

  /// Sets whether the user can close the panel from its tab: with the
  /// tab's close button, a middle click, or Close in its menu. A new
  /// `PanelInfo` is not closable, which suits tool panels; one that shows
  /// a document usually is.
  ///
  /// The dock does not take the panel out itself: it tells the handler
  /// given to [`Dock::on_close_panel`]. Without one, nothing on the tab
  /// offers to close it.
  pub fn closable(
    mut self,
    closable: bool,
  ) -> PanelInfo {
    self.closable = closable;
    self
  }
}

/// What a dragged tab carries. Other drop targets in the application can
/// take it too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraggedPanel(pub String);

/// What a drop would do, shown while a tab is dragged.
#[derive(Clone, Debug, PartialEq)]
enum Preview {
  /// Over a stack's content: into it (`None`) or beside it.
  Zone(StackAt, Option<Side>),
  /// Into a stack's tab bar, before this tab.
  Tab(StackAt, usize),
  /// Along an edge of the dock.
  Edge(Side),
}

/// A floating window that follows the pointer while a tab is dragged
/// (M32).
#[derive(Clone, Debug)]
struct Torn {
  /// Its stack.
  id: FloatingId,
  /// Where the pointer holds it, in its drawing area.
  grip: Point,
  /// The layout before the tab tore off, which Escape puts back. `None`
  /// when a floating window's only tab moves the window.
  from: Option<DockLayout>,
}

/// What the views show.
struct Shown {
  layout: DockLayout,
  /// The preview, and the drop target that showed it.
  preview: Option<(String, Preview)>,
  /// The window that follows a dragged tab, while one does (M32).
  torn: Option<Torn>,
  panels: Rc<[PanelInfo]>,
  content: Rc<dyn Fn(&str) -> View>,
  /// Told which panel the user wants to close.
  on_close_panel: Option<Callback<String>>,
}

/// What the views do not show, so changing it builds nothing again.
#[derive(Default)]
struct Quiet {
  /// Where floating windows are now.
  places: HashMap<FloatingId, WindowPlace>,
  /// The file the layout is kept in, and what it holds.
  file: Option<(PathBuf, String)>,
  /// Why the file could not be written the last time.
  write_error: Option<Arc<std::io::Error>>,
  /// A panel in the stack that holds focus, which names the stack: its
  /// path changes when others go.
  focused: Option<String>,
}

/// The docking state: the layout, the panels, and what they show. Make it
/// once, while a component builds. Here the layout is kept in a file, so
/// the panel shown is the same at the next start:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use std::path::PathBuf;
///
/// use dovetail::{Role, View, use_state};
/// use dovetail_docking::{
///   Dock, DockArea, DockLayout, Node, PanelInfo, TabStack,
/// };
/// use dovetail_macros::{component, ui};
/// use dovetail_testing::{TestUi, role};
///
/// fn layout_file() -> PathBuf {
///   std::env::temp_dir().join(format!("dock-{}.txt", std::process::id()))
/// }
///
/// #[component]
/// fn Editor() -> View {
///   let dock = use_state(|| {
///     let panels = vec![
///       PanelInfo::new("board", "Board"),
///       PanelInfo::new("console", "Console"),
///     ];
///     let stack = TabStack::of(&["board", "console"]);
///     let dock = Dock::new(panels, DockLayout::new(Node::Tabs(stack)), |id| {
///       View::text(format!("{id} content"))
///     });
///     // A missing file is not an error; a damaged one is left alone.
///     let _ = dock.keep_in_file(layout_file());
///     dock
///   })
///   .get();
///   ui! { DockArea { dock: dock } }
/// }
///
/// let mut ui = TestUi::new(ui! { Editor {} });
/// ui.click(role(Role::Tab).label("Console"));
/// let saved = std::fs::read_to_string(layout_file()).unwrap();
/// let layout = DockLayout::from_text(&saved).unwrap();
/// assert_eq!(layout.stacks()[0].1.active_panel(), "console");
/// # std::fs::remove_file(layout_file()).unwrap();
/// ```
///
/// A panel's content is built again whenever it moves to another stack or
/// window, so keep its state outside it, in the application's signals.
/// The timers and tasks its components started end then too (D0046), so
/// start work that must go on from the application's own components, such
/// as through a command, or with `with_owner`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Dock {
  shown: Signal<Shown>,
  quiet: Signal<Quiet>,
}

impl fmt::Debug for Dock {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str("Dock")
  }
}

/// Where focus goes for a panel's content.
fn panel_target(panel: &str) -> FocusTarget {
  FocusTarget::named(&format!("dovetail-dock-panel:{panel}"))
}

/// Where focus goes for a panel's tab.
fn tab_target(panel: &str) -> FocusTarget {
  FocusTarget::named(&format!("dovetail-dock-tab:{panel}"))
}

/// The id a drop target uses for the previews it shows.
fn owner(
  kind: &str,
  at: &StackAt,
) -> String {
  format!("{kind}:{at:?}")
}

impl Dock {
  /// A dock with these panels, laid out as `layout`. `content` builds a
  /// panel's content from its id. Panels in `layout` that are not in
  /// `panels` are left out, and panels missing from it are added.
  ///
  /// # Panics
  ///
  /// If no component is building.
  pub fn new(
    panels: Vec<PanelInfo>,
    mut layout: DockLayout,
    content: impl Fn(&str) -> View + 'static,
  ) -> Dock {
    let known: Vec<&str> = panels.iter().map(|p| p.id.as_str()).collect();
    layout.keep_known(&known);
    let dock = Dock {
      shown: create_signal(Shown {
        layout,
        preview: None,
        torn: None,
        panels: panels.into(),
        content: Rc::new(content),
        on_close_panel: None,
      }),
      quiet: create_signal(Quiet::default()),
    };
    dock.sync_windows();
    dock
  }

  /// Reads the layout kept in `path`, if the file is there and can be
  /// read, and from then on writes the layout there whenever it changes.
  /// A file that cannot be read is left as it is until the layout next
  /// changes, and the error is returned.
  ///
  /// # Errors
  ///
  /// [`KeepFileError::Io`] when the file is there but cannot be read, and
  /// [`KeepFileError::Format`] when it is not a layout that can be read. A
  /// file that is missing is not an error.
  pub fn keep_in_file(
    self,
    path: impl Into<PathBuf>,
  ) -> Result<(), KeepFileError<LayoutReadError>> {
    let path = path.into();
    let mut result = Ok(());
    let mut written = String::new();
    match std::fs::read_to_string(&path) {
      Ok(text) => match DockLayout::from_text(&text) {
        Ok(layout) => {
          written = text;
          self.set_layout(layout);
        },
        Err(e) => result = Err(KeepFileError::Format(e)),
      },
      Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
      Err(e) => result = Err(KeepFileError::Io(Arc::new(e))),
    }
    self
      .quiet
      .update(|q| q.file = Some((path, written)));
    self.save();
    result
  }

  /// The layout now, with floating windows where they are.
  pub fn layout(self) -> DockLayout {
    let mut layout = self.shown.map(|s| s.layout.clone());
    self.quiet.map(|q| {
      for (id, place) in &q.places {
        layout.set_place(*id, *place);
      }
    });
    layout
  }

  /// Replaces the layout. Unknown panels are left out, and missing ones
  /// added.
  pub fn set_layout(
    self,
    layout: DockLayout,
  ) {
    self.change(|l| *l = layout);
  }

  /// The title of `panel`, or its id if it is not known.
  pub fn title(
    self,
    panel: &str,
  ) -> String {
    self.shown.map(|s| {
      s.panels
        .iter()
        .find(|p| p.id == panel)
        .map_or_else(|| panel.to_string(), |p| p.title.clone())
    })
  }

  /// True when the dock has a panel called `panel`.
  fn has_panel(
    self,
    panel: &str,
  ) -> bool {
    self
      .shown
      .map(|s| s.panels.iter().any(|p| p.id == panel))
  }

  /// Adds `panel` at `place` and shows it, as when the user opens
  /// something. `content` from [`Dock::new`] builds it from its id. False,
  /// changing nothing, when the dock already has a panel with that id: use
  /// [`Dock::focus_panel`] to go to it.
  ///
  /// A `place` that names a stack which is not there puts it in the first
  /// docked stack. Focus stays where it is.
  ///
  /// A saved layout keeps the places only of panels the dock has when the
  /// layout is read. To bring back panels that were open in the last run,
  /// give them to [`Dock::new`], or add them, before
  /// [`Dock::keep_in_file`] or [`Dock::set_layout`].
  ///
  /// ```
  /// use dovetail_docking::{
  ///   Dock, DockLayout, Node, PanelInfo, Place, TabStack,
  /// };
  ///
  /// # use dovetail::View;
  /// # extern crate dovetail_core as dovetail;
  /// # fn open_and_close(dock: Dock) {
  /// // As a tab after the others in the board's stack.
  /// let (stack, _) = dock.layout().find("board").unwrap();
  /// let place = Place::Tabs { stack, index: usize::MAX };
  /// assert!(dock.add_panel(PanelInfo::new("sheet-2", "Sheet 2"), place));
  /// assert_eq!(dock.layout().panels(), ["board", "sheet-2"]);
  ///
  /// assert!(dock.remove_panel("sheet-2"));
  /// assert_eq!(dock.layout().panels(), ["board"]);
  /// # }
  /// # #[dovetail_macros::component]
  /// # fn App() -> View {
  /// #   let dock = dovetail::use_state(|| {
  /// #     let layout = DockLayout::new(Node::Tabs(TabStack::one("board")));
  /// #     let panels = vec![PanelInfo::new("board", "Board")];
  /// #     let dock =
  /// #       Dock::new(panels, layout, |id| View::text(id.to_string()));
  /// #     open_and_close(dock);
  /// #     dock
  /// #   });
  /// #   assert_eq!(dock.get().layout().panels(), ["board"]);
  /// #   View::Empty
  /// # }
  /// # dovetail_testing::TestUi::new(dovetail_macros::ui! { App {} });
  /// ```
  pub fn add_panel(
    self,
    panel: PanelInfo,
    place: Place,
  ) -> bool {
    let id = panel.id.as_str().to_owned();
    if self.has_panel(&id) {
      return false;
    }
    self
      .shown
      .update(|s| s.panels = s.panels.iter().cloned().chain([panel]).collect());
    self.change(|l| {
      l.move_panel(&id, place);
      if l.find(&id).is_none() {
        let mut known = l.panels();
        known.push(id.clone());
        let known: Vec<&str> = known.iter().map(String::as_str).collect();
        l.keep_known(&known);
        l.activate(&id);
      }
    });
    true
  }

  /// Takes `panel` out of the dock, as when the user closes it. A stack it
  /// leaves empty goes, with its window if it floats. False when the dock
  /// has no such panel.
  ///
  /// When focus was in it, focus goes to the panel shown in its place, or
  /// to the nearest stack's when its own stack went.
  pub fn remove_panel(
    self,
    panel: &str,
  ) -> bool {
    if !self.has_panel(panel) {
      return false;
    }
    let before = self.shown.map(|s| s.layout.stacks());
    let index = before
      .iter()
      .position(|(_, t)| t.panels.iter().any(|p| p == panel))
      .unwrap_or(0);
    let holds =
      |stack: &crate::TabStack, p: &str| stack.panels.iter().any(|q| q == p);
    let focused = self.quiet.map(|q| q.focused.clone());
    let stack = before.get(index).map(|(_, t)| t);
    let had_focus = stack.is_some_and(|t| {
      t.active_panel() == panel
        && focused.as_deref().is_some_and(|f| holds(t, f))
    });
    let sibling =
      stack.and_then(|t| t.panels.iter().find(|p| *p != panel).cloned());

    self.shown.update(|s| {
      s.panels = s
        .panels
        .iter()
        .filter(|p| p.id != panel)
        .cloned()
        .collect();
    });
    self.change(|l| {
      l.remove(panel);
    });
    // Its window may have been following the pointer.
    self.shown.update(|s| {
      let floating = &s.layout.floating;
      if let Some(torn) = &s.torn
        && !floating.iter().any(|f| f.id == torn.id)
      {
        s.torn = None;
      }
    });

    if focused.as_deref() == Some(panel) {
      self.quiet.update(|q| q.focused = sibling.clone());
    }
    if had_focus {
      let after = self.shown.map(|s| s.layout.stacks());
      let next = after
        .iter()
        .find(|(_, t)| sibling.as_deref().is_some_and(|s| holds(t, s)))
        .or_else(|| after.get(index.min(after.len().saturating_sub(1))));
      if let Some((_, t)) = next {
        panel_target(t.active_panel()).focus();
      }
    }
    true
  }

  /// Sets what is told, with its id, that the user wants to close a
  /// [`closable`](PanelInfo::closable) panel, in the main window or a
  /// floating one. The panel stays until the application calls
  /// [`Dock::remove_panel`], so it can ask about unsaved work first, or
  /// refuse.
  ///
  /// Call it once, where the dock is made. The handler belongs to the
  /// component building then, and replaces any set before it.
  ///
  /// Closing a floating window is not closing its panels: they go back to
  /// the main window, closable or not.
  ///
  /// ```
  /// # extern crate dovetail_core as dovetail;
  /// use dovetail::{Role, View, use_state};
  /// use dovetail_docking::{
  ///   Dock, DockArea, DockLayout, Node, PanelInfo, TabStack,
  /// };
  /// use dovetail_macros::{component, ui};
  /// use dovetail_testing::{TestUi, role};
  ///
  /// #[component]
  /// fn Editor() -> View {
  ///   let dock = use_state(|| {
  ///     let panels = vec![
  ///       PanelInfo::new("board", "Board"),
  ///       PanelInfo::new("sheet-2", "Sheet 2").closable(true),
  ///     ];
  ///     let stack = TabStack::of(&["board", "sheet-2"]);
  ///     let dock = Dock::new(panels, DockLayout::new(Node::Tabs(stack)), |id| {
  ///       View::text(format!("{id} content"))
  ///     });
  ///     // Nothing here is unsaved, so it closes at once.
  ///     dock.on_close_panel(move |id| {
  ///       dock.remove_panel(id);
  ///     });
  ///     dock
  ///   })
  ///   .get();
  ///   ui! { DockArea { dock: dock } }
  /// }
  ///
  /// let mut ui = TestUi::new(ui! { Editor {} });
  /// ui.click(role(Role::Button).label("Close Sheet 2"));
  /// assert!(!ui.has(role(Role::Tab).label("Sheet 2")));
  /// assert!(ui.has(role(Role::Tab).label("Board")));
  /// ```
  pub fn on_close_panel(
    self,
    handler: impl Fn(&str) + 'static,
  ) {
    let handler = Callback::new(move |panel: String| handler(&panel));
    self
      .shown
      .update(|s| s.on_close_panel = Some(handler));
  }

  /// True when the user can close `panel` from its tab.
  fn can_close(
    self,
    panel: &str,
  ) -> bool {
    self.shown.map(|s| {
      s.on_close_panel.is_some()
        && s
          .panels
          .iter()
          .any(|p| p.id == panel && p.closable)
    })
  }

  /// The user wants to close `panel`: tells the application, which takes
  /// it out if it agrees.
  fn ask_to_close(
    self,
    panel: &str,
  ) {
    if !self.can_close(panel) {
      return;
    }
    // Taken out first: the handler changes the dock.
    let handler = self.shown.map(|s| s.on_close_panel.clone());
    if let Some(handler) = handler {
      handler.call(panel.to_owned());
    }
  }

  /// Focus came into the stack that shows `active`, or left it.
  fn focus_within(
    self,
    active: &str,
    within: bool,
  ) {
    let layout = self.shown.map(|s| s.layout.clone());
    self.quiet.update(|q| {
      if within {
        q.focused = Some(active.to_owned());
      } else if let Some(f) = &q.focused
        && layout.find(f).map(|(at, _)| at)
          == layout.find(active).map(|(at, _)| at)
      {
        // Another stack may have said it has focus first.
        q.focused = None;
      }
    });
  }

  /// Moves `panel` to `place`. A panel the dock does not have is ignored:
  /// add it with [`Dock::add_panel`].
  pub fn move_panel(
    self,
    panel: &str,
    place: Place,
  ) {
    if !self.has_panel(panel) {
      return;
    }
    self.change(|l| l.move_panel(panel, place));
  }

  /// Shows `panel` in its stack.
  pub fn activate(
    self,
    panel: &str,
  ) {
    self.change(|l| l.activate(panel));
  }

  /// Puts floating stack `id`'s panels back in the main window.
  pub fn dock_floating(
    self,
    id: FloatingId,
  ) {
    self.change(|l| l.dock_floating(id));
  }

  /// Sets the shares of the split at `path`.
  pub fn set_shares(
    self,
    path: &[usize],
    shares: &[f32],
  ) {
    self.change(|l| l.set_shares(path, shares));
  }

  /// Moves keyboard focus into `panel`'s content, showing it first.
  pub fn focus_panel(
    self,
    panel: &str,
  ) {
    self.activate(panel);
    panel_target(panel).focus();
  }

  /// Moves focus to the next panel shown after the one holding `from`, in
  /// the order of [`DockLayout::stacks`], or to the first with no `from`.
  /// `back` goes the other way. This is what F6 and Shift+F6 do.
  pub fn focus_next_panel(
    self,
    from: Option<&str>,
    back: bool,
  ) {
    let stacks = self.shown.map(|s| s.layout.stacks());
    if stacks.is_empty() {
      return;
    }
    let at = from.and_then(|f| {
      stacks
        .iter()
        .position(|(_, t)| t.panels.iter().any(|p| p == f))
    });
    let n = stacks.len();
    let next = match (at, back) {
      (None, false) => 0,
      (None, true) => n - 1,
      (Some(i), false) => (i + 1) % n,
      (Some(i), true) => (i + n - 1) % n,
    };
    panel_target(stacks[next].1.active_panel()).focus();
  }

  /// The tab after (or before, with `back`) `panel` in its stack, going
  /// round at the end.
  fn neighbour_tab(
    self,
    panel: &str,
    back: bool,
  ) -> Option<String> {
    let layout = self.shown.map(|s| s.layout.clone());
    let (at, i) = layout.find(panel)?;
    let t = layout.tabs(&at)?;
    let n = t.panels.len();
    let j = if back { (i + n - 1) % n } else { (i + 1) % n };
    Some(t.panels[j].clone())
  }

  /// Changes the layout, then opens and closes floating windows to match
  /// it, and saves it.
  fn change(
    self,
    f: impl FnOnce(&mut DockLayout),
  ) {
    let places = self.quiet.map(|q| q.places.clone());
    self.shown.update(|s| {
      for (id, place) in places {
        s.layout.set_place(id, place);
      }
      f(&mut s.layout);
      let known: Vec<PanelId> = s.panels.iter().map(|p| p.id.clone()).collect();
      let known: Vec<&str> = known.iter().map(PanelId::as_str).collect();
      s.layout.keep_known(&known);
      s.preview = None;
    });
    self.sync_windows();
    self.save();
  }

  /// A floating window moved or changed size.
  fn set_place(
    self,
    id: FloatingId,
    place: WindowPlace,
  ) {
    self.quiet.update(|q| {
      q.places.insert(id, place);
    });
    // A window that follows the pointer is saved where it is let go.
    if !self.torn() {
      self.save();
    }
  }

  /// True while a window follows a dragged tab (M32).
  fn torn(self) -> bool {
    self.shown.map(|s| s.torn.is_some())
  }

  /// Writes the layout to its file, if it has one and the text changed.
  fn save(self) {
    let Some((path, written)) = self.quiet.map(|q| q.file.clone()) else {
      return;
    };
    let text = self.layout().to_text();
    if text == written {
      return;
    }
    if let Some(dir) = path.parent() {
      let _ = std::fs::create_dir_all(dir);
    }
    match dovetail::write_whole(&path, text.as_bytes()) {
      Ok(()) => self.quiet.update(|q| {
        q.file = Some((path, text));
        q.write_error = None;
      }),
      Err(e) => self
        .quiet
        .update(|q| q.write_error = Some(Arc::new(e))),
    }
  }

  /// Why the file kept with [`keep_in_file`](Self::keep_in_file) could not
  /// be written the last time it was, if it could not. It is tried again
  /// when the layout next changes.
  pub fn write_error(self) -> Option<Arc<std::io::Error>> {
    self.quiet.map(|q| q.write_error.clone())
  }

  /// Forgets the places of floating stacks that are gone. Their windows
  /// are `Window`s the dock area shows, so they close by themselves (M19).
  fn sync_windows(self) {
    let floating = self.shown.map(|s| s.layout.floating.clone());
    self.quiet.update(|q| {
      q.places
        .retain(|id, _| floating.iter().any(|f| f.id == *id));
    });
  }

  /// A window for each floating stack, opened where the layout says,
  /// fitted onto the monitors there are (M19).
  fn floating_windows(self) -> View {
    let floating = self.shown.map(|s| s.layout.floating.clone());
    let monitors = dovetail::monitors();
    View::fragment(floating.into_iter().map(|f| {
      let id = f.id;
      let dock = self;
      let place = f
        .place
        .unwrap_or(WindowPlace { position: None, size: FLOAT_SIZE.into() });
      // The layout keeps logical pixels at the scale of the monitor the
      // window was on.
      let scale = place.position.and_then(|Point { x, y }| {
        monitors
          .iter()
          .find(|m| m.bounds.contains((x * m.scale, y * m.scale)))
          .map(|m| m.scale)
      });
      let saved = SavedWindow {
        position: place.position,
        size: place.size,
        scale: scale.unwrap_or(1.0),
        state: WindowState::Normal,
        monitor: None,
      };
      let (fitted, _) = saved.fit(&monitors, WindowLimits::default());
      let title = self.title(f.tabs.active_panel());
      let follows_drag = self.shown.map(|s| {
        s.torn
          .as_ref()
          .filter(|t| t.id == id)
          .map(|t| t.grip)
      });
      let window = View::component::<Window>(WindowProps {
        title,
        size: fitted.size,
        position: fitted.position,
        on_close: Some(Callback::new(move |()| dock.dock_floating(id))),
        on_place: Some(Callback::new(move |p| dock.set_place(id, p))),
        follows_drag,
        keep_in_front: true,
        children: vec![ui! { FloatingStack { dock: dock, id: id } }],
        ..WindowProps::default()
      });
      View::keyed(window, id.0)
    }))
  }

  /// Shows a preview for the drop target `owner`, if it is not shown yet.
  fn show_preview(
    self,
    owner: String,
    preview: Preview,
  ) {
    let new = Some((owner, preview));
    if self.shown.map(|s| s.preview != new) {
      self.shown.update(|s| s.preview = new);
    }
  }

  /// Hides the preview, if drop target `owner` showed it.
  fn hide_preview(
    self,
    owner: &str,
  ) {
    if self
      .shown
      .map(|s| s.preview.as_ref().is_some_and(|p| p.0 == owner))
    {
      self.shown.update(|s| s.preview = None);
    }
  }

  /// A drag of `panel`, from the stack at `from`, moved (M32). Once the
  /// pointer leaves the stack's tab bar, the panel tears off into a
  /// floating window that follows it. Where the system does not say where
  /// the pointer is on the screen, as on Wayland, nothing tears off: the
  /// panel floats when it is let go outside the window.
  fn drag_moved(
    self,
    panel: &str,
    from: &StackAt,
    moved: DragMove,
  ) {
    let Some(screen) = moved.screen else {
      return;
    };
    if self.torn() {
      return;
    }
    let own = format!(":{from:?}");
    let over_bar = self.shown.map(|s| {
      s.preview.as_ref().is_some_and(|(owner, _)| {
        owner.ends_with(&own)
          && (owner.starts_with("bar:") || owner.starts_with("tab"))
      })
    });
    if over_bar {
      return;
    }
    let before = self.layout();
    let grip = Point::new(TORN_GRIP.0, TORN_GRIP.1);
    let place = WindowPlace {
      position: Some(Point::new(screen.x - grip.x, screen.y - grip.y)),
      size: FLOAT_SIZE.into(),
    };
    self.move_panel(panel, Place::Float(Some(place)));
    if let Some((StackAt::Floating(id), _)) =
      self.shown.map(|s| s.layout.find(panel))
    {
      self.shown.update(|s| {
        s.torn = Some(Torn { id, grip, from: Some(before) });
      });
      dovetail::mark_drag_followed();
    }
  }

  /// A dragged tab was let go, or the drag given up.
  fn drag_ended(
    self,
    panel: &str,
    end: DragEnd,
  ) {
    let torn = self.shown.map(|s| s.torn.clone());
    if self
      .shown
      .map(|s| s.preview.is_some() || s.torn.is_some())
    {
      self.shown.update(|s| {
        s.preview = None;
        s.torn = None;
      });
    }
    match (end, torn) {
      // Escape puts the panel back where it was.
      (DragEnd::Cancelled, Some(Torn { from: Some(before), .. })) => {
        self.set_layout(before);
      },
      // Its window stays where it was let go. If it has not opened yet,
      // it opens there.
      (DragEnd::Outside { screen: Some((x, y)) }, Some(t)) => {
        let place = WindowPlace {
          position: Some(Point::new(x - t.grip.x, y - t.grip.y)),
          size: FLOAT_SIZE.into(),
        };
        let opened = self.quiet.map(|q| q.places.contains_key(&t.id));
        if !opened {
          self
            .shown
            .update(|s| s.layout.set_place(t.id, place));
        }
        self.save();
      },
      (_, Some(_)) => self.save(),
      (DragEnd::Outside { screen }, None) => {
        // The new window goes where the tab was let go, with the pointer
        // over its tab.
        let place = WindowPlace {
          position: screen
            .map(|(x, y)| Point::new(x - TORN_GRIP.0, y - TORN_GRIP.1)),
          size: FLOAT_SIZE.into(),
        };
        self.move_panel(panel, Place::Float(Some(place)));
      },
      _ => {},
    }
  }

  /// `place`, worked out in the layout `built`, in the layout now. A
  /// stack is found again by a panel in it other than `dragged`: its path
  /// changes when a stack before it goes, as when a tab tears off (M32).
  fn found_again(
    self,
    built: &DockLayout,
    dragged: &str,
    place: Place,
  ) -> Place {
    let now = |at: &StackAt| -> Option<StackAt> {
      let anchor = built
        .tabs(at)?
        .panels()
        .iter()
        .find(|p| p.as_str() != dragged)?
        .clone();
      self
        .shown
        .map(|s| s.layout.find(&anchor))
        .map(|(at, _)| at)
    };
    match place {
      Place::Tabs { stack, index } => match now(&stack) {
        Some(stack) => Place::Tabs { stack, index },
        None => Place::Tabs { stack, index },
      },
      Place::Beside { stack, side } => {
        match now(&StackAt::Docked(stack.clone())) {
          Some(StackAt::Docked(path)) => Place::Beside { stack: path, side },
          _ => Place::Beside { stack, side },
        }
      },
      other => other,
    }
  }

  /// Floats `panel` in a window of its own, or puts its floating stack
  /// back in the main window, as its tab's menu does (M32).
  fn float_or_dock(
    self,
    panel: &str,
  ) {
    match self.shown.map(|s| s.layout.find(panel)) {
      Some((StackAt::Floating(id), _)) => self.dock_floating(id),
      Some((StackAt::Docked(_), _)) => {
        self.move_panel(panel, Place::Float(None));
      },
      None => {},
    }
  }

  /// A drop handler for a target that moves the dragged panel to `place`,
  /// showing `preview` while it is over it. `at` works out both from the
  /// event; `None` declines.
  fn drop_handler(
    self,
    owner: String,
    at: impl Fn(&DropEvent) -> Option<(Preview, Place)> + 'static,
  ) -> DropHandler {
    // The layout the target was built from: the place is found again from
    // it when the drop comes, as a tab torn off since may have moved the
    // stacks (M32).
    let built = self.shown.map(|s| s.layout.clone());
    DropHandler::new(move |e| {
      let Some(DraggedPanel(panel)) = e.data.get::<DraggedPanel>() else {
        return false;
      };
      match e.kind {
        DropKind::Leave => {
          self.hide_preview(&owner);
          false
        },
        DropKind::Over => match at(e) {
          Some((preview, _)) => {
            self.show_preview(owner.clone(), preview);
            true
          },
          None => {
            self.hide_preview(&owner);
            false
          },
        },
        DropKind::Drop => match at(e) {
          Some((_, place)) => {
            let place = self.found_again(&built, panel, place);
            self.move_panel(panel, place);
            true
          },
          None => false,
        },
      }
    })
  }

  /// Keys for a stack: F6 and Shift+F6 go to the next and previous panel,
  /// and Ctrl+Page Down and Ctrl+Page Up to the next and previous tab.
  fn stack_keys(
    self,
    active: String,
  ) -> KeyHandler {
    KeyHandler::new(move |e| {
      let m = e.modifiers;
      if e.is(NamedKey::F6) && !m.control && !m.alt && !m.meta {
        self.focus_next_panel(Some(&active), m.shift);
        return true;
      }
      let page = e.is(NamedKey::PageDown) || e.is(NamedKey::PageUp);
      if page && m.control && !m.alt && !m.shift {
        if let Some(next) = self.neighbour_tab(&active, e.is(NamedKey::PageUp))
        {
          self.focus_panel(&next);
        }
        return true;
      }
      false
    })
  }
}

/// F6 with nothing focused goes to the first panel (or the last, with
/// Shift).
fn unfocused_keys(dock: Dock) -> KeyHandler {
  KeyHandler::new(move |e: &KeyEvent| {
    let m = e.modifiers;
    if e.is(NamedKey::F6) && !m.control && !m.alt && !m.meta {
      dock.focus_next_panel(None, m.shift);
      return true;
    }
    false
  })
}

fn fill() -> Style {
  Style {
    width: Length::Fill,
    height: Length::Fill,
    ..Style::default()
  }
}

/// The main window's dock: every docked panel, with a thin edge round it
/// to drop panels along the sides. It fills the space it is given.
#[component]
pub fn DockArea(dock: Dock) -> View {
  let root = dock.shown.map(|s| s.layout.root.is_some());
  let bare = dock.shown.map(|s| s.panels.is_empty());
  let preview = dock.shown.map(|s| s.preview.clone().map(|p| p.1));
  let edge = |side: Side| -> View {
    let lit = preview == Some(Preview::Edge(side));
    let (width, height) = match side.axis() {
      Axis::Horizontal => (Length::Fixed(splitter()), Length::Fill),
      Axis::Vertical => (Length::Fill, Length::Fixed(splitter())),
    };
    Element::new(ElementKind::Box)
      .style(Style {
        width,
        height,
        background: if lit { accent() } else { Color::TRANSPARENT },
        ..Style::default()
      })
      .on_drop(dock.drop_handler(format!("edge:{side:?}"), move |_| {
        Some((Preview::Edge(side), Place::Edge(side)))
      }))
      .into()
  };
  let middle: View = if root {
    ui! { DockNode { dock: dock, path: Vec::new() } }
  } else {
    // Every panel floats: the whole area takes a panel back. With no
    // panels at all, there is nothing to drag here.
    Element::new(ElementKind::Box)
      .style(Style {
        grow: 1.0,
        align: Align::Center,
        background: if preview == Some(Preview::Edge(Side::Left)) {
          preview_colour()
        } else {
          Color::TRANSPARENT
        },
        ..fill()
      })
      .on_drop(dock.drop_handler("empty".into(), |_| {
        Some((Preview::Edge(Side::Left), Place::Edge(Side::Left)))
      }))
      .children([if bare {
        View::Empty
      } else {
        View::text(tr!("drop-hint"))
      }])
      .into()
  };
  let row: View = Element::new(ElementKind::Row)
    .style(Style { grow: 1.0, ..fill() })
    .children([
      edge(Side::Left),
      Element::new(ElementKind::Box)
        .style(Style { grow: 1.0, clip: true, ..fill() })
        .children([middle])
        .into(),
      edge(Side::Right),
    ])
    .into();
  // Islands sit on the dock's background, which shows in the gaps.
  let area: View = Element::new(ElementKind::Column)
    .style(Style {
      background: theme().dock_look().background,
      ..fill()
    })
    .on_key(unfocused_keys(dock))
    .children([edge(Side::Top), row, edge(Side::Bottom)])
    .into();
  // Floating stacks' windows belong to the dock area: they close when it
  // goes, as when its window closes (M19).
  View::fragment([area, dock.floating_windows()])
}

/// The part of the main window's layout at `path`.
#[component]
fn DockNode(
  dock: Dock,
  path: Vec<usize>,
) -> View {
  let node = dock.shown.map(|s| {
    s.layout
      .root
      .as_ref()
      .and_then(|r| r.at(&path))
      .cloned()
  });
  match node {
    Some(Node::Tabs(_)) => {
      ui! { DockStack { dock: dock, at: StackAt::Docked(path.clone()) } }
    },
    Some(Node::Split(Split { .. })) => {
      ui! { DockSplit { dock: dock, path: path.clone() } }
    },
    None => View::Empty,
  }
}

/// The title of the first panel shown in `node`, which names it for
/// assistive tools.
fn first_title(
  dock: Dock,
  node: &Node,
) -> String {
  match node {
    Node::Tabs(tabs) => dock.title(tabs.active_panel()),
    Node::Split(split) => split
      .parts
      .first()
      .map(|(_, part)| first_title(dock, part))
      .unwrap_or_default(),
  }
}

/// `shares` with part `left` given `first` of the `free` logical pixels
/// that parts `left` and `left + 1` share between them, and the second
/// part the rest. Each keeps at least `MIN_PART`, or half the pair.
fn resized(
  shares: &[f32],
  left: usize,
  free: f32,
  first: f32,
) -> Vec<f32> {
  let pair = (shares[left] + shares[left + 1]) * free;
  let low = MIN_PART.min(pair / 2.0);
  let first = first.clamp(low, pair - low);
  let mut new = shares.to_vec();
  new[left] = first / free;
  new[left + 1] = (pair - first) / free;
  new
}

/// The bar between parts `left` and `left + 1` of the split at `path`
/// (M10, M32). Dragged, or moved with arrow keys, Home and End, it
/// resizes the two parts; a double-click shares their space equally. Its
/// cursor is a double arrow along the way it moves.
#[component]
fn DockSplitter(
  dock: Dock,
  path: Vec<usize>,
  left: usize,
  row: bool,
  size: Signal<(f32, f32)>,
) -> View {
  // Where the pointer went down along the split, and the shares then.
  let grab = use_state(|| None::<(f32, Vec<f32>)>);
  let hovered = use_state(|| false);
  let t = theme();
  let lit = use_animated(
    if hovered.get() || grab.get().is_some() {
      1.0f32
    } else {
      0.0
    },
    t.motion.short(),
  );
  let Some(Node::Split(Split { parts, .. })) = dock.shown.map(|s| {
    s.layout
      .root
      .as_ref()
      .and_then(|r| r.at(&path))
      .cloned()
  }) else {
    return View::Empty;
  };
  if left + 1 >= parts.len() {
    return View::Empty;
  }
  let shares: Vec<f32> = parts.iter().map(|p| p.0).collect();
  let (w, h) = size.get();
  // The room the parts share, without the splitters.
  let free = (if row { w } else { h }) - splitter() * (shares.len() - 1) as f32;
  let pair = (shares[left] + shares[left + 1]) * free.max(0.0);
  let low = MIN_PART.min(pair / 2.0);
  let first = shares[left] * free.max(0.0);
  // Gives the first part `to` logical pixels of the pair.
  let move_to = {
    let (path, shares) = (path.clone(), shares.clone());
    move |to: f32| {
      if free > 0.0 {
        dock.set_shares(&path, &resized(&shares, left, free, to));
      }
    }
  };
  // Assistive tools read and set where the bar is as the first part's
  // percentage of the pair.
  let percent = |px: f32| if pair > 0.0 { px / pair * 100.0 } else { 50.0 };
  let range = ValueRange {
    min: percent(low),
    max: percent(pair - low),
    step: 0.0,
  };
  let direction = dovetail_locale::layout_direction();
  let keys = {
    let move_to = move_to.clone();
    KeyHandler::new(move |e| {
      if e.modifiers != dovetail::Modifiers::default() {
        return false;
      }
      // Left and Right swap right to left, as the parts do (M22).
      let e = &dovetail_locale::mirror_key(e, direction);
      let (back, on) = if row {
        (NamedKey::ArrowLeft, NamedKey::ArrowRight)
      } else {
        (NamedKey::ArrowUp, NamedKey::ArrowDown)
      };
      let to = if e.is(back) {
        first - KEY_STEP
      } else if e.is(on) {
        first + KEY_STEP
      } else if e.is(NamedKey::Home) {
        low
      } else if e.is(NamedKey::End) {
        pair - low
      } else {
        return false;
      };
      move_to(to);
      true
    })
  };
  let access = {
    let move_to = move_to.clone();
    Callback::new(move |action: AccessAction| match action {
      AccessAction::Increment => move_to(first + KEY_STEP),
      AccessAction::Decrement => move_to(first - KEY_STEP),
      AccessAction::SetNumber(p) => move_to(p / 100.0 * pair),
      _ => {},
    })
  };
  let pointer = {
    let shares = shares.clone();
    PointerHandler::new(move |e| {
      let along = if row { e.window_x } else { e.window_y };
      match e.kind {
        PointerKind::Down
          if e.button == PointerButton::Primary && e.clicks >= 2 =>
        {
          grab.set(None);
          move_to(pair / 2.0);
        },
        PointerKind::Down if e.button == PointerButton::Primary => {
          grab.set(Some((along, shares.clone())));
        },
        PointerKind::Move => {
          let Some((from, start)) = grab.get() else {
            return;
          };
          if free > 0.0 {
            let was = start[left] * free;
            dock.set_shares(
              &path,
              &resized(&start, left, free, was + along - from),
            );
          }
        },
        PointerKind::Up => grab.set(None),
        PointerKind::Down => {},
      }
    })
  };
  let names = (
    first_title(dock, &parts[left].1),
    first_title(dock, &parts[left + 1].1),
  );
  // Between islands the splitter is the gap, and shows only while the
  // pointer is over it or it is dragged. In the flat look it draws a
  // faint line down its middle (M35).
  let look = t.dock_look();
  let lit_colour = Color { a: accent().a * lit, ..accent() };
  let flat_line: Vec<View> = if look.islands {
    Vec::new()
  } else {
    vec![
      Element::new(ElementKind::Box)
        .style(Style {
          width: if row {
            Length::Fixed(1.0)
          } else {
            Length::Fill
          },
          height: if row {
            Length::Fill
          } else {
            Length::Fixed(1.0)
          },
          background: look.line.animate(&accent(), lit),
          ..Style::default()
        })
        .into(),
    ]
  };
  Element::new(if row {
    ElementKind::Row
  } else {
    ElementKind::Column
  })
  .style(Style {
    width: if row {
      Length::Fixed(look.gap)
    } else {
      Length::Fill
    },
    height: if row {
      Length::Fill
    } else {
      Length::Fixed(look.gap)
    },
    align: Align::Stretch,
    justify: dovetail::Justify::Center,
    background: lit_colour,
    ..Style::default()
  })
  .children(flat_line)
  .role(Role::Splitter)
  .label(tr!("resize-between", first = names.0, second = names.1))
  // A bar between columns runs up and down.
  .orientation(if row {
    dovetail::Axis::Vertical
  } else {
    dovetail::Axis::Horizontal
  })
  .cursor(if row {
    CursorIcon::ColResize
  } else {
    CursorIcon::RowResize
  })
  .focusable(true)
  .value_in(percent(first), range)
  .on_key(keys)
  .on_access(access)
  .on_pointer(pointer)
  .on_hover(Callback::new(move |over| hovered.set(over)))
  .into()
}

/// A split: its parts, with a splitter between each two that resizes them
/// when dragged.
#[component]
fn DockSplit(
  dock: Dock,
  path: Vec<usize>,
) -> View {
  let size = use_state(|| (0.0f32, 0.0f32));
  let Some(Node::Split(Split { axis, parts })) = dock.shown.map(|s| {
    s.layout
      .root
      .as_ref()
      .and_then(|r| r.at(&path))
      .cloned()
  }) else {
    return View::Empty;
  };
  let row = axis == Axis::Horizontal;
  let shares: Vec<f32> = parts.iter().map(|p| p.0).collect();
  let mut children = Vec::new();
  for (i, share) in shares.iter().enumerate() {
    if i > 0 {
      children.push(ui! {
        DockSplitter {
          dock: dock,
          path: path.clone(),
          left: i - 1,
          row: row,
          size: size,
        }
      });
    }
    let mut part_path = path.clone();
    part_path.push(i);
    children.push(
      Element::new(ElementKind::Box)
        .style(Style { grow: *share, clip: true, ..fill() })
        .children([ui! { DockNode { dock: dock, path: part_path } }])
        .into(),
    );
  }
  Element::new(if row {
    ElementKind::Row
  } else {
    ElementKind::Column
  })
  .style(Style { gap: 0.0, ..fill() })
  .on_size(Callback::new(move |s: Size| size.set(s.into())))
  .children(children)
  .into()
}

/// Which part of a stack's content the point is over: the middle, or near
/// a side.
fn zone(e: &DropEvent) -> Option<Side> {
  if e.width <= 0.0 || e.height <= 0.0 {
    return None;
  }
  let (x, y) = (e.x / e.width, e.y / e.height);
  let sides = [
    (x, Side::Left),
    (1.0 - x, Side::Right),
    (y, Side::Top),
    (1.0 - y, Side::Bottom),
  ];
  let (d, side) = sides
    .into_iter()
    .fold((f32::MAX, Side::Left), |a, b| if b.0 < a.0 { b } else { a });
  (d < 0.3).then_some(side)
}

/// The preview over a stack's content: half of it on a side, or all of it.
fn preview_box(side: Option<Side>) -> View {
  let lit: View = Element::new(ElementKind::Box)
    .style(Style {
      grow: 1.0,
      background: preview_colour(),
      ..fill()
    })
    .into();
  let Some(side) = side else {
    return Element::new(ElementKind::Box)
      .style(fill())
      .children([lit])
      .into();
  };
  let blank: View = Element::new(ElementKind::Box)
    .style(Style { grow: 1.0, ..fill() })
    .into();
  let children = if side.first() {
    [lit, blank]
  } else {
    [blank, lit]
  };
  let kind = match side.axis() {
    Axis::Horizontal => ElementKind::Row,
    Axis::Vertical => ElementKind::Column,
  };
  Element::new(kind)
    .style(Style { gap: 0.0, ..fill() })
    .children(children)
    .into()
}

/// Keeps `hover` on `name` while the pointer is over it (M32).
fn hover_handler(
  hover: Signal<Option<String>>,
  name: String,
) -> Callback<bool> {
  Callback::new(move |over: bool| {
    if over {
      hover.set(Some(name.clone()));
    } else if hover.get().as_ref() == Some(&name) {
      hover.set(None);
    }
  })
}

/// Asks to close `panel` when the middle button is pressed and let go on
/// its tab. `pressed` is where it went down. A pointer that moved as far as
/// a drag in between does not count.
fn middle_click(
  dock: Dock,
  pressed: Signal<Option<(String, Point)>>,
  panel: String,
) -> PointerHandler {
  PointerHandler::new(move |e| {
    if e.button != PointerButton::Middle {
      return;
    }
    match e.kind {
      PointerKind::Down => {
        let at = Point::new(e.window_x, e.window_y);
        pressed.set(Some((panel.clone(), at)));
      },
      PointerKind::Up => {
        let from = pressed.get();
        pressed.set(None);
        if let Some((down, at)) = from
          && down == panel
          && (e.window_x - at.x).hypot(e.window_y - at.y) < DRAG_START
        {
          dock.ask_to_close(&panel);
        }
      },
      PointerKind::Move => {},
    }
  })
}

/// The close button on a closable panel's tab. It takes the pointer
/// itself, so a press on it does not start a drag of the tab.
#[component]
fn CloseButton(
  dock: Dock,
  panel: String,
  middle: Signal<Option<(String, Point)>>,
) -> View {
  let hovered = use_state(|| false);
  let pressed = use_state(|| false);
  let t = theme();
  let look = t.plain_button_look();
  let lit =
    use_animated(if hovered.get() { 1.0f32 } else { 0.0 }, t.motion.short());
  let asked = panel.clone();
  Element::new(ElementKind::Box)
    .style(Style {
      padding: Edges::all(2.0),
      radius: t.shapes.extra_small.into(),
      background: if pressed.get() {
        look.pressed
      } else {
        Color { a: look.hover.a * lit, ..look.hover }
      },
      ..Style::default()
    })
    .role(Role::Button)
    .label(tr!("close-panel", panel = dock.title(&panel)))
    .focusable(true)
    .on_press(Callback::new(move |()| dock.ask_to_close(&asked)))
    .on_hover(Callback::new(move |over| hovered.set(over)))
    .on_pressed(Callback::new(move |on| pressed.set(on)))
    .on_pointer(middle_click(dock, middle, panel))
    // Smaller than a toolbar's icons, to sit beside the title.
    .children([icons::close()
      .picture()
      .size(t.sizes().icon * 0.75)
      .into()])
    .into()
}

/// A tab stack: its tab bar and the panel shown. Used for docked stacks
/// and floating windows.
#[component]
fn DockStack(
  dock: Dock,
  at: StackAt,
) -> View {
  // The tab the button went down on, and where, until a drag starts.
  let pressed = use_state(|| None::<(String, f32, f32)>);
  // The tab the middle button went down on, and where.
  let middle = use_state(|| None::<(String, Point)>);
  // The tab under the pointer (M32).
  let hover = use_state(|| None::<String>);
  // The tab whose menu is open, and where (M32).
  let menu = use_state(|| None::<(String, Point)>);
  let Some(tabs) = dock.shown.map(|s| s.layout.tabs(&at).cloned()) else {
    return View::Empty;
  };
  let preview = dock.shown.map(|s| s.preview.clone().map(|p| p.1));
  let content = dock.shown.map(|s| Rc::clone(&s.content));
  let active = tabs.active_panel().to_string();
  let floating = matches!(at, StackAt::Floating(_));
  // Whether focus is in this stack: only the focused stack's chosen tab
  // has the accent line (M35).
  let focused = use_state(|| false);
  let t = theme();
  let look = t.dock_look();
  // A docked stack is an island; a floating one fills its own window.
  let island = look.islands && !floating;

  // The tab bar: tabs, and a marker where a dropped tab would go.
  let marker = || -> View {
    Element::new(ElementKind::Box)
      .style(Style {
        width: Length::Fixed(3.0),
        height: Length::Fixed(theme().sizes().control),
        background: accent(),
        ..Style::default()
      })
      .into()
  };
  let mut bar = Vec::new();
  let count = tabs.panels.len();
  // Left and Right swap right to left (M22).
  let direction = dovetail_locale::layout_direction();
  for (i, panel) in tabs.panels.iter().enumerate() {
    // A marker goes with the tab it is before, or after the last.
    let before = preview == Some(Preview::Tab(at.clone(), i));
    let after =
      i + 1 == count && preview == Some(Preview::Tab(at.clone(), count));
    let shown = *panel == active;
    let closable = dock.can_close(panel);
    let (click, key_panel, drag_panel, menu_panel) =
      (panel.clone(), panel.clone(), panel.clone(), panel.clone());
    let drag_at = at.clone();
    let drop_at = at.clone();
    // The chosen tab is on the panel's fill, joined to the panel below
    // it; the others are quiet, with no fill or lines (M35).
    let line: View = Element::new(ElementKind::Box)
      .style(Style {
        height: Length::Fixed(TAB_LINE),
        radius: dovetail::Corners::top(t.shapes.extra_small),
        background: if shown && focused.get() {
          accent()
        } else {
          Color::TRANSPARENT
        },
        ..Style::default()
      })
      .into();
    let title: View = Element::new(ElementKind::Box)
      .style(Style {
        min_height: t.sizes().control - TAB_LINE,
        align: Align::Center,
        padding: Edges {
          left: t.spacing.of(3.0),
          // The close button has space of its own.
          right: t.spacing.of(if closable { 1.0 } else { 3.0 }),
          ..Edges::default()
        },
        ..Style::default()
      })
      .children([View::text(dock.title(panel))])
      .into();
    // What the keyboard and assistive tools know as the tab.
    let as_tab = |e: Element| {
      e.role(Role::Tab)
        .toggled(shown)
        .focusable(true)
        .focus_target(tab_target(panel))
        .on_press(Callback::new(move |()| dock.activate(&click)))
        .on_key(KeyHandler::new(move |e| {
          let e = &dovetail_locale::mirror_key(e, direction);
          let plain = e.modifiers == dovetail::Modifiers::default();
          let back = e.is(NamedKey::ArrowLeft);
          if plain && (back || e.is(NamedKey::ArrowRight)) {
            if let Some(next) = dock.neighbour_tab(&key_panel, back) {
              dock.activate(&next);
              tab_target(&next).focus();
            }
            return true;
          }
          false
        }))
    };
    let on_middle = middle_click(dock, middle, panel.clone());
    // How it looks, and what the pointer does anywhere on it.
    let face = Element::new(ElementKind::Column)
      .style(Style {
        align: Align::Stretch,
        radius: dovetail::Corners::top(t.shapes.small),
        background: if shown {
          shown_tab()
        } else if hover.get().as_ref() == Some(panel) {
          hover_tab()
        } else {
          Color::TRANSPARENT
        },
        text_color: Some(if shown { ink() } else { quiet_ink() }),
        font_size: Some(t.text.ui.size),
        ..Style::default()
      })
      .on_hover(hover_handler(hover, panel.clone()))
      .on_pointer(PointerHandler::new(move |e| match e.kind {
        _ if e.button == PointerButton::Middle => on_middle.handle(e),
        PointerKind::Down if e.button == PointerButton::Primary => {
          pressed.set(Some((drag_panel.clone(), e.window_x, e.window_y)));
        },
        PointerKind::Move => {
          let Some((panel, x, y)) = pressed.get() else {
            return;
          };
          if (e.window_x - x).hypot(e.window_y - y) >= DRAG_START {
            pressed.set(None);
            // A floating window's only tab moves the whole window (M32).
            if let StackAt::Floating(id) = drag_at
              && count == 1
            {
              dock.shown.update(|s| {
                s.torn = Some(Torn { id, grip: Point::new(x, y), from: None });
              });
            }
            let (moved, ended, from) =
              (panel.clone(), panel.clone(), drag_at.clone());
            start_drag_watched(
              DragData::new(DraggedPanel(panel)),
              Callback::new(move |m| dock.drag_moved(&moved, &from, m)),
              Callback::new(move |end| dock.drag_ended(&ended, end)),
            );
            if dock.torn() {
              dovetail::mark_drag_followed();
            }
          }
        },
        PointerKind::Up => pressed.set(None),
        PointerKind::Down => {},
      }))
      .on_context_menu(Callback::new(move |at: Point| {
        menu.set(Some((menu_panel.clone(), at)));
      }))
      .on_drop(dock.drop_handler(owner(&format!("tab{i}"), &at), move |e| {
        let index = if e.x < e.width / 2.0 { i } else { i + 1 };
        Some((
          Preview::Tab(drop_at.clone(), index),
          Place::Tabs { stack: drop_at.clone(), index },
        ))
      }));
    let tab = if closable {
      // A tab is named by what is in it, and assistive tools see nothing
      // else there, so its close button goes beside it.
      let row: View = Element::new(ElementKind::Row)
        .style(Style {
          align: Align::Center,
          padding: Edges { right: t.spacing.of(1.0), ..Edges::default() },
          ..Style::default()
        })
        .children([
          as_tab(Element::new(ElementKind::Box))
            .children([title])
            .into(),
          ui! { CloseButton { dock: dock, panel: panel.clone(), middle: middle } }
            .keyed(panel.as_str()),
        ])
        .into();
      face.children([line, row])
    } else {
      as_tab(face).children([line, title])
    };
    bar.push(if before {
      View::fragment([marker(), tab.into()])
    } else if after {
      View::fragment([tab.into(), marker()])
    } else {
      tab.into()
    });
  }
  let bar_at = at.clone();
  let (titles, picked) = (
    tabs
      .panels
      .iter()
      .map(|p| dock.title(p))
      .collect::<Vec<_>>(),
    tabs.panels.clone(),
  );
  let bar: View = Element::new(ElementKind::Row)
    .style(Style {
      width: Length::Fill,
      background: bar_colour(),
      radius: if island {
        dovetail::Corners::top(look.radius)
      } else {
        dovetail::Corners::ZERO
      },
      ..Style::default()
    })
    .on_drop(dock.drop_handler(owner("bar", &at), move |_| {
      Some((
        Preview::Tab(bar_at.clone(), count),
        Place::Tabs { stack: bar_at.clone(), index: count },
      ))
    }))
    // Tabs that do not fit are listed at the bar's end (D0060).
    .children([ui! {
      TabStrip {
        tabs: bar,
        titles: titles,
        current: tabs.panels.iter().position(|p| *p == active),
        label: tr!("tabs"),
        gap: t.spacing.of(0.5),
        // No room below the tabs, so the chosen one joins its panel.
        padding: Edges {
          top: t.spacing.of(1.0),
          right: t.spacing.of(1.0),
          bottom: 0.0,
          left: t.spacing.of(1.0),
        },
        align: Align::End,
        on_pick: move |i: usize| {
          if let Some(panel) = picked.get(i) {
            dock.activate(panel);
            tab_target(panel).focus();
          }
        },
      }
    }])
    .into();

  // The panel shown, with the preview over it while a tab is dragged
  // there.
  let panel: View = Element::new(ElementKind::Box)
    .style(Style { clip: true, ..fill() })
    .role(Role::TabPanel)
    .label(dock.title(&active))
    .focusable(true)
    .focus_target(panel_target(&active))
    .children([content(&active)])
    .into();
  let mut layers = vec![panel];
  if let Some(Preview::Zone(p, side)) = &preview
    && *p == at
  {
    layers.push(preview_box(*side));
  }
  let zone_at = at.clone();
  let body: View = Element::new(ElementKind::Stack)
    .style(Style {
      grow: 1.0,
      align: Align::Stretch,
      ..fill()
    })
    .on_drop(dock.drop_handler(owner("zone", &at), move |e| {
      let side = if floating { None } else { zone(e) };
      let place = match (side, &zone_at) {
        (Some(side), StackAt::Docked(path)) => {
          Place::Beside { stack: path.clone(), side }
        },
        _ => Place::Tabs {
          stack: zone_at.clone(),
          index: usize::MAX,
        },
      };
      Some((Preview::Zone(zone_at.clone(), side), place))
    }))
    .children(layers)
    .into();
  let mut parts = vec![bar, body];
  // A menu goes with its tab, when the panel is removed.
  if let Some((panel, at)) = menu.get()
    && tabs.panels.contains(&panel)
  {
    parts.push(ui! {
      TabMenu { dock: dock, panel: panel, at: at, floating: floating, menu: menu }
    });
  }
  Element::new(ElementKind::Column)
    .style(Style {
      gap: 0.0,
      background: look.panel,
      radius: if island {
        dovetail::Corners::all(look.radius)
      } else {
        dovetail::Corners::ZERO
      },
      border: if island {
        look.border
      } else {
        Default::default()
      },
      clip: true,
      ..fill()
    })
    .on_key(dock.stack_keys(active.clone()))
    .on_focus_within(Callback::new(move |within| {
      focused.set(within);
      dock.focus_within(&active, within);
    }))
    .children(parts)
    .into()
}

/// What an item of a tab's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TabAction {
  /// Floats the panel, or docks a floating window's panels.
  FloatOrDock,
  /// Asks to close the panel.
  Close,
}

/// A tab's menu, open at `at` in the window, and a backdrop behind it that
/// closes it (M32). Its items float the panel, or dock a floating window's
/// panels, and close a closable panel, so the keyboard and screen readers
/// can do what the pointer does on a tab.
#[component]
fn TabMenu(
  dock: Dock,
  panel: String,
  at: Point,
  floating: bool,
  menu: Signal<Option<(String, Point)>>,
) -> View {
  // The item Enter chooses.
  let highlighted = use_state(|| 0usize);
  let mut items = vec![(
    TabAction::FloatOrDock,
    if floating { tr!("dock") } else { tr!("float") },
  )];
  if dock.can_close(&panel) {
    items.push((TabAction::Close, tr!("close")));
  }
  let count = items.len();
  let on = highlighted.get().min(count - 1);
  let action = items[on].0;
  let choose = Rc::new(move |action: TabAction| {
    menu.set(None);
    match action {
      TabAction::FloatOrDock => dock.float_or_dock(&panel),
      TabAction::Close => dock.ask_to_close(&panel),
    }
  });
  let rows: Vec<View> = items
    .into_iter()
    .enumerate()
    .map(|(i, (action, text))| {
      let choose = Rc::clone(&choose);
      Element::new(ElementKind::Box)
        .style(Style {
          padding: Edges::xy(10.0, 5.0),
          radius: theme().shapes.small.into(),
          background: if i == on {
            hover_tab()
          } else {
            Color::TRANSPARENT
          },
          ..Style::default()
        })
        .role(Role::MenuItem)
        .label(text.clone())
        .current(i == on)
        .on_hover(Callback::new(move |over| {
          if over {
            highlighted.set(i);
          }
        }))
        .on_press(Callback::new(move |()| choose(action)))
        .children([View::text(text)])
        .into()
    })
    .collect();
  let keys = KeyHandler::new(move |e: &KeyEvent| {
    match &e.key {
      KeyCode::Named(NamedKey::Enter | NamedKey::Space) => choose(action),
      KeyCode::Named(NamedKey::Escape | NamedKey::Tab) => menu.set(None),
      KeyCode::Named(NamedKey::ArrowDown) => highlighted.set((on + 1) % count),
      KeyCode::Named(NamedKey::ArrowUp) => {
        highlighted.set((on + count - 1) % count);
      },
      KeyCode::Named(NamedKey::Home) => highlighted.set(0),
      KeyCode::Named(NamedKey::End) => highlighted.set(count - 1),
      _ => return false,
    }
    true
  });
  let backdrop: View = Element::new(ElementKind::Box)
    .style(Style {
      layer: Some(Layer::Fill),
      ..Style::default()
    })
    .on_press(Callback::new(move |()| menu.set(None)))
    .into();
  let list: View = Element::new(ElementKind::Column)
    .style(Style {
      layer: Some(Layer::At(at.x, at.y)),
      min_width: 140.0,
      padding: Edges::all(4.0),
      align: Align::Stretch,
      background: theme().menu_look().background,
      border: theme()
        .elevation_look(dovetail_theme::Elevation::Floating)
        .border,
      shadow: theme()
        .elevation_look(dovetail_theme::Elevation::Floating)
        .shadow,
      radius: theme().shapes.medium.into(),
      text_color: Some(ink()),
      font_size: Some(13.0),
      ..Style::default()
    })
    .role(Role::Menu)
    .label(tr!("tab-menu"))
    .focusable(true)
    .autofocus(true)
    .on_key(keys)
    // Clicks on the menu's own space do nothing.
    .on_press(Callback::new(|()| {}))
    .children(rows)
    .into();
  View::fragment([backdrop, list])
}

/// What a floating window shows: its stack. F6 with nothing focused goes
/// to the first panel.
#[component]
pub fn FloatingStack(
  dock: Dock,
  id: FloatingId,
) -> View {
  let there = dock
    .shown
    .map(|s| s.layout.floating.iter().any(|f| f.id == id));
  let inner: View = if there {
    ui! { DockStack { dock: dock, at: StackAt::Floating(id) } }
  } else {
    View::Empty
  };
  Element::new(ElementKind::Box)
    .style(Style { align: Align::Stretch, ..fill() })
    .on_key(unfocused_keys(dock))
    .children([inner])
    .into()
}

/// Shown in a panel's place while it is not filled in: a muted line of
/// text in the middle. Handy for examples.
pub fn placeholder(text: &str) -> View {
  Element::new(ElementKind::Box)
    .style(Style {
      align: Align::Center,
      text_color: Some(theme().colors.on_surface_variant),
      ..fill()
    })
    .children([View::text(text.to_string())])
    .into()
}
