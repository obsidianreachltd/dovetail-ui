# M32 plan — Pointer cursors and polish

| Field | Value |
|---|---|
| ID | M32 |
| Status | Done |
| Overview | [M32 overview](../overviews/M32-pointer-cursors-and-polish.md) |
| Last updated | 2026-12-07 |

## Goal

Let an element ask for a pointer cursor, and show it on Windows, Linux and macOS, so that splitters, column edges, text, links and other controls look as users expect. Fix the small gaps in hover looks, splitters and tooltips that a review of the UI crates found at the same time.

## Starting point

- **The review of 2026-12-04** started from one report: with panels docked, the pointer does not change over the splitters between them. It then read the core, session, desktop and UI crates for the same gap and for others like it.
- **How cursors work today: they do not.**
  - Core has no cursor type. `Element` (`dovetail-core/src/element.rs:533`) has no field for one.
  - The session's `cursor()` and `set_cursor()` (`dovetail-session/src/lib.rs:375`) are where the pointer is, not its shape.
  - The desktop handles `CursorMoved` (`dovetail-desktop/src/app.rs:2451`) but never calls winit's `Window::set_cursor`. Every window shows the system's arrow everywhere.
  - winit 0.30.13, which is pinned, already has `CursorIcon` and `Window::set_cursor` on all three systems. No new dependency and no decision record is needed.
- **What can be built on:**
  - the session already knows the element that holds the pointer while a button is pressed (`captured`, `lib.rs:140`), and the elements under the pointer for hover (`hovered`, `lib.rs:168`, `update_hover` at `lib.rs:510`);
  - `PointerEvent::clicks` (`dovetail-core/src/input.rs:290`) counts double-clicks;
  - `Element::on_hover` (`element.rs:597`) tells an element when the pointer comes onto it and leaves;
  - the painter draws a focus ring round every focused element (`dovetail-render/src/paint.rs:1419`), so a control that takes focus gets one;
  - `Element`, `Role` and `PointerEvent` are `#[non_exhaustive]` since [M30](M30-api-review.md), so new fields do not break applications.
- **A limit:** `PointerKind::Move` (`input.rs:246`) comes only while a button is held. An element cannot follow the pointer as it moves over it, so it cannot pick a cursor by where the pointer is from move events.
- **The cursor table: where a cursor is missing.** Each row is a control that should change the pointer:

  | ID | Where | File | Cursor |
  |---|---|---|---|
  | C1 | Dock splitters | `dovetail-docking/src/views.rs:726` (`DockSplit`) | left-right or up-down double arrow |
  | C2 | Table column edges | `dovetail-data/src/table.rs:195` (the header's handle) | left-right double arrow |
  | C3 | Text fields | `dovetail-controls/src/text_field.rs:162` | I-beam |
  | C4 | Rich text editor and view | `dovetail-richtext/src/controls.rs:396` and `:418` | I-beam; hand over a link a click follows (`controls.rs:225`: always in a view, with Ctrl or Command in the editor) |
  | C5 | Links | `dovetail-controls/src/pieces.rs:69` | hand |
  | C6 | The colour picker's area | `dovetail-controls/src/colour.rs:436` | crosshair |
  | C7 | A dock tab being dragged | `dovetail-docking/src/views.rs:935` | closed hand |
  | C8 | Canvases | the application's, as in `examples/gpu-canvas/src/board.rs:123` | the application's choice, such as a closed hand while it pans |
  | C9 | Disabled controls | `Element::disabled` | the arrow, even inside an element that asks for another |
  | C10 | Busy states | none exists | the busy cursor |

- **Where no cursor change is needed:**
  - edges of floating panels: each is a window with the system's frame, which shows its own resize cursors;
  - scroll bars, drawn by the painter (D0021), and sliders (`dovetail-controls/src/values.rs:287`, `colour.rs:180`): each system shows the arrow there;
  - dock tabs before a drag, buttons and menu items: the arrow, as on each system.
- **Other gaps the review found.** Each is in this milestone:

  | ID | Gap | File |
  |---|---|---|
  | P1 | Splitters have no hover look. | `dovetail-docking/src/views.rs:726` |
  | P2 | Splitters cannot take focus or be moved with keys. Table columns can (Ctrl+Left and Ctrl+Right, `table.rs:111`), splitters cannot. | `views.rs:726` |
  | P3 | A double-click on a splitter does nothing. Other systems share the space equally again. | `views.rs:743` |
  | P4 | AccessKit is told a splitter's role (`dovetail-desktop/src/access.rs:94`), but not its direction or position, and it cannot move it. Its label is only "resize", whichever panels it divides. | `access.rs:94`, `views.rs:742` |
  | P5 | A double-click on a column's edge does nothing. Other systems fit the column to its contents. | `dovetail-data/src/table.rs:195` |
  | P6 | `Button` has no hover or pressed look. Nor do the buttons built on it, or on the same pattern: `IconButton`, `CommandButton`, `CommandGroup`'s buttons, and the dock's small buttons. `ButtonLook` has no colours for them. | `dovetail-controls/src/lib.rs:136`, `media.rs:45`, `dovetail-commands/src/views.rs:81`, `:134`, `dovetail-docking/src/views.rs:850`, `dovetail-theme/src/data.rs:404` |
  | P7 | Tabs and dock tabs have no hover look. | `dovetail-controls/src/pieces.rs:180`, `dovetail-docking/src/views.rs:917` |
  | P8 | Menu bar titles have no hover look. While one menu is open, moving to another title does not open it. | `dovetail-commands/src/views.rs:772` |
  | P9 | Links are not underlined, and do not change under the pointer. M15 left the underline as a follow-up, because the painter had no text decoration; rich text has drawn underlines since M26 (`dovetail-richtext/src/show.rs:66`). | `pieces.rs:69` |
  | P10 | `IconButton` and icon-only `CommandButton` show no tooltip. The label is only for assistive tools, "shown as a tooltip by applications that want one". Tool palettes already wrap theirs in `Tooltip` (`dovetail-commands/src/palette.rs:320`). | `media.rs:42`, `dovetail-commands/src/views.rs:81` |

- **What already works, and needs nothing:** rows in lists, tables and trees (`dovetail-data/src/body.rs:479`), select options, calendar days and menu items have hover looks. Focus rings are drawn for every focusable element.

## Steps

1. [x] **Settle the open questions** below: the cursor's name and shapes, how an element picks a cursor by place, and how busy is marked. Done on 2026-12-04 in [D0040](../../decisions/D0040-pointer-cursors.md).
2. [x] **Core**, done on 2026-12-04 (`dovetail-core/src/cursor.rs`):
   - `CursorIcon`, with CSS's 34 shapes and `Hidden`, `#[non_exhaustive]`, `Default` first. `name()` and `Display` give CSS's name, such as `col-resize`. Its documentation has the table of which shape each kind of control uses;
   - `Element::cursor`, a fixed cursor for the element and everything inside it that does not ask for another;
   - `Element::cursor_at` with a `CursorHandler`, a function from a `CursorQuery` (the point inside the element, the text byte there as in `PointerEvent::text_at`, and the modifier keys) to an optional cursor, for elements whose cursor depends on where the pointer is. `None` falls back to `cursor`. Its documentation says it only reads, quickly, and sets no signals;
   - `Element::busy`, which marks the element and everything inside it as busy, without disabling anything;
   - `DragData::with_cursor` and `DragData::cursor`: a drag shows `Grabbing` unless it is given another;
   - 6 tests: the default shape, CSS names, a handler answering by place, handlers equal only to themselves, an element's builders, and a drag's cursor.
3. [x] **Session**, done on 2026-12-04 (`dovetail-session/src/cursor.rs`):
   - `Session::cursor()` and `set_cursor()` are now `pointer()` and `set_pointer()`, in the session, its tests, the desktop and the testing crate;
   - `Session::cursor_icon()`, the cursor the window should show now, chosen in this order:
     1. outside the window: none;
     2. while a scroll bar's thumb is dragged: the arrow;
     3. while an element holds the pointer (after a press on an element with a pointer handler): that element's cursor, wherever the pointer is, so a splitter keeps its double arrow when the pointer runs ahead of it;
     4. during drag and drop from this window: the drag's cursor, given with `Session::set_drag_cursor`;
     5. over a scroll bar: the arrow;
     6. inside a busy element: the busy cursor;
     7. inside a disabled element: the arrow;
     8. otherwise the nearest element under the pointer, or round it, whose `cursor_at` answers or that has a `cursor`;
     9. otherwise the arrow;
   - it is chosen again when the pointer moves or leaves, when a button goes down or up, when a press is given up for a drag, when the wheel scrolls, when a modifier key changes (`Session::set_modifiers`, and every key), when a drag starts or ends, and after each update;
   - `Session::take_cursor_change()` gives the cursor only when it changed since the window last set it, and again after the pointer leaves and comes back;
   - the host tells the session about a drag, because drags are kept by the desktop and `TestUi`, not the session. Steps 4 and 5 call `set_drag_cursor` when they pick a drag up and when it ends.
   - layout gains `elements_at` and `elements_round`, the elements under a point or round an element, nearest first;
   - 11 tests (`dovetail-session/tests/cursor.rs`): the arrow and nothing outside, what is inside taking the cursor round it, a held element keeping its cursor, busy over disabled over what is asked, a cursor by place with Ctrl, the text under the pointer, a drag's cursor, a change told once, the choice made again after layout, a press without a pointer handler, and a scroll bar.
4. [x] **Desktop:** the code was done on 2026-12-04 (`dovetail-desktop/src/app/cursor.rs`). The checks by hand wait until a control asks for a cursor, in step 6:
   - each window maps the cursor to winit's shape of the same name, and calls `Window::set_cursor` only when `Session::take_cursor_change` gives a new one. `Hidden` calls `set_cursor_visible(false)`, and the next other shape shows the pointer again. Floating windows and other windows do the same;
   - this runs once after each batch of events, in `about_to_wait`, when every session has updated;
   - while a drag is in progress every window's session is given the drag's cursor, because the system shows the cursor of the window that holds the pointer, which is not always the one under it. Files dragged in from other programs keep the system's cursor;
   - a change of modifier keys is passed to the window's session, so a cursor that depends on them, such as the hand over a link with Ctrl, changes at once;
   - a busy element reaches AccessKit as `busy`. It becomes a node even with no role, so the flag has somewhere to go;
   - 2 tests: each shape maps to winit's shape of the same CSS name, and a busy element is a busy node;
   - checked by hand on Windows, Linux (X11 and Wayland) and macOS on 2026-12-07, in step 15: the cursor changes and stays put, and each system's shapes, with any fallbacks, are in the report.
5. [x] **Testing tools**, done on 2026-12-04:
   - `TestUi::cursor_icon()`: the cursor the window would show now, or `None` with the pointer outside;
   - `TestUi::cursor_over(search)`: moves the pointer onto the element a search finds by role and label, and gives the cursor there;
   - `TestUi::hold(modifiers)`: holds modifier keys without a key press, for cursors that follow them;
   - a drag in `TestUi` gives the session its cursor while it lasts, as a real window does;
   - `TestWindows::cursor_icon(w)` and `cursor_over(w, search)` do the same for a real window;
   - documented in [testing](../../architecture/testing.md), under "The pointer's shape";
   - 5 tests: 4 headless (`dovetail-testing/tests/cursor.rs`: cursors found by role and label, a disabled link, a held key, a drag's cursor and another one given to it) and 1 in a real window (`tests/windows.rs`), which passed on Windows.
6. [x] **Docking:** the code was done on 2026-12-04 (`DockSplitter` in `dovetail-docking/src/views.rs`), and the tab bar's buttons' pressed look with step 8. The checks by hand passed on all three systems on 2026-12-07, in step 15.
   - C1: a splitter is a component of its own, `DockSplitter`. It asks for `ColResize` between columns and `RowResize` between rows, and keeps it through a drag;
   - C7: a dragged tab shows `Grabbing`, which every `DragData` shows unless told otherwise. On Windows this is the four-way arrow;
   - P1: a splitter mixes the theme's line colour towards its primary colour while the pointer is over it or drags it, with `use_animated` and the theme's short motion;
   - P2: splitters take focus and are Tab stops, as ARIA's window splitter is. Left and Right (Up and Down between rows) move one by 16 logical pixels, swapped right to left, and Home and End to the least and most of the pair;
   - P3: a double-click shares the pair's space equally;
   - P4: a splitter's value is the first part's percentage of the pair, with the least and most as its range, so AccessKit gets increment, decrement and set value. `Element::orientation`, new in core, reaches AccessKit as its orientation: a splitter between columns runs vertically. Its label names the first panel shown on each side, "Resize Board and Inspector", in English, German and Arabic (`resize-between` replaces `resize`);
   - P7: dock tabs that are not chosen, and the tab bar's Float and Dock buttons (P6), are lit while the pointer is over them, half way to a chosen tab's colour, as list rows are lit at once;
   - the tab bar's Float and Dock buttons deepen while pressed (P6), with the theme's pressed layer for a button with no fill laid over a tab, through `on_pressed` from step 8;
   - 8 tests (`dovetail-docking/tests/splitter.rs`), which add `dovetail-session` and `dovetail-testing` as docking's dev-dependencies: the double arrow each way, the cursor kept through a drag, keys, a double-click, assistive tools' orientation, value, range and actions, a dragged tab's hand, hover looks, and a tab bar button's pressed look.
7. [x] **Data views**, done on 2026-12-04 (`DataTable` in `dovetail-data/src/table.rs`):
   - C2: the header's edge handle asks for `ColResize`;
   - P5: a double-click on it fits the column to its header and the rows shown now. Rows that are not built are not measured. For one layout, the header's content and each shown cell of that column are wrapped in a row that fits its content and reports its size; the column takes the widest, with the header's padding and edge or the cell's padding round it, and no less than its least width. `on_resize` is told, as for a drag. It may widen or narrow the column;
   - 3 tests (`dovetail-data/tests/table_edges.rs`), which add `dovetail-testing` as data's dev-dependency: the double arrow on the edge and not in the middle, a narrow column widened to its long rows, and a wide column narrowed.
8. [x] **Controls**, done on 2026-12-04:
   - **How pressed looks are made:** `Element::on_pressed`, new in core, is told `true` when the pointer's first button goes down on the element with the press handler, `false` when it is let go, the press is given up or the pointer leaves, and `true` again if the pointer comes back while the button is held. The session keeps which element looks pressed and tells it, as it tells hover. The painter does not draw a pressed look, because it cannot know a control's colours, which come from the theme. Keys press buttons at once, so there is no pressed look for Space or Enter;
   - **Theme:** `ButtonLook` gains `hover` and `pressed`: the text colour mixed 8% and 16% into the fill. The new `PlainButtonLook`, from `ThemeData::plain_button_look`, gives a button with no fill its text colour and the same two layers, as see-through fills of the text colour. Themes set them from step 11;
   - **A helper:** `use_button_state` in `dovetail-controls/src/press.rs` keeps whether a button is under the pointer and pressed, and gives its fill. The hover look fades in over the theme's short motion with `use_animated`; the pressed look shows at once;
   - C3: text fields ask for `Text`. Disabled, they show the arrow, as C9 says;
   - C5 and P9: links ask for `Pointer`, and their text is underlined while the pointer is over them, with a rich-text span;
   - C6: the colour picker's area asks for `Crosshair`;
   - P6: `Button`, `IconButton` and dialog buttons show hover and pressed looks. Dialog buttons are now a component, `DialogAction`, so each keeps its own state; the outlined ones use `PlainButtonLook`;
   - P7: a tab in `Tabs` that is not chosen is lit half way to a chosen tab's colour while the pointer is over it;
   - P10: `IconButton` shows its label in a `Tooltip` unless `tooltip: false`, and not while disabled;
   - 6 tests: 1 in the session (`dovetail-session/tests/cursor.rs`: what `on_pressed` is told, off and back, with the second button and with a press given up) and 5 in controls (`dovetail-controls/tests/looks.rs`: the cursors, a button's hover and pressed looks, an icon button's tooltip, a link's underline, and a tab's hover look).
9. [x] **Commands**, done on 2026-12-04:
   - P6: `CommandButton` is built on `Button`, `IconButton` and `ToggleButton`, and `CommandGroup` on `ButtonGroup`, so the looks are made in controls. `Button` and `IconButton` had them from step 8. `ToggleButton` and a group's buttons now lay the theme's hover and pressed layers for a button with no fill over their own fill, on or off, with `ButtonState::fill_over`;
   - P8: menu bar titles are lit half way to the open title's colour while the pointer is over them. While a menu is open its backdrop covers the bar, so each other title gets a clear part over it, in a layer above the backdrop, which opens that title's menu when the pointer comes onto it and toggles it when clicked. The clear part is a layer below an empty point at the title's top corner, as big as the title last measured, so it lines up either way the text runs;
   - P10: an icon-only `CommandButton`, plain or on and off, shows the command's name and shortcut as a tooltip, as tool palettes do ("Save (Ctrl+S)"), or its name alone when it has no shortcut. It tells its `IconButton` not to show the label as well. A disabled one shows none, as `IconButton` does. Buttons in an icon-only `CommandGroup` show no tooltip yet;
   - 4 tests (`dovetail-commands/tests/looks.rs`): a title's hover look, moving along the bar with a menu open, the tooltip with and without a key, and the looks of toggle and group buttons.
   - the controls example's self-test takes the pointer out of the window after clicking the toggle button, so the hover look does not tint the pressed colour it checks.
10. [x] **Rich text**, done on 2026-12-04 (`dovetail-richtext/src/controls.rs`):
   - C4: the editor and the view ask for `Text`, and their `cursor_at` asks for `Pointer` over a link that a click would follow. In the editor that is only while Ctrl, or Command on macOS, is held; the session asks again when a modifier key changes, so the hand comes and goes without a move. The link under the pointer is found as a click finds it, with the same function;
   - 2 tests (`dovetail-richtext/tests/controls.rs`): the I-beam and the hand in a view, and in an editor the hand only with the modifier, as it is pressed and let go.
11. [x] **Themes**, done on 2026-12-04 (`dovetail-theme/src/data.rs`):
   - Dovetail has no theme file format: a theme is `ThemeData`, made in Rust. The new colours are optional values in it, so a theme that does not set them still gets the looks of step 8;
   - `ButtonTheme` gains `hover` and `pressed`. Unset, they are made from the fill and text as before, so a theme that sets only the fill gets layers made from its own fill;
   - the new `PlainButtonTheme`, in `ThemeData::plain_button`, sets the text, hover and pressed colours of buttons with no fill. Unset, the hover and pressed layers are made from the text colour, set or not;
   - 3 tests: 2 in the theme package (what each look is made from, set and unset), and 1 in controls (`dovetail-controls/tests/looks.rs`: a filled button and an icon button show exactly the theme's colours). The test that scans control packages for fixed colours still passes.
12. [x] **Examples**, done on 2026-12-04:
    - `examples/gpu-canvas`: the board asks for `Grabbing` while it pans, and the arrow otherwise. Its self-test holds the middle button half way through the pan until the window shows the closed hand, and checks the arrow is back after it;
    - `examples/docking`: the self-test checks the double arrow over a splitter and all through its drag, and the closed hand while a tab is held in a drag. The tab drag is a step of its own, `HoldTab`, because the desktop gives a drag its cursor after each batch of events, not at once;
    - `examples/data`: the self-test checks the double arrow over the Name header's edge and while it is dragged;
    - `examples/controls`: a new step checks the hand over a link and the I-beam over a text field, and the colour step checks the crosshair over the colour area;
    - `examples/text-field`: the self-test checks the I-beam over the name field before it clicks it;
    - `examples/rich-text`: the self-test sweeps the pointer across the view, which shows the I-beam and the hand, and across the editor, which shows the hand only with Ctrl or Command held. It first puts the editor's caret on a pasted link, so a link is in sight;
    - `examples/documents`: saving is quick, so the busy state is on the long "Check board" task. The window's content is busy while it runs. Its progress dialog is modal, with a backdrop over the window, so the dialog is inside the busy part and its Cancel button shows the busy cursor too; busy disables nothing, so Cancel still works. The self-test checks the busy cursor while the check runs and the arrow after it is cancelled.
13. [x] **The guide**, done on 2026-12-04:
    - Chapter 8 has a section, "The pointer's shape". It covers `cursor`, the controls' shapes, `cursor_at`, `busy` and reading the shape in tests.
    - The plan in `examples/guide` shows the closed hand while a plant is held, in chapters 8 to 10. Chapter 8's self-test holds a plant and waits for it.
    - `TestWindows::pointer_down_at` presses at a point and holds, as `pointer_down` does on an element. The self-test needs it, because a plant is drawn and is not an element.
    - The samples were copied with `GUIDE_SAMPLES=write cargo test -p example-guide --test samples`.
14. [x] **AGENTS.md**, done on 2026-12-06: one line under "Writing framework code", "Pointer shapes". A control that is dragged, typed in or followed asks for a cursor from the table on `CursorIcon`; a disabled one does not.
15. [x] **Checks by hand** on Windows, Linux (X11 and Wayland) and macOS, recorded in the report: each row of the cursor table (C1 to C10) and each shape in the table below, the splitter drag keeping its cursor, keyboard resizing with a screen reader running, and the hover and pressed looks.
    - 2026-12-06: the [report](../reports/M32-pointer-cursors-and-polish.md) has the checklist, under "Checks by hand", with a column for each system. Criteria 2 to 5 are met by tests; 1 and 6 wait for these checks. Nothing is checked yet.
    - 2026-12-06: the controls example has a Cursors tab, with a tile for every shape in `CursorIcon`, so each shape in the table below can be seen. Its self-test checks each tile's shape.
    - 2026-12-07: every check passed on Windows, with Narrator, and every shape showed itself or one of Windows' expected fallbacks. Linux (X11 and Wayland) and macOS are left.
    - 2026-12-07: every check passed on Linux, on X11 and on Wayland, with Orca, including the tear-off and tab menu rows.
    - 2026-12-07: every check passed on macOS, with VoiceOver, including the tear-off and tab menu rows. The checks by hand are done on all three systems.
16. [x] **Tearing off dock tabs** (added on 2026-12-07, at the user's request, after the checks by hand on Windows): dragging a tab should float it, with no Float or Dock button.
    - a docked tab dragged along its tab bar moves within it, as now. Once the pointer leaves the bar, the panel tears off into a floating window that follows the pointer, held where its tab is;
    - while it follows, the main window's tab bars and panels show their previews. Let go over one, the panel docks there and the window closes: over a panel's middle it joins that panel's tabs, and near an edge it goes beside it. Let go outside the main window, it stays floating where it is. (At first the middle of a panel did not take a torn-off tab, so a window could be let go over the main window; on 2026-12-07 the user asked for the middle to take it, as before tearing off was added.);
    - dragging a floating window's only tab moves the whole window, and docks it in the same way. With several tabs, one dragged out of the bar tears off into a window of its own;
    - Escape gives the drag up and puts the layout back as it was;
    - the Float and Dock buttons go. A tab's menu, opened with a right-click, the Menu key or Shift+F10, has Float in the main window and Dock in a floating one, so the keyboard and screen readers can still do both. Closing a floating window still docks its panels;
    - Wayland does not let a program place its windows, so there the window cannot follow: a tab let go outside the window floats, as before;
    - core: `Window` takes `follows_drag`, a grip point; while a drag lasts, the window it opens follows the pointer, held at the grip. `start_drag_watched` tells the source where the pointer is on each move. A drag that a window follows and that no target takes ends as `DragEnd::Outside`, so a source can tell it from Escape;
    - the desktop moves the following window on each move, and looks past it for the window and the drop target under the pointer;
    - tests, the docking example's self-test, chapter 7 of the guide and the docking documents follow.
    - **Done on 2026-12-07,** except the checks by hand, which are rows in step 15's table:
      - core: `start_drag_watched` and `DragMove`; `follow_drag`, `mark_drag_followed`, `drag_followed` and `drag_follower`; `WindowProps::follows_drag`. A drag a window follows, or will once it opens, ends as `Outside` where no target takes it;
      - desktop: the following window is held at its grip on each move, frame included, and looked past by `locate`. At the user's request, after trying it, it is see-through while it follows (half solid), so the drop targets under it show: a layered window on Windows, `setAlphaValue:` on macOS and `_NET_WM_WINDOW_OPACITY` on X11 (`platform::set_opacity`). Wayland has no way to ask;
      - docking: the tear-off, the dock-back, Escape, and the tab menu, with `tab-menu` in English, German and Arabic. The Float and Dock buttons went; `float` and `dock` are now the menu's items;
      - a drop finds its stack again by a panel in it, as a tear-off may have moved the stacks since the target was built. The docking self-test found this, when a drop came before the window was drawn again;
      - `TestUi` gives a drag a screen point (the window at the screen's corner), and tells the drag where the pointer is before it is let go, as a window does;
      - 6 tests (`dovetail-docking/tests/tear_off.rs`): a tear-off that follows and stays floating outside the window, one let go over a panel's middle that joins its tabs, a move along the own bar that does not tear, a dock on a tab bar, Escape, and the menu. `a_tab_bar_button_deepens_while_pressed` went with the buttons;
      - the docking self-test has six new steps: tear off while held, Escape, let go outside the window, let the floating window go over another panel to join its tabs, and the menu both ways. All passed on Windows;
      - Escape while a floating window is moved by its only tab leaves it where it is; Wayland cannot follow. Both are in the report's known issues.
      - 2026-12-07: the tear-off and tab menu checks passed by hand on Windows, with Narrator, on Linux (X11 and Wayland), with Orca, and on macOS, with VoiceOver.

The shapes that controls and examples use, and who uses them. Core has all of CSS's shapes (D0040):

| Shape | winit's `CursorIcon` | Used by |
|---|---|---|
| Default | `Default` | everything else, disabled controls |
| Text | `Text` | text fields, rich text |
| Pointer (hand) | `Pointer` | links |
| Crosshair | `Crosshair` | the colour picker's area, canvases |
| Grab | `Grab` | canvases that can be panned |
| Grabbing | `Grabbing` | dragged tabs, canvases while they pan |
| Move | `Move` | canvases |
| Column resize | `ColResize` | splitters in a row, column edges |
| Row resize | `RowResize` | splitters in a column |
| Diagonal and side resizes | `NwseResize`, `NeswResize`, `EwResize`, `NsResize` | canvases, such as handles on a shape |
| Not allowed | `NotAllowed` | drag and drop where nothing takes the drop |
| Progress | `Progress` | busy elements: the application still answers |
| Wait | `Wait` | not used by controls; for applications |
| Zoom in and out | `ZoomIn`, `ZoomOut` | canvases |
| Copy | `Copy` | drag and drop that copies |
| Hidden | `set_cursor_visible(false)` | canvases that draw their own pointer |

## Prototypes and open decisions

- **The name, the shapes, cursors by place and busy:** decided in [D0040](../../decisions/D0040-pointer-cursors.md) on 2026-12-04:
  - the type is `CursorIcon`, in core. `Session::cursor()` and `set_cursor()` become `pointer()` and `set_pointer()`, and the shape is `Session::cursor_icon()`;
  - core has CSS's 34 shapes that winit has, plus `Hidden`. Dovetail's controls use only `Default`, `Text`, `Pointer`, `Crosshair`, `ColResize`, `RowResize`, `Progress` and `Grabbing`, which look right on all three systems;
  - an element whose cursor depends on where the pointer is gets `Element::cursor_at`, a function the session calls, because move events come only while a button is held;
  - busy is `Element::busy`: the `Progress` cursor inside it, and AccessKit's busy flag. It does not disable anything.
- **Windows' fallbacks,** found while settling D0040: winit shows the four-way arrow for `Grab`, `Grabbing` and `Move`, and the arrow for `ZoomIn`, `ZoomOut`, `Copy`, `Alias`, `Cell` and `ContextMenu`. A dragged dock tab therefore shows the four-way arrow on Windows. The checks by hand in step 15 confirm that it reads well.
- **Wayland.** winit sets cursors on Wayland through the cursor theme, or through the cursor-shape protocol where the compositor has it. Some themes lack some shapes. Record what GNOME and KDE show in step 4.
- **The pressed look** was settled in step 8: elements are told through `Element::on_pressed`, as they are told hover, and controls choose the colours from the theme. The painter does not draw it.
- **No other decision record is expected.** D0040 settles the design, as earlier milestones' records did; no new dependency is needed, and no accepted decision changes. Dovetail has no theme file format (found in step 11), so new theme values change no format.

## Risks

- **A cursor that sticks:** if the choice is not made again after layout, the pointer could keep a double arrow after a splitter goes, or a busy cursor after the work ends. The session chooses again after every layout, and a test checks both cases.
- **Changing the cursor too often:** setting it on every move can flicker on some systems. The desktop sets it only when the choice changes.
- **Different shapes on each system:** `ColResize` and `EwResize` look alike on Windows but not on macOS and Linux. Use the column and row shapes for splitters, as other toolkits do, and check them by hand.
- **Hover looks that fight motion settings:** hover colours fade with `use_animated` and the theme's `Transition`, so less motion still shows the change at once.
- **More focus stops:** splitters that take focus add Tab stops. Decided in step 6: they stay in the Tab order, as ARIA's window splitter is, because core has no way to take focus without being a Tab stop. If Tab becomes tiring in the editor, a focusable element outside the Tab order is the follow-up.
- **Most work is checked on Windows only** (see AGENTS.md). The checks by hand on Linux and macOS are part of "Done when", not a follow-up.

## Testing

- **Session tests** (`dovetail-session/tests`): the order of the choice in step 3, with a captured element, a disabled one inside one that asks for a cursor, a busy one, a scroll bar, and the pointer outside the window; the choice made again after layout and after a modifier key changes.
- **Headless control tests** with `dovetail-testing` (`TestUi`): find each control in the cursor table by role and label, move the pointer onto it, and check `cursor_icon()`. A disabled text field and a disabled link show the arrow.
- **Splitter tests** in `dovetail-docking`: keyboard moves, Home and End, a double-click sharing equally, the AccessKit value and range, and the cursor kept through a drag that runs ahead of the splitter.
- **Table tests** in `dovetail-data`: the edge's cursor, and a double-click fitting the column.
- **Rich text tests:** the I-beam over text, the hand over a link in a view, and in the editor only with Ctrl or Command held.
- **Theme tests:** a theme that does not set the new colours still gets them; no fixed colours in the control packages.
- **Self-tests:** every example's `--self-test`, after the desktop change.
- **Checks by hand** on Windows, Linux (X11 and Wayland) and macOS: see step 15.

## Done when

Copied from the overview. Change it in the overview first, then copy it here.

1. Over a docked splitter the pointer shows a double arrow along the way it resizes, and keeps it for the whole drag, on Windows, Linux (X11 and Wayland) and macOS.
2. Each control in the plan's cursor table asks for its cursor, and a headless test finds that cursor for each one by role and label.
3. A disabled control shows the arrow, and a busy part of a window shows the busy cursor and tells assistive tools it is busy.
4. A splitter takes focus, moves with arrow keys, shares its space equally again on a double-click, and tells AccessKit its direction and position.
5. Buttons, tabs, dock tabs, menu bar titles and links show a hover look, and buttons a pressed look, from the theme; icon-only buttons show their name as a tooltip.
6. Every example's self-test passes, and the checks by hand are recorded for Windows, Linux and macOS.
7. A dock tab dragged out of its tab bar floats in a window that follows the pointer, docks where it is let go over a tab bar or a panel, joining its tabs or beside it at its edge, stays floating outside the main window, and goes back where it was with Escape; a tab's menu floats and docks it from the keyboard.
