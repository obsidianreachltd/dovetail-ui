//! M35 step 12: rows as tall as the density says, a selected row as a
//! rounded pill inset from the view's sides, table headers with no fill
//! and a faint line under them, and grid lines only when the theme asks.

extern crate dovetail_core as dovetail;

use dovetail::{Color, Corners, FontWeight, Role, View, use_state};
use dovetail_data::{
  DataList, DataTable, RowState, Selection, SelectionMode, TableColumn,
};
use dovetail_layout::Content;
use dovetail_macros::{component, ui};
use dovetail_testing::{Find, TestUi, role};
use dovetail_theme::{Density, Theme, ThemeData};

#[component]
fn Parts(data: ThemeData) -> View {
  let selection = use_state(|| Selection::new(SelectionMode::Single)).get();
  ui! {
    Theme {
      data: data,
      DataList {
        count: 5,
        row: |i: usize, _: &RowState| View::text(format!("Part {i}")),
        text: |i: usize| format!("Part {i}"),
        selection: selection,
        label: "Parts",
      }
    }
  }
}

#[component]
fn Values(data: ThemeData) -> View {
  let selection = use_state(|| Selection::new(SelectionMode::Single)).get();
  ui! {
    Theme {
      data: data,
      DataTable {
        columns: vec![
          TableColumn::new("Name", 120.0),
          TableColumn::new("Value", 80.0),
        ],
        count: 3,
        cell: |r: usize, c: usize, _: &RowState| View::text(format!("r{r}c{c}")),
        selection: selection,
        label: "Values",
      }
    }
  }
}

fn part(i: usize) -> Find {
  role(Role::ListBoxOption).label(format!("Part {i}"))
}

#[test]
fn rows_are_as_tall_as_the_density_says() {
  for density in [Density::Comfortable, Density::Compact] {
    let theme = ThemeData::light().with_density(density);
    let ui = TestUi::new(ui! { Parts { data: theme.clone() } });
    let h = ui.find(part(0)).rect().height;
    assert!((h - theme.sizes().row).abs() < 0.01, "{density:?}: {h}");
  }
}

#[test]
fn a_selected_row_is_a_pill_inset_from_the_sides() {
  let theme = ThemeData::light();
  let look = theme.row_look();
  let mut ui = TestUi::new(ui! { Parts { data: theme.clone() } });
  ui.click(part(1));
  let list = ui.find(role(Role::ListBox).label("Parts")).rect();
  let row = ui.find(part(1)).rect();
  assert!(
    (row.x - (list.x + look.inset)).abs() < 0.01,
    "{row:?} {list:?}"
  );
  let right = list.x + list.width - look.inset;
  assert!((row.x + row.width - right).abs() < 0.01, "{row:?} {list:?}");
  // The fill is on the row's content, which is as wide as the row.
  let pill = ui
    .layout()
    .boxes()
    .iter()
    .find_map(|b| match &b.content {
      Content::Element(e) if e.style.background == look.selected => {
        Some((b.rect, e.style.radius))
      },
      _ => None,
    })
    .expect("a selected row");
  assert_eq!(pill.0, row);
  assert_eq!(pill.1, Corners::all(theme.shapes.small));
}

#[test]
fn table_headers_are_quiet_and_over_their_cells() {
  let theme = ThemeData::light();
  let look = theme.row_look();
  let ui = TestUi::new(ui! { Values { data: theme.clone() } });
  let name = ui.find(role(Role::ColumnHeader).label("Name"));
  let header_row = ui
    .layout()
    .elements_round(&name.node().key.clone().unwrap());
  // The header row's fill and weight are on the element that scrolls it.
  let quiet = header_row.iter().any(|k| {
    let e = ui.layout().element(k).unwrap();
    e.style.background == Color::TRANSPARENT
      && e.style.font_weight == Some(FontWeight::MEDIUM)
  });
  assert!(quiet, "no fill, and medium weight");
  // A faint line under the header.
  let header = name.rect();
  let line = ui.layout().boxes().iter().any(|b| {
    matches!(&b.content, Content::Element(e) if e.style.background == look.line)
      && (b.rect.height - 1.0).abs() < 0.01
      && b.rect.width > 150.0
      && (b.rect.y - (header.y + header.height)).abs() < 0.01
  });
  assert!(line, "a line under the header");
  // Each header stays over its column's cells.
  let cell = ui.find(role(Role::Cell).label("r0c0")).rect();
  assert!((cell.x - header.x).abs() < 0.01, "{cell:?} {header:?}");
}

/// How many 1-pixel lines in the grid colour the table has.
fn grid_lines(ui: &TestUi) -> usize {
  let line = ThemeData::light().row_look().line;
  ui.layout()
    .boxes()
    .iter()
    .filter(|b| {
      matches!(&b.content, Content::Element(e) if e.style.background == line)
        && (b.rect.width <= 1.0 || b.rect.height <= 1.0)
        && b.rect.width.min(b.rect.height) > 0.0
    })
    .count()
}

#[test]
fn grid_lines_are_a_choice() {
  let theme = ThemeData::light();
  assert_eq!(theme.row_look().grid, None, "none by default");
  let ui = TestUi::new(ui! { Values { data: theme.clone() } });
  // The header's line and its two column edges.
  let without = grid_lines(&ui);
  let mut grid = theme.clone();
  grid.rows.grid = true;
  let ui = TestUi::new(ui! { Values { data: grid.clone() } });
  // Two lines in each of the three rows' two cells.
  assert_eq!(grid_lines(&ui), without + 12);
}
