# M16 — Data views

| Field | Value |
|---|---|
| ID | M16 |
| Status | In progress |
| Depends on | M15 |
| Last updated | 2026-12-09 |

## Summary

`dovetail-data`: lists, trees and tables that show very many rows quickly by making only the rows on screen, and a property grid for inspectors. Applications such as a PCB editor show thousands of parts, nets, layers and log lines, and a column that makes every row is too slow at that size.

## Scope

- **In:** virtualised lists, trees (lazy children) and tables (resizable, sortable columns, fixed header), with keyed rows.
- **In:** choosing one or many rows, as each system does, with pointer and keyboard.
- **In:** a property grid edited with [M15](M15-everyday-controls.md) controls, each change undoable.
- **In:** dragging rows within and between views.
- **In:** accessibility roles with the position in the whole collection.
- **In:** an example with 100,000-row views, `--self-test` and `--bench`.
- **Out:** editing table cells in place, other than through the property grid: after [R01](R01-first-release.md).
- **Out:** grouping and filtering inside the table: applications filter their own data.
- **Out:** charts: after R01.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A list, tree and table of 100,000 rows each scroll smoothly, and the benchmark records build and scroll times. | Met | `examples/data --bench`; table in Notes |
| 2 | Rows can be chosen with the pointer and the keyboard, one or many, as each system does. | Met | `dovetail-data` selection unit tests; `tests/views.rs` |
| 3 | Table columns resize and sort, and tree nodes open and close, with the pointer and the keyboard. | Met | `tests/views.rs`; self-test |
| 4 | A property grid edits values of several kinds, and each edit can be undone. | Met | `tests/views.rs` |
| 5 | Assistive tools read a row's position in the whole collection, checked on the AccessKit tree. | Met | AccessKit tree test in `dovetail-desktop` |
| 6 | The example's self-test uses each view, and its benchmark results are recorded. | Met | `examples/data --self-test` (23 steps); Notes |

## Decisions

### D0022 — Data views: rows made from the scroll position, data from functions (Accepted, 2026-11-24)

- **Decision:** rows come from the scroll position. Layout tells an element its offset and visible size through `Element::on_scroll` (a `Viewport`) when either changes. The view makes only rows in sight plus a few; two spacers stand in for rows above and below.
- **Decision:** when that changes the tree, the window builds and lays out again before painting, up to four times. No frame shows blank rows.
- **Decision:** a view moves its own scroll position with `Element::scroll_to` (a `ScrollRequest`). Layout carries out each new request once.
- **Decision:** data comes from functions: a list or table gets a row count, a key for each index, and a row builder; a tree gets a children function, called only for open nodes. Rows and selections are found by key.
- **Decision:** the application sorts. A table shows its sort column and reports header presses.
- **Decision:** property edits go through the application's [M08](M08-commands-and-undo.md) `History`, with old and new values. Each property gives a value and a setter.
- **Consequences:** rows sit in a normal scrolling column, so scrollbars, wheel, clipping and hit testing just work.
- **Consequences:** only frames that scroll new rows into sight lay out more than once.
- **Consequences:** data need not be in a `Vec` (a database, a file read on demand).
- **Consequences:** focus stays on the view, not a row; the view draws and names the current row, and tells assistive tools (active descendant). A row that scrolls away takes no focus with it.
- **Consequences:** `dovetail-data` depends on `dovetail-commands`, for `History`.
- **Rejected:** rows made by layout: layout would build components, breaking the line between core and layout.
- **Rejected:** data in a `Signal<Vec<T>>`: copying, and no way in for lazy children.
- **Rejected:** the table sorts with per-column compare functions: it would keep and re-sort 100,000 indexes.
- **Rejected:** property edits through a callback only: every application repeats the undo code.

## Built

- `dovetail-core` `element.rs`: `on_scroll`, `Viewport`, `scroll_to`, `ScrollRequest`; `item` (position in collection and tree level), `selected`, `current`, `multiselect`, `table_size`, `column`, `sorted`.
- Roles: tree, tree item, table, row, cell, column header.
- `Tree::needs_update`; `Key::number` and `Key::text` (`view.rs`), so a tree finds its data from a key.
- `crates/dovetail-layout/src/scroll.rs`: `Layout::viewport`; scroll requests carried out once.
- Desktop: calls `on_scroll` after layout; rebuilds and lays out again up to four times; maps new roles and properties to AccessKit, current row as active descendant.
- `crates/dovetail-data/src/selection.rs`: `Selection`, `SelectionMode`; by key, with Ctrl (Command on macOS) and Shift.
- `crates/dovetail-data/src/heights.rs`: `RowHeight`, `Heights`: fixed, or measured with an estimate for the rest.
- `crates/dovetail-data/src/list.rs`: `DataList`. `tree.rs`: `DataTree`, `Expansion`. `table.rs`: `DataTable`, `TableColumn`, `Sort`. `grid.rs`: `PropertyGrid`, `Property`, `PropertySection`, `PropertyValue`.
- Each row is a component keyed by its row key. A tree keeps its shown rows until a node opens or closes or its functions change.
- Keys: arrows, Page Up, Page Down, Home, End, Ctrl+A, Space, first letters. Dragging rows: `RowDrag`, `RowsDropped`.
- Table header row is one Tab stop: Left and Right move between headers, Enter or Space sorts, Ctrl+Left and Ctrl+Right (Command on macOS) narrow and widen a column.
- `dovetail-theme`: `RowTheme`, `row_look`.
- `examples/data`: tree of 100 layers × 1,000 shapes, table of 100,000 parts, log of 100,000 rows of varied height, a Picked list taking rows dragged from the table, an inspector. `--self-test` (23 steps), `--bench` (`src/bench.rs`).
- Tests: unit tests in `crates/dovetail-data/src` (selection, heights, sorting); `crates/dovetail-data/tests/views.rs`; AccessKit test for rows, items, cells and headers in `dovetail-desktop`.

## Left to do

- [ ] Windows: check by hand in `examples/data` that scrolling feels smooth and selection follows Windows' habits. Done on Linux and macOS.

## Notes

- Benchmark, 2026-11-24, release, NVIDIA TITAN RTX on Vulkan, 900 × 700 view, median of 31 frames (build, layouts, paint, GPU wait):

  | View | First frame | Page | 40 px | Jump 1,000,000 px | Rows made | Layouts per page frame |
  |---|---|---|---|---|---|---|
  | List, 100,000 rows | 27.82 ms | 1.10 ms | 0.74 ms | 0.80 ms | 41 | 2 |
  | List, 100,000 measured rows | 26.25 ms | 1.86 ms | 0.81 ms | 0.84 ms | 47 | 4 |
  | Tree, 100,100 open rows | 17.12 ms | 1.32 ms | 1.05 ms | 1.01 ms | 41 | 2 |
  | Table, 100,000 rows, 4 columns | 26.52 ms | 1.84 ms | 1.55 ms | 1.67 ms | 40 | 2 |

  The first frame includes making pipelines and drawing the first glyphs.
- Measured rows can need four layouts in a frame, the most a frame does. Anything left finishes the next frame.
- Unmeasured rows must use the estimate from the first build. Taking them as 0 pixels makes every row seem in sight, and all 100,000 get made.
- Flattening a tree in every build cost 8.8 ms a frame at 100,100 open rows; caching the shown rows brought it to 1.3 ms.
- Measured rows can move when an estimate is replaced; rows above are measured as they pass, so the view moves only on long jumps.
- A number field's step buttons do not take focus, so a property edit also ends when another property is focused or changed.

## Follow-up

- Assistive tools cannot open and close tree items, or select rows, through actions; they use the keys.
- Undo while a text or number edit is under way takes back the step before it, not the edit.
- Editing table cells in place: after [R01](R01-first-release.md).
