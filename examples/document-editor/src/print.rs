//! The board on paper (M24): one page with the board's name, the board
//! drawn to fit, and a scale. Print and Save as PDF draw it when they run,
//! so they show the board as it is then.

use dovetail::Color;
use dovetail::documents::Document;
use dovetail::image::path::Cap;
use dovetail::layout::TextStyle;
use dovetail::print::{
  PageCanvas, PageSetup, Pages, circle_path, line_path, rect_path, stroke_of,
};
use dovetail::theme::ThemeData;

use crate::board::{Board, Kind};

/// Paper is white, so the board is drawn as a drawing, not as a photo:
/// copper in a deep orange, the board's edge in green.
const COPPER: u32 = 0xb8642a;
const VIA: u32 = 0x6b6f76;
const EDGE: u32 = 0x2f7d4a;

/// The board's pages: one, the board fitted to the paper.
pub struct BoardPages {
  /// The document, read when the page is drawn.
  pub doc: Document<Board>,
}

impl Pages for BoardPages {
  fn count(
    &self,
    _setup: &PageSetup,
  ) -> usize {
    1
  }

  fn draw(
    &self,
    _index: usize,
    setup: &PageSetup,
    canvas: &mut PageCanvas,
  ) {
    draw_board(&self.doc.get(), &self.doc.file().name(), setup, canvas);
  }

  /// A large board is drawn while the window goes on working.
  fn for_task(&self) -> Option<Box<dyn Pages + Send>> {
    Some(Box::new(BoardCopy {
      board: self.doc.get(),
      name: self.doc.file().name(),
    }))
  }
}

/// The board and its name as they were when Save as PDF was chosen, drawn
/// on the task's thread.
struct BoardCopy {
  board: Board,
  name: String,
}

impl Pages for BoardCopy {
  fn count(
    &self,
    _setup: &PageSetup,
  ) -> usize {
    1
  }

  fn draw(
    &self,
    _index: usize,
    setup: &PageSetup,
    canvas: &mut PageCanvas,
  ) {
    draw_board(&self.board, &self.name, setup, canvas);
  }
}

/// Draws `board`, called `name`, on one page.
pub fn draw_board(
  board: &Board,
  name: &str,
  setup: &PageSetup,
  canvas: &mut PageCanvas,
) {
  let ink = ThemeData::light().colors;
  let area = setup.content();
  let title = TextStyle::from(16.0);
  canvas.text(name, (area.x, area.y + 16.0), title, ink.on_surface);
  let small = TextStyle::from(9.0);

  // The board, as large as fits under the title, in points per mm.
  let (w, h) = board.size;
  let room = (area.width, area.height - 60.0);
  let scale = (room.0 / w).min(room.1 / h);
  let origin = (area.x + (room.0 - w * scale) / 2.0, area.y + 30.0);
  let at = |(x, y): (f32, f32)| (origin.0 + x * scale, origin.1 + y * scale);
  let edge =
    dovetail::layout::Rect::new(origin.0, origin.1, w * scale, h * scale);
  canvas.stroke(rect_path(edge), 1.0, Color::hex(EDGE));
  for shape in &board.shapes {
    match shape.kind {
      Kind::Pad { centre, size } => {
        let (x, y) = at((centre.0 - size.0 / 2.0, centre.1 - size.1 / 2.0));
        let r =
          dovetail::layout::Rect::new(x, y, size.0 * scale, size.1 * scale);
        canvas.fill_rect(r, Color::hex(COPPER));
      },
      Kind::Via { centre, diameter } => {
        canvas.fill(
          circle_path(at(centre), diameter / 2.0 * scale),
          Color::hex(VIA),
        );
      },
      Kind::Trace { from, to, width } => {
        let mut stroke = stroke_of(width * scale);
        stroke.cap = Cap::Round;
        canvas.stroke_with(
          line_path(at(from), at(to)),
          stroke,
          Color::hex(COPPER),
        );
      },
    }
  }
  let bottom = origin.1 + h * scale;
  for shape in &board.shapes {
    if let Kind::Pad { centre, size } = shape.kind {
      let (x, y) = at((centre.0 + size.0 / 2.0, centre.1));
      canvas.text(
        &shape.name,
        (x + 2.0, y + 3.0),
        small,
        ink.on_surface_variant,
      );
    }
  }
  canvas.text(
    &format!(
      "{} × {} mm, {} shapes",
      crate::board::num(w),
      crate::board::num(h),
      board.shapes.len()
    ),
    (area.x, bottom + 20.0),
    small,
    ink.on_surface_variant,
  );
}
