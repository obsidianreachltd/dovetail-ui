//! The document: a board with pads, vias and traces, its file, and finding
//! shapes by point and by box. World units are millimetres.

use dovetail::documents::DocumentKind;

/// What a shape is, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
  /// A rectangle: its centre and its size.
  Pad { centre: (f32, f32), size: (f32, f32) },
  /// A circle: its centre and diameter.
  Via { centre: (f32, f32), diameter: f32 },
  /// A line with round ends: its ends and its width.
  Trace {
    from: (f32, f32),
    to: (f32, f32),
    width: f32,
  },
}

/// One shape on the board.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
  /// Its name, such as "P3". It is one word.
  pub name: String,
  /// Its geometry.
  pub kind: Kind,
}

impl Shape {
  /// The word for its kind, as in the file.
  pub fn kind_word(&self) -> &'static str {
    match self.kind {
      Kind::Pad { .. } => "pad",
      Kind::Via { .. } => "via",
      Kind::Trace { .. } => "trace",
    }
  }

  /// Its position: a pad's or via's centre, or a trace's first end.
  pub fn position(&self) -> (f32, f32) {
    match self.kind {
      Kind::Pad { centre, .. } | Kind::Via { centre, .. } => centre,
      Kind::Trace { from, .. } => from,
    }
  }

  /// Moves it so its position is `to`. A trace moves both ends.
  pub fn move_to(
    &mut self,
    to: (f32, f32),
  ) {
    match &mut self.kind {
      Kind::Pad { centre, .. } | Kind::Via { centre, .. } => *centre = to,
      Kind::Trace { from, to: end, .. } => {
        let d = (to.0 - from.0, to.1 - from.1);
        *from = to;
        *end = (end.0 + d.0, end.1 + d.1);
      },
    }
  }

  /// Its bounding box: `(x0, y0, x1, y1)`.
  pub fn bounds(&self) -> (f32, f32, f32, f32) {
    match self.kind {
      Kind::Pad { centre: (x, y), size: (w, h) } => {
        (x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0)
      },
      Kind::Via { centre: (x, y), diameter: d } => {
        (x - d / 2.0, y - d / 2.0, x + d / 2.0, y + d / 2.0)
      },
      Kind::Trace { from, to, width } => (
        from.0.min(to.0) - width / 2.0,
        from.1.min(to.1) - width / 2.0,
        from.0.max(to.0) + width / 2.0,
        from.1.max(to.1) + width / 2.0,
      ),
    }
  }

  /// How far a world point is outside the shape: negative inside.
  pub fn distance(
    &self,
    (px, py): (f32, f32),
  ) -> f32 {
    match self.kind {
      Kind::Pad { centre: (x, y), size: (w, h) } => {
        let q = ((px - x).abs() - w / 2.0, (py - y).abs() - h / 2.0);
        let outside = (q.0.max(0.0).powi(2) + q.1.max(0.0).powi(2)).sqrt();
        outside + q.0.max(q.1).min(0.0)
      },
      Kind::Via { centre: (x, y), diameter } => {
        ((px - x).powi(2) + (py - y).powi(2)).sqrt() - diameter / 2.0
      },
      Kind::Trace { from: a, to: b, width } => {
        let (pa, ba) = ((px - a.0, py - a.1), (b.0 - a.0, b.1 - a.1));
        let h = ((pa.0 * ba.0 + pa.1 * ba.1)
          / (ba.0 * ba.0 + ba.1 * ba.1).max(1e-9))
        .clamp(0.0, 1.0);
        ((pa.0 - ba.0 * h).powi(2) + (pa.1 - ba.1 * h).powi(2)).sqrt()
          - width / 2.0
      },
    }
  }
}

/// The document: the board's size and its shapes, drawn in order, later
/// ones on top.
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
  /// Width and height in millimetres.
  pub size: (f32, f32),
  /// The shapes.
  pub shapes: Vec<Shape>,
}

impl Default for Board {
  fn default() -> Self {
    Board { size: (60.0, 40.0), shapes: Vec::new() }
  }
}

const HEADER: &str = "dovetail-pcb 1";

/// Numbers in the file: no more decimals than needed.
pub(crate) fn num(v: f32) -> String {
  let text = format!("{v:.3}");
  text
    .trim_end_matches('0')
    .trim_end_matches('.')
    .to_owned()
}

impl Board {
  /// A large board of `count` shapes, for measuring. It is made of cells
  /// 8 by 6 mm, 50 to a row, each with two pads, the trace between them, a
  /// trace down from the second pad, and a via at its end. A count that is
  /// not a multiple of 5 leaves the last cell part-made.
  pub fn large(count: usize) -> Board {
    let cells = count.div_ceil(5);
    let rows = cells.div_ceil(50);
    let mut board = Board {
      size: (400.0, 6.0 * rows.max(1) as f32),
      shapes: Vec::with_capacity(count),
    };
    let (mut pads, mut traces, mut vias) = (0, 0, 0);
    for i in 0..count {
      let cell = i / 5;
      let x = 8.0 * (cell % 50) as f32;
      let y = 6.0 * (cell / 50) as f32;
      let (prefix, n, kind) = match i % 5 {
        0 | 1 => {
          pads += 1;
          let left = if i % 5 == 0 { 1.5 } else { 6.5 };
          (
            "P",
            pads,
            Kind::Pad {
              centre: (x + left, y + 1.5),
              size: (2.0, 1.5),
            },
          )
        },
        2 => {
          traces += 1;
          let kind = Kind::Trace {
            from: (x + 2.5, y + 1.5),
            to: (x + 5.5, y + 1.5),
            width: 0.4,
          };
          ("T", traces, kind)
        },
        3 => {
          traces += 1;
          let kind = Kind::Trace {
            from: (x + 6.5, y + 2.25),
            to: (x + 6.5, y + 4.5),
            width: 0.4,
          };
          ("T", traces, kind)
        },
        _ => {
          vias += 1;
          (
            "V",
            vias,
            Kind::Via {
              centre: (x + 6.5, y + 4.5),
              diameter: 1.0,
            },
          )
        },
      };
      board
        .shapes
        .push(Shape { name: format!("{prefix}{n}"), kind });
    }
    board
  }

  /// A small board to start with: a chip's pads, a connector's pads, the
  /// traces between them, and two vias.
  pub fn sample() -> Board {
    let mut shapes = Vec::new();
    for i in 0..4 {
      let y = 12.0 + i as f32 * 5.0;
      shapes.push(Shape {
        name: format!("P{}", i + 1),
        kind: Kind::Pad { centre: (15.0, y), size: (3.0, 2.0) },
      });
      shapes.push(Shape {
        name: format!("P{}", i + 5),
        kind: Kind::Pad { centre: (45.0, y), size: (3.0, 2.0) },
      });
      shapes.push(Shape {
        name: format!("T{}", i + 1),
        kind: Kind::Trace {
          from: (16.5, y),
          to: (43.5, y),
          width: 0.6,
        },
      });
    }
    for (i, x) in [8.0, 52.0].into_iter().enumerate() {
      shapes.push(Shape {
        name: format!("V{}", i + 1),
        kind: Kind::Via { centre: (x, 34.0), diameter: 2.0 },
      });
    }
    Board { size: (60.0, 40.0), shapes }
  }

  /// The topmost shape at a world point, allowing `slop` world units
  /// round thin shapes.
  pub fn shape_at(
    &self,
    point: (f32, f32),
    slop: f32,
  ) -> Option<usize> {
    (0..self.shapes.len())
      .rev()
      .find(|&i| self.shapes[i].distance(point) <= slop)
  }

  /// The shapes whose bounds touch the world rectangle `(x0, y0, x1, y1)`.
  pub fn shapes_in(
    &self,
    (x0, y0, x1, y1): (f32, f32, f32, f32),
  ) -> Vec<usize> {
    (0..self.shapes.len())
      .filter(|&i| {
        let (a0, b0, a1, b1) = self.shapes[i].bounds();
        a0 <= x1 && a1 >= x0 && b0 <= y1 && b1 >= y0
      })
      .collect()
  }

  /// A name not yet used, made from `prefix` and the next number.
  pub fn next_name(
    &self,
    prefix: &str,
  ) -> String {
    let n = self
      .shapes
      .iter()
      .filter_map(|s| s.name.strip_prefix(prefix)?.parse::<u32>().ok())
      .max()
      .unwrap_or(0);
    format!("{prefix}{}", n + 1)
  }

  /// The board's file: a header, the board's size, then a line for each
  /// shape:
  ///
  /// ```text
  /// dovetail-pcb 1
  /// board 60 40
  /// pad P1 15 12 3 2
  /// via V1 8 34 2
  /// trace T1 16.5 12 43.5 12 0.6
  /// ```
  pub fn to_text(&self) -> String {
    let mut text = format!(
      "{HEADER}\nboard {} {}\n",
      num(self.size.0),
      num(self.size.1)
    );
    for s in &self.shapes {
      let numbers: Vec<f32> = match s.kind {
        Kind::Pad { centre, size } => vec![centre.0, centre.1, size.0, size.1],
        Kind::Via { centre, diameter } => vec![centre.0, centre.1, diameter],
        Kind::Trace { from, to, width } => {
          vec![from.0, from.1, to.0, to.1, width]
        },
      };
      let numbers: Vec<String> = numbers.into_iter().map(num).collect();
      text.push_str(&format!(
        "{} {} {}\n",
        s.kind_word(),
        s.name,
        numbers.join(" ")
      ));
    }
    text
  }

  /// Reads a board's file.
  ///
  /// # Errors
  ///
  /// When it is not a board's file, or a line cannot be read; the message
  /// names the line.
  pub fn from_text(text: &str) -> Result<Board, String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some(HEADER) {
      return Err("this is not a board file".into());
    }
    let mut board = Board { size: (60.0, 40.0), shapes: Vec::new() };
    for (n, line) in lines.enumerate() {
      let at = n + 2;
      let words: Vec<&str> = line.split_whitespace().collect();
      let Some((&word, rest)) = words.split_first() else {
        continue;
      };
      let numbers = |from: usize, count: usize| -> Result<Vec<f32>, String> {
        let values = rest
          .get(from..)
          .filter(|v| v.len() == count)
          .ok_or_else(|| format!("line {at}: expected {count} numbers"))?;
        values
          .iter()
          .map(|v| {
            v.parse::<f32>()
              .ok()
              .filter(|v| v.is_finite())
              .ok_or_else(|| format!("line {at}: {v} is not a number"))
          })
          .collect()
      };
      if word == "board" {
        let v = numbers(0, 2)?;
        board.size = (v[0], v[1]);
        continue;
      }
      let name = rest
        .first()
        .ok_or_else(|| format!("line {at}: the shape has no name"))?
        .to_string();
      let kind = match word {
        "pad" => {
          let v = numbers(1, 4)?;
          Kind::Pad { centre: (v[0], v[1]), size: (v[2], v[3]) }
        },
        "via" => {
          let v = numbers(1, 3)?;
          Kind::Via { centre: (v[0], v[1]), diameter: v[2] }
        },
        "trace" => {
          let v = numbers(1, 5)?;
          Kind::Trace {
            from: (v[0], v[1]),
            to: (v[2], v[3]),
            width: v[4],
          }
        },
        other => return Err(format!("line {at}: {other} is not a shape")),
      };
      board.shapes.push(Shape { name, kind });
    }
    Ok(board)
  }
}

/// The kind of document: boards in `.dpcb` files.
pub fn kind() -> DocumentKind<Board> {
  DocumentKind::new(
    "Circuit board",
    &["dpcb"],
    Board::sample,
    |b: &Board| b.to_text().into_bytes(),
    |bytes| {
      let text = std::str::from_utf8(bytes)
        .map_err(|_| "the file is not text".to_owned())?;
      Board::from_text(text)
    },
  )
  // A large board is saved on a task, so the window goes on working.
  .for_task(|b| {
    let board = b.clone();
    move || board.to_text().into_bytes()
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_large_board_has_its_count_and_comes_back_from_its_file() {
    let board = Board::large(10_000);
    assert_eq!(board.shapes.len(), 10_000);
    assert_eq!(board.size, (400.0, 240.0));
    assert!(crate::check::problems(&board).is_empty());
    assert_eq!(Board::from_text(&board.to_text()), Ok(board));
  }

  /// `sample.dpcb`, which packaging hands to the installed editor, is
  /// the sample board. `SAMPLE=write` writes it again.
  #[test]
  fn the_sample_file_is_the_sample_board() {
    let path =
      std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample.dpcb");
    let text = Board::sample().to_text();
    if std::env::var_os("SAMPLE").is_some_and(|v| v == "write") {
      std::fs::write(&path, &text).expect("sample.dpcb is written");
    }
    let file = std::fs::read_to_string(&path).expect("sample.dpcb");
    assert_eq!(file.replace("\r\n", "\n"), text);
  }

  #[test]
  fn a_board_comes_back_from_its_file() {
    let board = Board::sample();
    let text = board.to_text();
    assert!(
      text.starts_with("dovetail-pcb 1\nboard 60 40\npad P1 15 12 3 2\n")
    );
    assert_eq!(Board::from_text(&text), Ok(board));
  }

  #[test]
  fn a_bad_file_says_which_line() {
    assert!(Board::from_text("hello").is_err());
    let bad = "dovetail-pcb 1\nboard 60 40\npad P1 1 2 3\n";
    assert_eq!(
      Board::from_text(bad),
      Err("line 3: expected 4 numbers".to_owned())
    );
    let bad = "dovetail-pcb 1\nvia V1 1 x 2\n";
    assert_eq!(
      Board::from_text(bad),
      Err("line 2: x is not a number".to_owned())
    );
  }

  #[test]
  fn shapes_are_found_by_point_and_by_box() {
    let b = Board::sample();
    let pad = b.shape_at((15.0, 12.0), 0.0).unwrap();
    assert_eq!(b.shapes[pad].name, "P1");
    assert_eq!(b.shape_at((30.0, 2.0), 0.0), None);
    // The trace between P1 and P5.
    let trace = b.shape_at((30.0, 12.1), 0.0).unwrap();
    assert_eq!(b.shapes[trace].name, "T1");
    // A box round the left column catches its four pads and the traces'
    // ends.
    let found = b.shapes_in((13.0, 10.0, 17.0, 30.0));
    let names: Vec<&str> = found
      .iter()
      .map(|&i| b.shapes[i].name.as_str())
      .collect();
    assert_eq!(
      names,
      [
        "P1", "T1", "P2", "T2", "P3", "T3", "P4", "T4"
      ]
    );
  }

  #[test]
  fn moving_a_trace_moves_both_ends() {
    let mut t = Shape {
      name: "T1".into(),
      kind: Kind::Trace {
        from: (0.0, 0.0),
        to: (10.0, 0.0),
        width: 1.0,
      },
    };
    t.move_to((5.0, 5.0));
    assert_eq!(
      t.kind,
      Kind::Trace {
        from: (5.0, 5.0),
        to: (15.0, 5.0),
        width: 1.0
      }
    );
  }

  #[test]
  fn new_names_follow_the_highest() {
    let b = Board::sample();
    assert_eq!(b.next_name("P"), "P9");
    assert_eq!(b.next_name("V"), "V3");
  }
}
