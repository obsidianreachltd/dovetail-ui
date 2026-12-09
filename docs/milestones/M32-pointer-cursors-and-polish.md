# M32 — Pointer cursors and polish

| Field | Value |
|---|---|
| ID | M32 |
| Status | Done |
| Depends on | M04, M10, M15, M16, M20 |
| Last updated | 2026-12-09 |

## Summary

An element can ask for a pointer cursor, and each window shows it on Windows, Linux and macOS, so splitters, column edges, text, links and other controls look as users expect. The milestone also fixed the hover, pressed, splitter and tooltip gaps that a review of the UI crates found, and made dock tabs tear off into floating windows.

## Scope

- **In:** `CursorIcon` in core, chosen by the session and shown by the desktop on every window.
- **In:** cursors by place (`cursor_at`) and busy elements (`busy`), with AccessKit's busy flag.
- **In:** a cursor for each control that needs one (cursor table below).
- **In:** splitters that take focus, move with keys, share space on a double-click and tell AccessKit their orientation and value.
- **In:** a double-click on a table column's edge fits the column.
- **In:** hover and pressed looks from the theme for buttons, tabs, dock tabs and menu bar titles; links underlined under the pointer; icon-only buttons show a tooltip.
- **In:** with a menu open, moving to another menu bar title opens it.
- **In:** dock tabs torn off into a window that follows the pointer; a tab menu floats and docks from the keyboard.
- **Out:** cursors from the application's own pictures, hiding the pointer while typing, touch and pen.
- **Out:** resize cursors on window edges (every window has the system's frame), and cursors over scroll bars and sliders (each system shows the arrow).
- **Out:** splitters the application makes itself; they use the same cursor API.
- **Out:** unbuilt parts of [M25](M25-pickers-and-tool-palettes.md) and [M26](M26-rich-text.md); this milestone gave cursors to them as they were.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Over a docked splitter the pointer shows a double arrow along the way it resizes, and keeps it for the whole drag, on Windows, Linux (X11 and Wayland) and macOS. | Met | `a_splitter_shows_a_double_arrow_along_the_way_it_moves`, `a_dragged_splitter_keeps_its_cursor_when_the_pointer_runs_ahead`, docking self-test; checked by hand on all systems. |
| 2 | Each control in the cursor table asks for its cursor, and a headless test finds that cursor for each one by role and label. | Met | `text_fields_links_and_the_colour_area_ask_for_their_cursors`, `a_header_edge_shows_a_double_arrow`, `a_dragged_tab_shows_a_closed_hand`, rich text's `a_view_shows_the_i_beam_and_the_hand_over_a_link` and `an_editor_shows_the_hand_over_a_link_only_with_the_modifier`, `a_test_finds_the_cursor_each_element_asks_for`. |
| 3 | A disabled control shows the arrow, and a busy part of a window shows the busy cursor and tells assistive tools it is busy. | Met | `busy_wins_over_disabled_and_disabled_over_what_is_asked`, `a_busy_element_is_a_busy_node_even_without_a_role`, documents self-test. |
| 4 | A splitter takes focus, moves with arrow keys, shares its space equally again on a double-click, and tells AccessKit its direction and position. | Met | `arrow_keys_home_and_end_move_a_focused_splitter`, `a_double_click_shares_the_space_equally_again`, `assistive_tools_read_which_way_and_where_and_move_it`; screen readers checked by hand. |
| 5 | Buttons, tabs, dock tabs, menu bar titles and links show a hover look, and buttons a pressed look, from the theme; icon-only buttons show their name as a tooltip. | Met | `a_button_lights_under_the_pointer_and_deepens_while_pressed`, `buttons_take_their_hover_and_pressed_colours_from_the_theme`, `splitters_and_tabs_light_up_under_the_pointer`, `a_menu_title_lights_under_the_pointer`, `a_link_is_underlined_while_the_pointer_is_over_it`, `an_icon_button_shows_its_name_as_a_tooltip_unless_told_not_to`. |
| 6 | Every example's self-test passes, and the checks by hand are recorded for Windows, Linux and macOS. | Met | All self-tests passed on Windows; checks by hand passed on Windows, Linux (X11, Wayland) and macOS on 2026-12-07. |
| 7 | A dock tab dragged out of its tab bar floats in a window that follows the pointer, docks where it is let go over a tab bar or a panel, joining its tabs or beside it at its edge, stays floating outside the main window, and goes back where it was with Escape; a tab's menu floats and docks it from the keyboard. | Met | `dovetail-docking/tests/tear_off.rs` (6 tests), docking self-test steps; checked by hand on all systems with screen readers. |

## Decisions

### D0040 — Pointer cursors: CSS's shapes in core, chosen by the session, with cursors by place and a busy flag (Accepted, 2026-12-04)

- **Decision:** core has `CursorIcon`, with all 34 CSS shapes winit has, plus `Hidden`. The session chooses one per window; the desktop shows it with winit.
- **Names:** `CursorIcon` in `dovetail-core`, `#[non_exhaustive]`, `Default` first. `name()` and `Display` give the CSS name, such as `col-resize`.
  - `Element::cursor(CursorIcon)` sets a fixed cursor for the element and everything inside that does not ask for another.
  - The session's pointer place is `Session::pointer()` and `set_pointer()` (renamed from `cursor()`). The shape is `Session::cursor_icon()`, and `TestUi::cursor_icon()` in tests.
- **Shapes:** `Default`, `ContextMenu`, `Help`, `Pointer`, `Progress`, `Wait`, `Cell`, `Crosshair`, `Text`, `VerticalText`, `Alias`, `Copy`, `Move`, `NoDrop`, `NotAllowed`, `Grab`, `Grabbing`, the eight edge resizes (`EResize` .. `WResize`), `EwResize`, `NsResize`, `NeswResize`, `NwseResize`, `ColResize`, `RowResize`, `AllScroll`, `ZoomIn`, `ZoomOut`, `Hidden`. winit's Linux-only `DndAsk` and `AllResize` are left out.
  - The desktop maps each to winit's shape of the same name. `Hidden` calls `set_cursor_visible(false)`; the next other shape shows the pointer again. Dovetail draws no shape a system lacks.
- **Dovetail's controls use only** `Default`, `Text`, `Pointer`, `Crosshair`, `ColResize`, `RowResize`, `Progress`, and `Grabbing` for drags. These look right on all three systems.
- **Cursor by place:** `Element::cursor_at(CursorHandler)`, built like `KeyHandler`. `CursorHandler::new(|q: &CursorQuery| -> Option<CursorIcon>)`. `CursorQuery` (`#[non_exhaustive]`) gives the point inside the element, the text byte there (as `PointerEvent::text_at`) and the modifiers. `None` falls back to `cursor`, then outer elements. The handler only reads, must be quick, and must not set signals.
- **Busy:** `Element::busy` marks the element and all inside it. The pointer shows `Progress` (not `Wait`: the window still answers). Its AccessKit node is busy, and becomes a node even with no role. Busy disables nothing. A window is busy when its root is.
- **Order of choice,** walking from the topmost element under the pointer outwards (as built in `dovetail-session/src/cursor.rs`):
  1. outside the window: none;
  2. while a scroll bar's thumb is dragged: `Default`;
  3. while an element holds the pointer after a press (one with a pointer handler): its cursor, wherever the pointer is;
  4. during drag and drop from this window: the drag's cursor (`Grabbing` unless `DragData::with_cursor` gives another);
  5. over a scroll bar: `Default`;
  6. inside a busy element: `Progress`;
  7. inside a disabled element: `Default`;
  8. the nearest element whose `cursor_at` answers or that has a `cursor`;
  9. otherwise `Default`.
- **When it chooses again:** pointer move or leave, button down or up, a press given up for a drag, wheel, modifier change (`Session::set_modifiers` and every key), drag start or end, and after each update. `Session::take_cursor_change()` gives a shape only when it changed.
- **Pressed looks** (settled in the plan): `Element::on_pressed` tells an element `true` when the first button goes down on it, `false` when let go, given up or the pointer leaves, and `true` again if it comes back while held. Controls choose the colours from the theme; the painter draws none. Keys press at once, so Space and Enter show no pressed look.
- **Why:** there was no cursor at all; `Session::cursor()` meant the place, `TextCursor` the caret. `PointerKind::Move` comes only while a button is held, so an element cannot follow the pointer by events.
- **Consequences:** a control's cursor is one line and testable headlessly. A slow `cursor_at` makes the pointer slow; keep it to a lookup. Some shapes fall back on Windows. Busy does not stop input: disable controls too if needed.
- **Rejected:** `Cursor` (clashes with winit's `Cursor` and `TextCursor`); `PointerShape` (a word nobody else uses); re-exporting winit's type (core has no dependencies); fewer shapes (each later need would change core); move events without a button (rebuilds on every move); rectangles with cursors (rich text cannot know where links are drawn); busy as `Wait` (says the window does not answer); busy only per window (AccessKit marks nodes); busy that disables (a loading list stays usable).

## Built

- `crates/dovetail-core/src/cursor.rs`: `CursorIcon`, `CursorHandler`, `CursorQuery`; its doc has the table of shapes per kind of control.
- `crates/dovetail-core/src/element.rs`: `Element::cursor`, `cursor_at`, `busy`, `orientation`, `on_pressed`.
- `crates/dovetail-core/src/drag.rs`: `DragData::with_cursor` and `cursor`; `start_drag_watched` and `DragMove` (tell a source where the pointer is); `follow_drag`, `mark_drag_followed`, `drag_followed`, `drag_follower`.
- `crates/dovetail-core/src/toplevel.rs`: `Window`'s `follows_drag` (a grip point the window is held at while a drag lasts). A followed drag no target takes ends as `DragEnd::Outside`.
- `crates/dovetail-session/src/cursor.rs`: `cursor_icon`, `take_cursor_change`, `set_drag_cursor`, `set_modifiers`.
- `crates/dovetail-layout`: `elements_at` and `elements_round`, nearest first.
- `crates/dovetail-desktop/src/app/cursor.rs`: maps `CursorIcon` to winit and calls `set_cursor` once per batch of events, in `about_to_wait`. During a drag every window's session gets the drag's cursor; files dragged in from other programs keep the system's cursor.
- `crates/dovetail-desktop/src/platform/`: `set_opacity` makes a following window half see-through (layered window on Windows, `setAlphaValue:` on macOS, `_NET_WM_WINDOW_OPACITY` on X11). `locate` looks past the following window for drop targets.
- `crates/dovetail-desktop/src/access.rs`: busy and orientation reach AccessKit.
- `crates/dovetail-testing`: `TestUi::cursor_icon`, `cursor_over`, `hold`; `TestWindows::cursor_icon`, `cursor_over`, `pointer_down_at`. `TestUi` gives drags a screen point and their cursor.
- `crates/dovetail-docking/src/views.rs`: `DockSplitter` component (C1, P1 to P4): `ColResize`/`RowResize`, hover mix to primary colour, Tab stop, arrows move 16 logical px (swapped right to left), Home/End, double-click shares equally, value is the first part's percentage, label "Resize Board and Inspector" (`resize-between` message). Dock tab hover; tear-off; tab menu (`tab-menu`, `float`, `dock` messages in en, de, ar).
- `crates/dovetail-data/src/table.rs`: header edge asks for `ColResize`; double-click fits the column to its header and the rows built now, and calls `on_resize`.
- `crates/dovetail-controls/src/press.rs`: crate-private `use_button_state` and `ButtonState::fill_over`; hover fades with `use_animated`, pressed shows at once.
- `crates/dovetail-controls`: text fields `Text`; links `Pointer` and underlined on hover; colour area `Crosshair`; `Button`, `IconButton`, `DialogAction` (in `dialog.rs`) hover and pressed; `Tabs` hover; `IconButton` tooltip unless `tooltip: false` or disabled.
- `crates/dovetail-commands`: `ToggleButton` and group buttons lay hover/pressed layers; menu titles hover; with a menu open, clear parts over the backdrop open the next title; icon-only `CommandButton` tooltip "Save (Ctrl+S)".
- `crates/dovetail-richtext/src/controls.rs`: editor and view ask for `Text`; `cursor_at` gives `Pointer` over a followable link (always in a view, with Ctrl or Command in the editor).
- `crates/dovetail-theme/src/data.rs`: `ButtonTheme::hover` and `pressed` (default: text mixed 8% and 16% into the fill); `PlainButtonTheme` and `ThemeData::plain_button_look` for buttons with no fill.
- Tests: `dovetail-core` (6 cursor tests), `dovetail-session/tests/cursor.rs`, `dovetail-testing/tests/cursor.rs` and `tests/windows.rs`, `dovetail-docking/tests/splitter.rs` and `tear_off.rs`, `dovetail-data/tests/table_edges.rs`, `dovetail-controls/tests/looks.rs`, `dovetail-commands/tests/looks.rs`, `dovetail-richtext/tests/controls.rs`, desktop mapping and busy-node tests.
- Self-tests checking cursors: `gpu-canvas` (closed hand while panning), `docking` (splitter, `HoldTab`, tear-off, Escape, menu), `data`, `controls` (link, field, crosshair; Cursors tab with a tile for every shape), `text-field`, `rich-text`, `documents` (busy during "Check board").
- Guide chapter 8, "The pointer's shape" ([08-canvas.md](../guide/08-canvas.md)); chapters 8 to 10 show the closed hand while a plant is held.
- [testing.md](../architecture/testing.md), "The pointer's shape"; AGENTS.md rule "Pointer shapes".

## Left to do

Nothing.

## Notes

- **Windows fallbacks** (winit): the four-way arrow for `Grab`, `Grabbing`, `Move` and `AllScroll`; the arrow for `ZoomIn`, `ZoomOut`, `Copy`, `Alias`, `Cell` and `ContextMenu`. A dragged dock tab shows the four-way arrow on Windows; checked by hand and it reads well.
- **Wayland** cannot place windows, so a torn-off tab's window cannot follow the pointer, and there is no way to ask for opacity. A tab let go outside the window floats; the tab menu docks it again.
- **Escape while moving a floating window by its only tab** ends the move where the window is; it does not move back.
- **Set the cursor only when it changes.** Setting it on every move can flicker. The desktop applies it after each batch of events, so a drag's cursor appears one batch late; self-tests wait a step for it.
- **Use `ColResize`/`RowResize`, not `EwResize`/`NsResize`, for splitters.** They differ on macOS and Linux.
- **A drop finds its stack again by a panel in it,** because a tear-off may have moved the stacks since the target was built.
- **Splitters are Tab stops,** as ARIA's window splitter is: core cannot make an element focusable outside the Tab order.
- **The motion self-test** sometimes sees an extra frame: [#32](https://github.com/obsidianreachltd/dovetail-ui/issues/32).

## Follow-up

- A focusable element outside the Tab order, if splitter Tab stops prove tiring in the editor (core).
- Buttons in an icon-only `CommandGroup` show no tooltip yet.
