# M32 report — Pointer cursors and polish

| Field | Value |
|---|---|
| ID | M32 |
| Finished on | Not finished: criteria 1 and 6 wait for the checks by hand on Windows, Linux and macOS |
| Commit or tag | Not committed yet |
| Plan | [M32 plan](../plans/M32-pointer-cursors-and-polish.md) |

## Summary

The pointer now changes shape over Dovetail's controls: a double arrow over splitters and column edges, the I-beam over text, a hand over links, a cross over the colour area, a closed hand while something is dragged, and the busy shape over busy parts of a window. Splitters take focus and move with keys, buttons, tabs and menu titles light up under the pointer, and buttons deepen while pressed.

Everything is built and tested. Four of the six criteria are met by tests. The other two need the checks by hand on each system, listed under [Checks by hand](#checks-by-hand), so the milestone stays In progress.

## What was delivered

- **[D0040](../../decisions/D0040-pointer-cursors.md),** accepted on 2026-12-04: `CursorIcon`, cursors by place, and busy.
- **`dovetail-core`:** `CursorIcon`, `Element::cursor`, `Element::cursor_at` with `CursorHandler` and `CursorQuery`, `Element::busy`, `Element::orientation` and `Element::on_pressed`.
- **`dovetail-session`:** chooses the pointer's shape after pointer moves, modifier changes and layout, and tells the window only when it changes.
- **`dovetail-desktop`:** sets winit's cursor once after each batch of events, gives a drag's cursor to every window, and tells AccessKit about busy elements and a splitter's orientation.
- **`dovetail-testing`:** `TestUi::cursor_icon`, `cursor_over` and `hold`, and `TestWindows::cursor_icon`, `cursor_over` and `pointer_down_at`.
- **`dovetail-docking`:** `DockSplitter`, with its cursor, hover look, keys, double-click and AccessKit value; dock tabs and tab bar buttons light up.
- **`dovetail-data`:** column edges show a double arrow, and a double-click fits the column.
- **`dovetail-controls`:** cursors for text fields, links and the colour area; hover and pressed looks for buttons; links underlined under the pointer; icon buttons show their name as a tooltip.
- **`dovetail-commands`:** command buttons light up; menu bar titles light up, and with a menu open the pointer opens the next title.
- **`dovetail-richtext`:** the I-beam over text, and the hand over a link in a view, or in the editor with Ctrl or Command.
- **`dovetail-theme`:** `ButtonTheme` gains `hover` and `pressed`, and `PlainButtonTheme` is new.
- **Examples:** the controls example has a Cursors tab with a tile for every shape, the gpu-canvas board shows the closed hand while it pans, the documents window is busy during "Check board", and six self-tests check cursors.
- **The guide:** chapter 8 has a section, "The pointer's shape", and its plan shows the closed hand while a plant is held.
- **AGENTS.md:** one line, "Pointer shapes".

## Results

| # | Criterion | Result | Evidence |
|---|---|---|---|
| 1 | Over a docked splitter the pointer shows a double arrow and keeps it for the whole drag, on Windows, Linux (X11 and Wayland) and macOS | Not met | Tests `a_splitter_shows_a_double_arrow_along_the_way_it_moves` and `a_dragged_splitter_keeps_its_cursor_when_the_pointer_runs_ahead`, and the docking self-test on Windows. Waits for the checks by hand on each system. |
| 2 | Each control in the cursor table asks for its cursor, and a headless test finds it by role and label | Met | `text_fields_links_and_the_colour_area_ask_for_their_cursors`, `a_header_edge_shows_a_double_arrow`, `a_dragged_tab_shows_a_closed_hand`, the rich text tests `a_view_shows_the_i_beam_and_the_hand_over_a_link` and `an_editor_shows_the_hand_over_a_link_only_with_the_modifier`, and `a_test_finds_the_cursor_each_element_asks_for`. |
| 3 | A disabled control shows the arrow, and a busy part shows the busy cursor and tells assistive tools | Met | `busy_wins_over_disabled_and_disabled_over_what_is_asked`, `a_test_finds_the_cursor_each_element_asks_for` (a disabled link), `a_busy_element_is_a_busy_node_even_without_a_role`, and the documents self-test. |
| 4 | A splitter takes focus, moves with arrow keys, shares its space equally on a double-click, and tells AccessKit its direction and position | Met | `arrow_keys_home_and_end_move_a_focused_splitter`, `a_double_click_shares_the_space_equally_again` and `assistive_tools_read_which_way_and_where_and_move_it`. A screen reader is tried in the checks by hand. |
| 5 | Buttons, tabs, dock tabs, menu bar titles and links show a hover look, and buttons a pressed look, from the theme; icon-only buttons show their name as a tooltip | Met | `a_button_lights_under_the_pointer_and_deepens_while_pressed`, `buttons_take_their_hover_and_pressed_colours_from_the_theme`, `splitters_and_tabs_light_up_under_the_pointer`, `a_tab_bar_button_deepens_while_pressed`, `a_menu_title_lights_under_the_pointer`, `a_link_is_underlined_while_the_pointer_is_over_it` and `an_icon_button_shows_its_name_as_a_tooltip_unless_told_not_to`. |
| 6 | Every example's self-test passes, and the checks by hand are recorded for Windows, Linux and macOS | Not met | Every example's self-test and the guide's chapters 8 to 10 passed on Windows on 2026-12-04. The checks by hand are not done yet. |

### Checks by hand

Run the examples with `cargo run -p example-<name>`. Write what the pointer shows in each column: "as expected", or what it shows instead. "—" means not checked yet.

| Check | Example and what to do | Expected | Windows | Linux X11 | Linux Wayland | macOS |
|---|---|---|---|---|---|---|
| C1 | `docking`: move onto a splitter between side-by-side panels, then one between stacked panels | a left-right double arrow, then an up-down one | — | — | — | — |
| C1, drag | `docking`: drag a splitter fast, past where it can go and outside the window | the double arrow until the button is let go | — | — | — | — |
| C2 | `data`: move onto a column's edge in the table's header, and drag it | a left-right double arrow, kept while dragged | — | — | — | — |
| C3 | `text-field`: move onto the field | the I-beam | — | — | — | — |
| C4, view | `rich-text`: move over the view's text, then over a link in it | the I-beam, then a hand | — | — | — | — |
| C4, editor | `rich-text`: move over a link in the editor, then hold Ctrl (Command on macOS) | the I-beam, then a hand while the key is held | — | — | — | — |
| C5 | `controls`: move onto "Read the help" | a hand, and the link underlined | — | — | — | — |
| C6 | `controls`: move onto the colour picker's area, "Saturation and brightness" | a cross | — | — | — | — |
| C7 | `docking`: drag a tab to another place | a closed hand (the four-way arrow on Windows) until it is dropped | — | — | — | — |
| C8 | `gpu-canvas`: drag the board with the right or middle button | a closed hand while it pans, the arrow after | — | — | — | — |
| C9 | `controls`: move onto the disabled "Locked" check box, and onto disabled fields | the arrow | — | — | — | — |
| C10 | `documents`: choose "Check board", and move over the window and the progress dialog | the busy shape while it runs, and the arrow after; Cancel still works | — | — | — | — |
| Stays put | any of the above: move slowly within one element | the shape does not flicker | — | — | — | — |
| Screen reader | `docking`: Tab to a splitter with the system's screen reader on (Narrator, Orca, VoiceOver), and press the arrow keys | it reads "Resize ..." with its direction and percentage, and the new value after each key | — | — | — | — |
| Hover and pressed | `controls`, `commands` and `docking`: move over and press buttons, tabs, dock tabs, the tab bar's buttons and menu bar titles; with a menu open, move to the next title | each lights up and fades, buttons deepen while pressed, and the next menu opens | — | — | — | — |
| Light and dark | `themes`: repeat the hover and pressed check in each theme | the looks can be seen in each | — | — | — | — |
| Every shape | `controls`, Cursors tab: move over each tile, scrolling to reach them all | the shape the tile names, or what the system shows instead; "none" hides the pointer, and the next tile shows it again | — | — | — | — |

For "Every shape", write the shapes that look wrong or fall back to the arrow, rather than all 35. Windows' fallbacks are expected: the four-way arrow for `grab`, `grabbing` and `move`, and the arrow for `zoom-in`, `zoom-out`, `copy`, `alias`, `cell` and `context-menu`.

## Changes from the plan

- **Steps 4 and 6's checks by hand** are done in step 15, so each system is checked once, with every control in place.
- **Theme files:** the plan spoke of setting the new colours in theme files. Dovetail has no theme file format, so themes set them in code (step 11).
- **Busy in the documents example** is on "Check board", not on saving, because saving is too quick to see. The whole window is busy, because the progress dialog covers it.
- **`TestWindows::pointer_down_at`** was added in step 13, for the guide's self-test, which presses on a plant drawn on a canvas.
- **A Cursors tab** was added to the controls example on 2026-12-06, so the checks by hand can see every shape, including those no control uses. Its self-test checks that each tile asks for its shape, and that the pointer takes it over the tiles in sight.

## Known issues

- The motion self-test failed once in step 11's full run, then passed every time since. It may be flaky; no bug is recorded yet.

## Measurements

| What | Platform | Result |
|---|---|---|
| Workspace tests | Windows | 759 passed |
| Example self-tests | Windows | 20 of 20 passed, and the guide's chapters 8 to 10 |

## Follow-up

- None.
