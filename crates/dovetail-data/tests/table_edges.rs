//! M32 step 7: a column header's edge shows a double arrow, and a
//! double-click there fits the column to its header and the rows shown.

extern crate dovetail_core as dovetail;

use std::cell::RefCell;

use dovetail::{CursorIcon, Point, Role, View, use_state};
use dovetail_data::{
  DataTable, RowState, Selection, SelectionMode, TableColumn,
};
use dovetail_macros::{component, ui};
use dovetail_testing::{TestUi, role};

thread_local! {
  static WIDTHS: RefCell<Vec<(usize, f32)>> = const { RefCell::new(Vec::new()) };
}

/// A short "Name" column, 60 wide, whose cells are long, and a "Size"
/// column, 300 wide, whose cells are short.
#[component]
fn Files() -> View {
  let selection = use_state(|| Selection::new(SelectionMode::Single)).get();
  ui! {
    DataTable {
      columns: vec![
        TableColumn::new("Name", 60.0),
        TableColumn::new("Size", 300.0),
      ],
      count: 5,
      cell: |row: usize, column: usize, _: &RowState| {
        if column == 0 {
          View::text(format!("a rather long file name {row}"))
        } else {
          View::text(format!("{row} kB"))
        }
      },
      selection: selection,
      on_resize: |change: (usize, f32)| {
        WIDTHS.with_borrow_mut(|w| w.push(change));
      },
      label: "Files",
    }
  }
}

fn files() -> TestUi {
  WIDTHS.with_borrow_mut(Vec::clear);
  TestUi::new(ui! { Files {} })
}

fn header(title: &str) -> dovetail_testing::Find {
  role(Role::ColumnHeader).label(title)
}

/// A point on the header's right edge, where it is dragged.
fn edge(
  ui: &TestUi,
  title: &str,
) -> Point {
  let r = ui.find(header(title)).rect();
  Point::new(r.x + r.width - 3.0, r.y + r.height / 2.0)
}

fn width(
  ui: &TestUi,
  title: &str,
) -> f32 {
  ui.find(header(title)).rect().width
}

#[test]
fn a_header_edge_shows_a_double_arrow() {
  let mut ui = files();
  assert_eq!(ui.cursor_over(header("Name")), CursorIcon::Default);
  let at = edge(&ui, "Name");
  ui.move_to(at, dovetail::Modifiers::default());
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::ColResize));
}

#[test]
fn a_double_click_on_the_edge_widens_a_column_to_its_rows() {
  let mut ui = files();
  assert_eq!(width(&ui, "Name"), 60.0);
  let at = edge(&ui, "Name");
  ui.click_at(at);
  ui.click_at(at);
  let wide = width(&ui, "Name");
  // 26 letters, wider than the 60 it had.
  assert!(wide > 150.0, "fitted to the rows: {wide}");
  assert_eq!(
    WIDTHS.with_borrow(|w| w.last().copied()),
    Some((0, wide)),
    "told"
  );
  // Doing it again changes nothing.
  let at = edge(&ui, "Name");
  ui.click_at(at);
  ui.click_at(at);
  assert_eq!(width(&ui, "Name"), wide);
}

#[test]
fn a_double_click_on_the_edge_narrows_a_wide_column() {
  let mut ui = files();
  let at = edge(&ui, "Size");
  ui.click_at(at);
  ui.click_at(at);
  let narrow = width(&ui, "Size");
  assert!(narrow < 100.0, "fitted to its header and rows: {narrow}");
  assert!(narrow >= 32.0, "no narrower than its least");
}
