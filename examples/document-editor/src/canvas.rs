//! The board on a GPU canvas (M09): select with clicks and a box, pan,
//! zoom, and move the selection with the arrow keys.

use std::rc::Rc;

use dovetail::controls::{Camera, SelectionBox};
use dovetail::locale::tr;
use dovetail::prelude::*;
use dovetail::{
  CursorIcon, Element, ElementKind, KeyCode, KeyHandler, Length, NamedKey,
  PointerButton, PointerHandler, PointerKind, Role, Size, Style, WheelSource,
};

use crate::Editor;
use crate::render::{BoardPainter, ShapeRenderer};

/// Space round the board when it is fitted to the canvas, in pixels.
pub const MARGIN: f32 = 24.0;
/// How far the pointer may move and still count as a click, in pixels.
const SLOP: f32 = 4.0;
/// How far an arrow key moves the selection, in millimetres.
pub const NUDGE: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
  /// Selecting: where the main button went down and where it is now, in
  /// canvas pixels, and whether to add to the selection.
  Select { area: SelectionBox, adding: bool },
  /// Panning with the middle or right button: where the pointer was.
  Pan { last: (f32, f32) },
}

/// The camera that shows the whole board, centred, in a canvas of `size`.
pub fn fitted(
  board: (f32, f32),
  size: (f32, f32),
) -> Camera {
  Camera::fit(Rect::new(0.0, 0.0, board.0, board.1), size, MARGIN)
}

/// The board, filling its panel.
///
/// - Click a shape to select it; Shift+click adds or removes it.
/// - Drag a box with the main button to select what it touches; with
///   Shift, to add.
/// - Drag with the middle or right button to pan; turn the wheel or
///   pinch to zoom about the pointer.
/// - The arrow keys move the selection by half a millimetre, as one step
///   that Undo takes back; with nothing selected, they pan.
/// - Escape selects nothing.
#[component]
pub fn BoardCanvas(editor: Editor) -> View {
  let renderer = use_state(|| Rc::new(ShapeRenderer::default())).get();
  let drag = use_state(|| None::<Drag>);
  let doc = editor.doc;
  let camera = editor.camera();

  let pointer = PointerHandler::new(move |e| {
    let at = (e.x, e.y);
    match (e.kind, e.button) {
      (PointerKind::Down, PointerButton::Primary) => {
        drag.set(Some(Drag::Select {
          area: SelectionBox { start: at.into(), end: at.into() },
          adding: e.modifiers.shift,
        }))
      },
      (PointerKind::Down, _) => drag.set(Some(Drag::Pan { last: at })),
      (PointerKind::Move, _) => match drag.get() {
        Some(Drag::Select { area, adding }) => drag.set(Some(Drag::Select {
          area: SelectionBox { start: area.start, end: at.into() },
          adding,
        })),
        Some(Drag::Pan { last }) => {
          editor.set_camera(
            editor
              .camera()
              .pan((at.0 - last.0, at.1 - last.1)),
          );
          drag.set(Some(Drag::Pan { last: at }));
        },
        None => {},
      },
      (PointerKind::Up, _) => {
        if let Some(Drag::Select { area, adding }) = drag.get() {
          let area = SelectionBox { start: area.start, end: at.into() };
          let c = editor.camera();
          let board = doc.get();
          if area.is_click(SLOP) {
            let hit = board.shape_at(c.to_world(at).into(), SLOP / c.zoom);
            editor.select(hit.into_iter().collect(), adding, adding);
          } else {
            let r = area.rect();
            let a = c.to_world(r.origin());
            let b = c.to_world((r.right(), r.bottom()));
            editor.select(board.shapes_in((a.x, a.y, b.x, b.y)), adding, false);
          }
        }
        drag.set(None);
      },
    }
  });

  let wheel = Callback::new(move |e: dovetail::WheelEvent| {
    let c = editor.camera();
    editor.set_camera(
      if e.source == WheelSource::Notches
        || e.modifiers.control
        || e.modifiers.meta
      {
        c.zoom_at((e.x, e.y), Camera::wheel_factor(e.dy))
      } else {
        c.pan((-e.dx, -e.dy))
      },
    );
  });

  let keys = KeyHandler::new(move |e| {
    let step = match &e.key {
      KeyCode::Named(NamedKey::ArrowLeft) => (-1.0, 0.0),
      KeyCode::Named(NamedKey::ArrowRight) => (1.0, 0.0),
      KeyCode::Named(NamedKey::ArrowUp) => (0.0, -1.0),
      KeyCode::Named(NamedKey::ArrowDown) => (0.0, 1.0),
      KeyCode::Named(NamedKey::Escape) => {
        drag.set(None);
        editor.select(Vec::new(), false, false);
        return true;
      },
      _ => return false,
    };
    if editor.selection().is_empty() {
      // Nothing to move: the view moves instead, a screenful at a time
      // in eighths.
      let (w, h) = editor.canvas_size.get();
      editor.set_camera(
        editor
          .camera()
          .pan((-step.0 * w / 8.0, -step.1 * h / 8.0)),
      );
    } else {
      editor.nudge((step.0 * NUDGE, step.1 * NUDGE));
    }
    true
  });

  let board = doc.get();
  let chosen = editor.selection();
  let mut selected = vec![false; board.shapes.len()];
  for &i in &chosen {
    selected[i] = true;
  }
  let selecting = match drag.get() {
    Some(Drag::Select { area, .. }) if !area.is_click(SLOP) => {
      let r = area.rect();
      let a = camera.to_world(r.origin());
      let b = camera.to_world((r.right(), r.bottom()));
      Some((a.x, a.y, b.x, b.y))
    },
    _ => None,
  };
  let panning = matches!(drag.get(), Some(Drag::Pan { .. }));
  let label = tr!(
    "board-label",
    shapes = board.shapes.len(),
    selected = editor.selection_text()
  );
  let painter = BoardPainter {
    renderer,
    board: Rc::new(board),
    selected: Rc::new(selected),
    camera,
    selecting,
  };
  Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fill,
      height: Length::Fill,
      background: Color::hex(0x10141a),
      clip: true,
      ..Style::default()
    })
    .role(Role::Canvas)
    .label(label)
    .focusable(true)
    // The closed hand while it pans; the arrow otherwise (M32).
    .cursor(if panning {
      CursorIcon::Grabbing
    } else {
      CursorIcon::Default
    })
    .on_size(Callback::new(move |s: Size| {
      editor.canvas_size.set((s.width, s.height))
    }))
    .on_pointer(pointer)
    .on_wheel(wheel)
    .on_key(keys)
    .canvas(dovetail::render::canvas(painter))
    .into()
}
