//! The self-test: docks panels on every side and as tabs by dragging their
//! tabs, gives up a drag with Escape, resizes a split, floats a panel by
//! dragging it out of the window and drags it back, tears a tab off into
//! a window that follows the pointer and puts it back with Escape, leaves
//! one floating over the main window, floats and docks one from its tab's
//! menu, moves between panels with F6 and between tabs with Ctrl+Page
//! Down, closes a note from its tab, chooses a tab that does not fit from
//! the list of hidden ones, and reads the saved layout back. Along the way
//! it checks the pointer's shape over a splitter and while a tab is
//! dragged (M32).
//!
//! Every pointer and key event is sent to the window by the program, not
//! through the system, so nothing reaches other windows.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use dovetail::desktop::{
  Application, Context, Frame, KeyEvent, Modifiers, NamedKey, WindowId,
  WindowOptions,
};
use dovetail::docking::{Axis, DockLayout, Node, StackAt};
use dovetail::layout::{Content, LayoutBox, Rect};
use dovetail::prelude::*;
use dovetail::{CursorIcon, PointerKind, Role};

use crate::{DOCK, default_layout};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
  Start,
  DockLeft,
  DockRightEdge,
  DockBottom,
  DockTop,
  DockAsTab,
  HoldTab,
  EscapeCancels,
  Resize,
  Float,
  DragBack,
  TearHold,
  TearEscape,
  TearLetGo,
  DockAgain,
  MenuFloat,
  Idle,
  MenuDock,
  F6(usize),
  NextTab,
  CloseTab,
  HiddenTab,
  Saved,
}

impl Step {
  fn says(self) -> String {
    match self {
      Step::Start => "the default layout is shown".into(),
      Step::DockLeft => {
        "Inspector dragged to the left side of Board docks beside it".into()
      },
      Step::DockRightEdge => {
        "Console dragged to the right edge docks along it".into()
      },
      Step::DockBottom => {
        "Files dragged to the bottom of Board docks below it".into()
      },
      Step::DockTop => {
        "Layers dragged to the top of Console docks above it".into()
      },
      Step::DockAsTab => {
        "Inspector dragged onto Board's tab joins its stack".into()
      },
      Step::HoldTab => "a dragged tab shows the closed hand".into(),
      Step::EscapeCancels => {
        "Escape gives up a drag and changes nothing".into()
      },
      Step::Resize => {
        "dragging a splitter resizes the split, with the double arrow".into()
      },
      Step::Float => {
        "Console dragged out of the window floats in its own window".into()
      },
      Step::DragBack => {
        "Console dragged back beside Board docks again, and its window closes"
          .into()
      },
      Step::TearHold => {
        "Console dragged out of its tab bar tears off into a window that \
         follows the pointer"
          .into()
      },
      Step::TearEscape => {
        "Escape puts the torn-off Console back, and its window closes".into()
      },
      Step::TearLetGo => {
        "Console torn off and let go outside the window stays floating".into()
      },
      Step::DockAgain => {
        "the floating Console's tab let go over Layers joins its tabs".into()
      },
      Step::MenuFloat => {
        "Shift+F10 on Console's tab opens its menu, and Enter floats it".into()
      },
      Step::Idle => {
        "left alone, neither window draws again, with Console floating".into()
      },
      Step::MenuDock => "the floating Console's tab menu docks it again".into(),
      Step::F6(n) => {
        format!("F6 number {} moves focus to the next panel", n + 1)
      },
      Step::NextTab => {
        "Ctrl+Page Down shows the next tab and focuses it".into()
      },
      Step::CloseTab => "the button on a note's tab closes it".into(),
      Step::HiddenTab => {
        "a tab that does not fit is chosen from the list, and comes into view"
          .into()
      },
      Step::Saved => "the saved file reads back as the layout shown".into(),
    }
  }
}

struct Test {
  file: PathBuf,
  main: Option<WindowId>,
  steps: Vec<Step>,
  at: usize,
  acted: bool,
  /// The layout before an action that should change nothing, or the
  /// first share before a resize.
  before: Option<DockLayout>,
  /// Where focus went after each F6.
  visited: Vec<String>,
  /// What was wrong with the pointer's shape in the last action (M32).
  wrong_cursor: Option<String>,
  /// While a tab is held in a drag: the layout before it, and where the
  /// pointer is.
  held: Option<(DockLayout, (f32, f32))>,
  /// A tab's menu was opened in this step, to choose from once it has
  /// focus (M32).
  menu_open: bool,
  /// The title chosen from the list of hidden tabs (D0059).
  picked: Option<String>,
  /// When the whole test times out.
  deadline: Option<Instant>,
  /// While the windows are left alone: how many redraws each had asked
  /// for when it began.
  idle: Option<Vec<(WindowId, u64)>>,
  /// How many times they have been left alone and drew.
  restless: u32,
}

/// The pointer's shape `window` shows now.
fn cursor(
  cx: &Context<'_>,
  window: WindowId,
) -> Option<CursorIcon> {
  cx.ui_session(window)
    .and_then(|s| s.cursor_icon())
}

fn element(b: &LayoutBox) -> Option<&dovetail::Element> {
  match &b.content {
    Content::Element(e) => Some(e),
    _ => None,
  }
}

fn centre(r: Rect) -> (f32, f32) {
  (r.x + r.width / 2.0, r.y + r.height / 2.0)
}

/// The tab showing `title`.
fn tab(
  boxes: &[LayoutBox],
  title: &str,
) -> Option<Rect> {
  boxes.iter().find_map(|b| {
    let e = element(b)?;
    (e.role == Role::Tab && has_text(boxes, b, title)).then_some(b.rect)
  })
}

/// Whether `title` is text inside `b`, at any depth: a tab's title sits
/// in a box under its accent line (M35).
fn has_text(
  boxes: &[LayoutBox],
  b: &LayoutBox,
  title: &str,
) -> bool {
  b.children
    .iter()
    .filter_map(|&i| boxes.get(i))
    .any(|c| {
      matches!(&c.content, Content::Text { text, .. } if &**text == title)
        || has_text(boxes, c, title)
    })
}

/// The content of the panel called `title`.
fn panel(
  boxes: &[LayoutBox],
  title: &str,
) -> Option<Rect> {
  boxes.iter().find_map(|b| {
    let e = element(b)?;
    (e.role == Role::TabPanel && e.label.as_deref() == Some(title))
      .then_some(b.rect)
  })
}

/// The splitter that runs the whole height of the window, the first one.
fn tallest_splitter(boxes: &[LayoutBox]) -> Option<Rect> {
  boxes
    .iter()
    .filter(|b| element(b).is_some_and(|e| e.role == Role::Splitter))
    .map(|b| b.rect)
    .fold(None, |best: Option<Rect>, r| match best {
      Some(b) if b.height >= r.height => Some(b),
      _ => Some(r),
    })
}

/// True when `a` and `b` are next to each other, `a` first, in a split
/// that goes `axis`.
fn neighbours(
  layout: &DockLayout,
  a: &str,
  b: &str,
  axis: Axis,
) -> bool {
  let (Some((StackAt::Docked(pa), _)), Some((StackAt::Docked(pb), _))) =
    (layout.find(a), layout.find(b))
  else {
    return false;
  };
  let (Some((ia, parent_a)), Some((ib, parent_b))) =
    (pa.split_last(), pb.split_last())
  else {
    return false;
  };
  if parent_a != parent_b || ia + 1 != *ib {
    return false;
  }
  matches!(
    layout.root.as_ref().and_then(|r| r.at(parent_a)),
    Some(Node::Split(s)) if s.axis() == axis
  )
}

fn drag(
  cx: &mut Context<'_>,
  window: WindowId,
  from: (f32, f32),
  to: (f32, f32),
) {
  let none = Modifiers::default();
  cx.pointer(window, PointerKind::Down, from.0, from.1, none);
  cx.pointer(window, PointerKind::Move, from.0 + 10.0, from.1 + 2.0, none);
  for t in [0.5, 0.9, 1.0] {
    let p = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
    cx.pointer(window, PointerKind::Move, p.0, p.1, none);
  }
  cx.pointer(window, PointerKind::Up, to.0, to.1, none);
}

/// Drags from `from` in `window` to `to` on the screen, in logical
/// pixels, working out each point from where the window is now, as the
/// system does: a window that follows the drag moves under the pointer
/// (M32).
fn drag_on_screen(
  cx: &mut Context<'_>,
  window: WindowId,
  from: (f32, f32),
  to: (f32, f32),
) -> bool {
  let Some(o) = cx.window_origin(window) else {
    return false;
  };
  let start = (o.0 + from.0, o.1 + from.1);
  let none = Modifiers::default();
  cx.pointer(window, PointerKind::Down, from.0, from.1, none);
  for t in [0.02, 0.5, 0.9, 1.0] {
    let p = (
      start.0 + (to.0 - start.0) * t,
      start.1 + (to.1 - start.1) * t,
    );
    let o = cx.window_origin(window).unwrap_or(o);
    cx.pointer(window, PointerKind::Move, p.0 - o.0, p.1 - o.1, none);
  }
  let o = cx.window_origin(window).unwrap_or(o);
  cx.pointer(window, PointerKind::Up, to.0 - o.0, to.1 - o.1, none);
  true
}

/// Shift+F10, which opens the menu of the element with focus.
fn shift_f10() -> KeyEvent {
  let mut e = KeyEvent::named(NamedKey::F10);
  e.modifiers = Modifiers { shift: true, ..Modifiers::default() };
  e
}

/// Whether focus is in a menu in `window`. A menu takes focus when its own
/// window next lays out, and another window's frame may come first.
fn in_menu(
  cx: &Context<'_>,
  window: WindowId,
) -> bool {
  cx.focused_element(window)
    .is_some_and(|e| e.role == Role::Menu)
}

/// Says where focus is in `window`, to tell panels apart.
fn focus_name(
  cx: &Context<'_>,
  window: WindowId,
) -> Option<String> {
  let e = cx.focused_element(window)?;
  Some(format!("{:?} {:?}", e.role, e.label))
}

fn root_share(layout: &DockLayout) -> Option<f32> {
  match &layout.root {
    Some(Node::Split(s)) => Some(s.parts()[0].0),
    _ => None,
  }
}

impl Test {
  /// Does step `step`. False when the window is not ready for it yet.
  fn act(
    &mut self,
    cx: &mut Context<'_>,
    main: WindowId,
    step: Step,
  ) -> bool {
    let Some(dock) = DOCK.get() else {
      return false;
    };
    let boxes = cx.ui_boxes(main).to_vec();
    let size = cx
      .window_info(main)
      .map(|i| i.logical_size())
      .map(|s| (s.width, s.height))
      .unwrap_or((800.0, 600.0));
    let zone = |title: &str, fx: f32, fy: f32| {
      panel(&boxes, title).map(|r| (r.x + r.width * fx, r.y + r.height * fy))
    };
    let from = |title: &str| tab(&boxes, title).map(centre);
    match step {
      Step::Start => true,
      Step::DockLeft => match (from("Inspector"), zone("Board", 0.08, 0.5)) {
        (Some(a), Some(b)) => {
          drag(cx, main, a, b);
          true
        },
        _ => false,
      },
      Step::DockRightEdge => match from("Console") {
        Some(a) => {
          drag(cx, main, a, (size.0 - 3.0, size.1 / 2.0));
          true
        },
        None => false,
      },
      Step::DockBottom => match (from("Files"), zone("Board", 0.5, 0.92)) {
        (Some(a), Some(b)) => {
          drag(cx, main, a, b);
          true
        },
        _ => false,
      },
      Step::DockTop => match (from("Layers"), zone("Console", 0.5, 0.08)) {
        (Some(a), Some(b)) => {
          drag(cx, main, a, b);
          true
        },
        _ => false,
      },
      Step::DockAsTab => match (from("Inspector"), tab(&boxes, "Board")) {
        (Some(a), Some(b)) => {
          drag(cx, main, a, (b.x + b.width * 0.75, b.y + b.height / 2.0));
          true
        },
        _ => false,
      },
      // Hold Files' tab over Inspector, to look at the cursor.
      Step::HoldTab => match (from("Files"), zone("Inspector", 0.5, 0.5)) {
        (Some(a), Some(b)) => {
          self.held = Some((dock.layout(), b));
          let none = Modifiers::default();
          cx.pointer(main, PointerKind::Down, a.0, a.1, none);
          cx.pointer(main, PointerKind::Move, a.0 + 10.0, a.1, none);
          cx.pointer(main, PointerKind::Move, b.0, b.1, none);
          if !cx.dragging() {
            println!("FAIL  the tab did not start a drag");
          }
          true
        },
        _ => false,
      },
      Step::EscapeCancels => {
        let Some((layout, b)) = self.held.take() else {
          return false;
        };
        self.before = Some(layout);
        cx.key(main, &KeyEvent::named(NamedKey::Escape));
        cx.pointer(main, PointerKind::Up, b.0, b.1, Modifiers::default());
        // Nothing changes, so ask for a frame to check in.
        cx.request_redraw(main);
        true
      },
      Step::Resize => match tallest_splitter(&boxes) {
        Some(r) => {
          self.before = Some(dock.layout());
          let (x, y) = centre(r);
          let none = Modifiers::default();
          // The double arrow over the splitter, and all through the drag.
          cx.pointer(main, PointerKind::Move, x, y, none);
          let over = cursor(cx, main);
          cx.pointer(main, PointerKind::Down, x, y, none);
          cx.pointer(main, PointerKind::Move, x + 25.0, y, none);
          cx.pointer(main, PointerKind::Move, x + 50.0, y, none);
          let dragged = cursor(cx, main);
          let want = Some(CursorIcon::ColResize);
          if over != want || dragged != want {
            self.wrong_cursor = Some(format!(
              "a splitter shows {over:?}, and {dragged:?} while dragged"
            ));
          }
          cx.pointer(main, PointerKind::Up, x + 50.0, y, none);
          true
        },
        None => false,
      },
      Step::Float => match from("Console") {
        Some(a) => {
          drag(cx, main, a, (size.0 + 220.0, size.1 / 3.0));
          true
        },
        None => false,
      },
      Step::DragBack => {
        let Some(float) = cx.windows().into_iter().find(|w| *w != main) else {
          return false;
        };
        let float_boxes = cx.ui_boxes(float).to_vec();
        // Inspector now shares Board's stack, and is the tab shown.
        let (Some(a), Some(target)) =
          (tab(&float_boxes, "Console"), panel(&boxes, "Inspector"))
        else {
          return false;
        };
        let a = centre(a);
        match cx.window_origin(main) {
          Some(m) => {
            // Near the left side of Inspector's stack. The floating
            // window follows the pointer there.
            let to = (
              m.0 + target.x + target.width * 0.1,
              m.1 + target.y + target.height / 2.0,
            );
            drag_on_screen(cx, float, a, to);
          },
          // The system does not say where windows are.
          None => {
            println!(
              "NOTE  window places are not known here; docking it directly"
            );
            dock.dock_floating(dock.layout().floating[0].id);
          },
        }
        true
      },
      // Hold Console's tab over the middle of Inspector: it tears off.
      Step::TearHold => match (from("Console"), zone("Inspector", 0.5, 0.5)) {
        (Some(a), Some(b)) => {
          self.held = Some((dock.layout(), b));
          let none = Modifiers::default();
          cx.pointer(main, PointerKind::Down, a.0, a.1, none);
          cx.pointer(main, PointerKind::Move, a.0 + 10.0, a.1, none);
          cx.pointer(main, PointerKind::Move, b.0, b.1, none);
          true
        },
        _ => false,
      },
      Step::TearEscape => {
        let Some((layout, b)) = self.held.take() else {
          return false;
        };
        self.before = Some(layout);
        cx.key(main, &KeyEvent::named(NamedKey::Escape));
        cx.pointer(main, PointerKind::Up, b.0, b.1, Modifiers::default());
        cx.request_redraw(main);
        true
      },
      Step::TearLetGo => match from("Console") {
        Some(a) => {
          drag(cx, main, a, (size.0 + 220.0, size.1 / 2.0));
          true
        },
        None => false,
      },
      Step::DockAgain => {
        let Some(float) = cx.windows().into_iter().find(|w| *w != main) else {
          return false;
        };
        let float_boxes = cx.ui_boxes(float).to_vec();
        let (Some(a), Some(target), Some(m)) = (
          tab(&float_boxes, "Console"),
          panel(&boxes, "Layers"),
          cx.window_origin(main),
        ) else {
          // Without window places, the tab's menu docks it in MenuDock.
          return cx.window_origin(main).is_none() && {
            dock.dock_floating(dock.layout().floating[0].id);
            true
          };
        };
        // The middle of Layers.
        let to = (
          m.0 + target.x + target.width / 2.0,
          m.1 + target.y + target.height / 2.0,
        );
        drag_on_screen(cx, float, centre(a), to)
      },
      Step::MenuFloat => {
        if self.before.is_none() {
          // First put focus on Console's tab.
          let Some(a) = from("Console") else {
            return false;
          };
          let none = Modifiers::default();
          cx.pointer(main, PointerKind::Down, a.0, a.1, none);
          cx.pointer(main, PointerKind::Up, a.0, a.1, none);
          self.before = Some(dock.layout());
          return false;
        }
        if !self.menu_open {
          cx.key(main, &shift_f10());
          self.menu_open = true;
          return false;
        }
        if !in_menu(cx, main) {
          return false;
        }
        self.menu_open = false;
        cx.key(main, &KeyEvent::named(NamedKey::Enter));
        true
      },
      // Left alone: `frame_presented` and `woke` measure it.
      Step::Idle => true,
      Step::MenuDock => {
        let Some(float) = cx.windows().into_iter().find(|w| *w != main) else {
          return false;
        };
        if self.menu_open {
          if !in_menu(cx, float) {
            return false;
          }
          self.menu_open = false;
          cx.key(float, &KeyEvent::named(NamedKey::Enter));
          return true;
        }
        let Some(a) = tab(cx.ui_boxes(float), "Console").map(centre) else {
          return false;
        };
        let none = Modifiers::default();
        cx.pointer(float, PointerKind::Down, a.0, a.1, none);
        cx.pointer(float, PointerKind::Up, a.0, a.1, none);
        cx.key(float, &shift_f10());
        self.menu_open = true;
        cx.request_redraw(float);
        false
      },
      Step::F6(_) => {
        cx.key(main, &KeyEvent::named(NamedKey::F6));
        true
      },
      Step::NextTab => {
        if self.before.is_none() {
          // First put focus in Inspector, which shares Board's stack.
          dock.focus_panel("inspector");
          self.before = Some(dock.layout());
          return false;
        }
        if cx
          .focused_element(main)
          .and_then(|e| e.label.clone())
          .as_deref()
          != Some("Name")
        {
          return false;
        }
        let mut e = KeyEvent::named(NamedKey::PageDown);
        e.modifiers = Modifiers { control: true, ..Modifiers::default() };
        cx.key(main, &e);
        true
      },
      Step::CloseTab => {
        if self.before.is_none() {
          self.before = Some(dock.layout());
          crate::new_note(dock);
          return false;
        }
        let button = boxes.iter().find(|b| {
          element(b).is_some_and(|e| {
            e.role == Role::Button
              && e
                .label
                .as_deref()
                .is_some_and(|l| l.contains("Note 1"))
          })
        });
        let Some((x, y)) = button.map(|b| centre(b.rect)) else {
          return false;
        };
        let none = Modifiers::default();
        cx.pointer(main, PointerKind::Down, x, y, none);
        cx.pointer(main, PointerKind::Up, x, y, none);
        true
      },
      Step::HiddenTab => {
        // More than fit beside Board, however wide it is.
        if self.before.is_none() {
          self.before = Some(dock.layout());
          for _ in 0..NOTES {
            crate::new_note(dock);
          }
          return false;
        }
        let none = Modifiers::default();
        let press = |cx: &mut Context<'_>, (x, y): (f32, f32)| {
          cx.pointer(main, PointerKind::Down, x, y, none);
          cx.pointer(main, PointerKind::Up, x, y, none);
        };
        let item = boxes.iter().find_map(|b| {
          let e = element(b).filter(|e| e.role == Role::MenuItem)?;
          Some((e.label.clone()?, centre(b.rect)))
        });
        if let Some((title, at)) = item {
          press(cx, at);
          self.picked = Some(title);
          return true;
        }
        // The only button that opens something.
        let button = boxes.iter().find(|b| {
          element(b)
            .is_some_and(|e| e.role == Role::Button && e.expanded.is_some())
        });
        if !self.menu_open
          && let Some(at) = button.map(|b| centre(b.rect))
        {
          press(cx, at);
          self.menu_open = true;
        }
        cx.request_redraw(main);
        false
      },
      Step::Saved => {
        cx.request_redraw(main);
        true
      },
    }
  }

  /// True once step `step` has done what it should.
  fn check(
    &mut self,
    cx: &mut Context<'_>,
    main: WindowId,
    step: Step,
  ) -> bool {
    let Some(dock) = DOCK.get() else {
      return false;
    };
    if let Some(wrong) = self.wrong_cursor.take() {
      println!("FAIL  {wrong}");
      cx.exit();
      return false;
    }
    let layout = dock.layout();
    match step {
      Step::Start => {
        layout == default_layout()
          && tab(cx.ui_boxes(main), "Inspector").is_some()
      },
      Step::DockLeft => {
        neighbours(&layout, "inspector", "board", Axis::Horizontal)
      },
      Step::DockRightEdge => match &layout.root {
        Some(Node::Split(s)) if s.axis() == Axis::Horizontal => matches!(
          s.parts().last(),
          Some((_, Node::Tabs(t))) if t.panels() == ["console"]
        ),
        _ => false,
      },
      Step::DockBottom => neighbours(&layout, "board", "files", Axis::Vertical),
      Step::DockTop => neighbours(&layout, "layers", "console", Axis::Vertical),
      Step::DockAsTab => {
        matches!((layout.find("board"), layout.find("inspector")), (Some((a, _)), Some((b, _))) if a == b)
      },
      // The desktop gives the drag its cursor after each batch of events.
      Step::HoldTab => {
        cx.dragging() && cursor(cx, main) == Some(CursorIcon::Grabbing)
      },
      Step::EscapeCancels => {
        !cx.dragging() && Some(&layout) == self.before.as_ref()
      },
      Step::Resize => {
        let before = self.before.as_ref().and_then(root_share);
        let after = root_share(&layout);
        matches!((before, after), (Some(b), Some(a)) if a > b + 0.02)
      },
      Step::Float => {
        let floats = layout
          .floating
          .iter()
          .any(|f| f.tabs.panels() == ["console"]);
        let window = cx.windows().into_iter().find(|w| *w != main);
        floats
          && window.is_some_and(|w| {
            cx.window_title(w).as_deref() == Some("Console")
              && tab(cx.ui_boxes(w), "Console").is_some()
          })
      },
      Step::DragBack => {
        layout.floating.is_empty()
          && neighbours(&layout, "console", "inspector", Axis::Horizontal)
          && cx.window_count() == 1
      },
      Step::TearHold => {
        let torn = layout
          .floating
          .iter()
          .any(|f| f.tabs.panels() == ["console"]);
        cx.dragging() && torn && cx.window_count() == 2
      },
      Step::TearEscape => {
        !cx.dragging()
          && Some(&layout) == self.before.as_ref()
          && cx.window_count() == 1
      },
      Step::TearLetGo => {
        let floats = layout
          .floating
          .iter()
          .any(|f| f.tabs.panels() == ["console"]);
        !cx.dragging() && floats && cx.window_count() == 2
      },
      Step::DockAgain => {
        let together = matches!(
          (layout.find("console"), layout.find("layers")),
          (Some((a, _)), Some((b, _))) if a == b
        );
        layout.floating.is_empty()
          && (together || cx.window_origin(main).is_none())
          && cx.window_count() == 1
      },
      Step::MenuFloat => {
        let floats = layout
          .floating
          .iter()
          .any(|f| f.tabs.panels() == ["console"]);
        floats && cx.window_count() == 2
      },
      Step::Idle => true,
      Step::MenuDock => {
        layout.floating.is_empty()
          && layout.find("console").is_some()
          && cx.window_count() == 1
      },
      Step::F6(n) => {
        let Some(name) = focus_name(cx, main) else {
          return false;
        };
        let stacks = layout.stacks().len();
        if n < stacks {
          if self.visited.contains(&name) {
            println!(
              "FAIL  F6 came back to {name} too soon: {:?}",
              self.visited
            );
            cx.exit();
            return false;
          }
          self.visited.push(name);
          true
        } else {
          // Then round from the first again.
          let first = self.visited.get(n - stacks).cloned();
          if Some(&name) != first.as_ref() {
            println!("FAIL  F6 went to {name}, not back to {first:?}");
            cx.exit();
            return false;
          }
          true
        }
      },
      Step::NextTab => {
        let shown = layout.find("board").and_then(|(at, _)| {
          layout
            .tabs(&at)
            .map(|t| t.active_panel().to_string())
        });
        shown.as_deref() == Some("board")
          && cx
            .focused_element(main)
            .and_then(|e| e.label.clone())
            .as_deref()
            == Some("Board")
      },
      Step::CloseTab => {
        layout.find("note-1").is_none()
          && tab(cx.ui_boxes(main), "Note 1").is_none()
          && self
            .before
            .as_ref()
            .is_some_and(|b| b.panels() == layout.panels())
      },
      Step::HiddenTab => {
        let boxes = cx.ui_boxes(main);
        let Some(title) = &self.picked else {
          return false;
        };
        // Its panel is shown, and its tab is inside a tab bar.
        panel(boxes, title).is_some()
          && tab(boxes, title).is_some_and(|t| {
            boxes
              .iter()
              .filter(|b| element(b).is_some_and(|e| e.role == Role::TabList))
              .any(|b| {
                t.x >= b.rect.x - 0.5
                  && t.x + t.width <= b.rect.x + b.rect.width + 0.5
                  && t.y >= b.rect.y - 0.5
                  && t.y + t.height <= b.rect.y + b.rect.height + 0.5
              })
          })
      },
      Step::Saved => {
        let Ok(text) = std::fs::read_to_string(&self.file) else {
          return false;
        };
        DockLayout::from_text(&text)
          .is_ok_and(|saved| saved.to_text() == layout.to_text())
      },
    }
  }

  /// Leaves the windows alone: asks for no frame, and wakes after a while
  /// to see whether any came.
  fn leave_alone(
    &mut self,
    cx: &mut Context<'_>,
  ) {
    self.idle = Some(
      cx.windows()
        .into_iter()
        .map(|w| (w, cx.window_stats(w).map_or(0, |s| s.redraws)))
        .collect(),
    );
    cx.wake_after(IDLE);
  }
}

impl Application for Test {
  fn started(
    &mut self,
    cx: &mut Context<'_>,
  ) {
    let _ = std::fs::remove_file(&self.file);
    let file = Some(self.file.clone());
    let options = WindowOptions::new("Docking self-test")
      .with_size(dovetail::Size::new(900.0, 640.0));
    match cx.open_ui_window(options, ui! { crate::App { file: file } }) {
      Ok(id) => self.main = Some(id),
      Err(e) => {
        println!("FAIL  could not open the window: {e}");
        cx.exit();
      },
    }
    cx.wake_after(TIMEOUT);
    self.deadline = Some(dovetail::now() + TIMEOUT);
  }

  fn draw(
    &mut self,
    _: &mut Context<'_>,
    _: WindowId,
    _: &mut Frame,
  ) {
  }

  fn frame_presented(
    &mut self,
    cx: &mut Context<'_>,
    _: WindowId,
  ) {
    let Some(main) = self.main else {
      return;
    };
    let Some(&step) = self.steps.get(self.at) else {
      return;
    };
    if self.acted {
      if !self.check(cx, main, step) {
        // Look again at the next frame. What a step waits for may change
        // with no frame of its own, as a floating window closes just after
        // the frame that docked its panel.
        cx.request_redraw(main);
        return;
      }
      println!("PASS  {}", step.says());
      self.at += 1;
      self.acted = false;
      self.before = None;
      let Some(&next) = self.steps.get(self.at) else {
        PASSED.store(true, Ordering::Relaxed);
        println!(
          "PASS  docking by drag and drop, resizing, floating, keys and saving work"
        );
        let _ = std::fs::remove_file(&self.file);
        cx.close_window(main);
        return;
      };
      let _ = next;
    }
    let step = self.steps[self.at];
    if step == Step::Idle {
      if self.idle.is_none() {
        self.leave_alone(cx);
      }
      return;
    }
    // Either way there is a frame to look at next: to check the step, or
    // to try it again when it was not ready.
    self.acted = self.act(cx, main, step);
    cx.request_redraw(main);
  }

  fn woke(
    &mut self,
    cx: &mut Context<'_>,
  ) {
    if let (Some(before), Some(main)) = (self.idle.take(), self.main) {
      let drawn: Vec<String> = before
        .iter()
        .filter_map(|&(w, at)| {
          let now = cx.window_stats(w)?.redraws;
          (now > at).then(|| {
            let title = cx.window_title(w).unwrap_or_default();
            format!("{title:?} drew {} times", now - at)
          })
        })
        .collect();
      if !drawn.is_empty() {
        self.restless += 1;
        if self.restless < IDLE_TRIES {
          self.leave_alone(cx);
          return;
        }
        println!("FAIL  {}: {}", Step::Idle.says(), drawn.join(", "));
        cx.exit();
        return;
      }
      if let Some(deadline) = self.deadline {
        cx.wake_after(deadline.saturating_duration_since(dovetail::now()));
      }
      println!("PASS  {}", Step::Idle.says());
      self.at += 1;
      self.acted = false;
      cx.request_redraw(main);
      return;
    }
    let waiting = self
      .steps
      .get(self.at)
      .map_or_else(String::new, |s| s.says());
    println!("FAIL  timed out waiting for: {waiting}");
    if let Some(dock) = DOCK.get() {
      println!("      the layout is:\n{}", dock.layout().to_text());
    }
    // Which windows are open, and what they have received, so a wait in
    // vain says whether a window did not close or did not draw. While it
    // waits, the test asks the main window for a frame after each one, so
    // its redraws are the test's own: "Left alone" checks the windows'.
    println!(
      "      (the test asks for a frame after each frame while it waits, \
       so these redraws include its own)"
    );
    for w in cx.windows() {
      let title = cx.window_title(w).unwrap_or_default();
      let waiting = cx.ui_session(w).is_some_and(|s| s.needs_update());
      match cx.window_stats(w) {
        Some(s) => println!(
          "      window {title:?}: {} redraw requests, {} frames shown, {} \
           skipped, hidden {:?}, focused {:?}, changes waiting {waiting}",
          s.redraws, s.presented, s.skipped, s.occluded, s.focused
        ),
        None => println!("      window {title:?}"),
      }
    }
    cx.exit();
  }
}

static PASSED: AtomicBool = AtomicBool::new(false);

/// How long the whole test may take.
const TIMEOUT: Duration = Duration::from_secs(30);

/// How many notes are opened so that some tabs do not fit.
const NOTES: usize = 15;

/// How long the windows are left alone to see whether they draw.
const IDLE: Duration = Duration::from_secs(1);

/// How many times they are left alone before one that still draws fails.
/// The first time or two, a window that has just opened may still draw as
/// the system shows it and moves the keyboard to it.
const IDLE_TRIES: u32 = 5;

pub fn run() -> ExitCode {
  let file = std::env::temp_dir().join(format!(
    "dovetail-docking-self-test-{}.txt",
    std::process::id()
  ));
  let mut steps = vec![
    Step::Start,
    Step::DockLeft,
    Step::DockRightEdge,
    Step::DockBottom,
    Step::DockTop,
    Step::DockAsTab,
    Step::HoldTab,
    Step::EscapeCancels,
    Step::Resize,
    Step::Float,
    Step::DragBack,
    Step::TearHold,
    Step::TearEscape,
    Step::TearLetGo,
    Step::DockAgain,
    Step::MenuFloat,
    Step::Idle,
    Step::MenuDock,
  ];
  // The layout then has three or four stacks: one F6 for each, then round
  // to the first again.
  steps.extend((0..5).map(Step::F6));
  steps.extend([
    Step::NextTab,
    Step::CloseTab,
    Step::HiddenTab,
    Step::Saved,
  ]);
  let test = Test {
    file,
    main: None,
    steps,
    at: 0,
    acted: false,
    before: None,
    visited: Vec::new(),
    wrong_cursor: None,
    held: None,
    menu_open: false,
    picked: None,
    deadline: None,
    idle: None,
    restless: 0,
  };
  match dovetail::desktop::run(test) {
    Ok(()) if PASSED.load(Ordering::Relaxed) => ExitCode::SUCCESS,
    Ok(()) => ExitCode::FAILURE,
    Err(e) => {
      eprintln!("docking: {e}");
      ExitCode::FAILURE
    },
  }
}
