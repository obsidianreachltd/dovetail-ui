# M10 — Docking

| Field | Value |
|---|---|
| ID | M10 |
| Status | In progress |
| Depends on | M08 |
| Last updated | 2026-12-30 |

## Summary

Builds dockable panels, tabs and split views in `dovetail-docking`, with layouts saved between runs, plus the general drag and drop, window host and focus targets they need in `dovetail-core`. Engineering tools arrange many panels round a main view, and the validation editor needs a dockable inspector.

## Scope

- **In:** docking panels left, right, top or bottom, as tabs, or in splits, by dragging.
- **In:** resizing splits by dragging.
- **In:** floating panels in their own windows.
- **In:** saving and restoring the layout.
- **In:** keyboard commands to move between panels.
- **In:** closing a panel from its tab, when the application lets it.
- **Out:** saving document contents ([M11](M11-documents.md)).
- **Out:** general window management ([M19](M19-window-management.md)).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Panels can be docked left, right, top or bottom, as tabs, or in splits, by drag and drop. | Met | `example-docking --self-test` |
| 2 | Split sizes can be changed by dragging. | Met | Self-test; `crates/dovetail-docking/tests/splitter.rs` |
| 3 | Panels can float in their own windows. | Met | Self-test (drag out and back); Float button through UI Automation on Windows |
| 4 | The layout is saved and restored between runs. | Met | Self-test reads the file back; `tests/kept_file.rs`; by hand on Linux and macOS |
| 5 | The keyboard can move focus between panels. | Met | Self-test (F6, Ctrl+Page Down) |
| 6 | The user can close a closable panel from its tab, docked or floating, with the pointer and the keyboard, and the application can refuse. | Met | `crates/dovetail-docking/tests/close.rs`; self-test (close button) |

## Decisions

### D0016 — Docking: our own layout format, drag and drop in core (Accepted, 2026-11-22)

- **Decision:** the layout is saved as text in Dovetail's own format, written and read by `dovetail-docking` (`DockLayout::to_text`, `from_text`). No new dependency.
- **Decision:** format: first line `dovetail-dock 1`; `root` then a node, or `none` when every panel floats; a node is `tabs ACTIVE PANEL...` or `split row|column` with parts on the lines below, indented two more spaces, each starting with its share; `float X Y WIDTH HEIGHT home=PANEL ACTIVE PANEL...` is a floating stack (`- -` for an unknown place, `home=-` for no home). Panel ids have no spaces, are not `-`, and do not start with `home=`.
- **Decision:** a file that cannot be read gives the application's default layout.
- **Decision:** drag and drop is general and lives in `dovetail-core`: a pointer handler calls `start_drag` with a payload of any type (`DragData`) and a `DragEnd` callback; elements take drops with `Element::on_drop`. `dovetail-desktop` sends the events, finds the window under the pointer from the windows' screen places, and tells the source when a drag ends outside every window.
- **Decision:** a floating panel goes back by dragging its tab onto the main window, or with a Dock button. On Wayland, which gives no window places, only the button works.
- **Why:** a docking layout is small and simple; other applications also need drag and drop (reordering lists, dropping shapes on a canvas).
- **Consequences:** the file is easy to read and fix by hand. Older versions of the format must stay readable once released.
- **Consequences:** `dovetail-core` gains a window host, like the menu host, so components open windows without depending on the desktop crate.
- **Rejected:** serde with JSON or RON: new dependencies for a small format.
- **Rejected:** drag and drop only inside docking: nothing else could use it, and cross-window drags need the same desktop work.
- **Rejected:** only a Dock button: users of other docking tools expect to drag back.
- **Settled in the plan:** a panel's content is built again when it moves to another stack or window, so applications keep panel state in their own signals, outside the panel.
- **Settled in the plan:** closing a floating window puts its panels back in the main window, rather than hiding them.

### D0058 — The user asks to close a panel, and the application closes it (Proposed, 2026-12-29)

- **Decision:** a panel is closable when its `PanelInfo` says so. The default is not closable.
- **Decision:** a closable panel's tab has a close button, closes with a middle click, and has Close in its menu. Each only calls the handler given to `Dock::on_close_panel`. The application takes the panel out with `remove_panel`.
- **Decision:** with no handler, nothing on the tab offers to close it.
- **Decision:** closing a floating window still puts all its panels back in the main window, closable or not, as D0016 settled.
- **Why:** an application that opens documents as tabs must be able to ask about unsaved work first, or refuse.
- **Consequences:** the close button is beside the tab for assistive tools, not in it, as a tab is named by its contents and they see nothing else in it.
- **Consequences:** `dovetail-docking` uses `dovetail-image`, for the close icon.
- **Rejected:** the dock removes the panel, then tells the application: it is too late to ask.
- **Rejected:** closing a floating window asks to close its closable panels: a window may hold both kinds, and one refusal would leave it half closed. Docking them loses nothing.

### D0059 — Floating panels stay in front of the main window (Proposed, 2026-12-30)

- **Decision:** `Window` has `keep_in_front`, which keeps it in front of the window that shows it without blocking that window. Docking sets it on every floating window.
- **Decision:** on Windows such a window is owned by the window that shows it, as a modal one is ([M19](M19-window-management.md)). Other systems do nothing with it yet.
- **Decision:** on Windows it has no minimise button, as it has no taskbar button to come back from.
- **Why:** a click on the main window hid the floating panels behind it.
- **Consequences:** on Windows a floating panel has no taskbar button of its own, is hidden while the main window is minimised, and closes with it.
- **Rejected:** always on top: the panels would cover other programs too.
- **Rejected:** every window a component opens is owned: document windows must be able to go behind each other.

## Built

- `crates/dovetail-core/src/drag.rs`: `start_drag`, `DragData`, `DragEnd`, `DropEvent` (over, leave, drop; point and target size); `Element::on_drop`. A target that declines passes the drag to the nearest target round it.
- `dovetail-core`: `Element::on_size` (told the size after layout when it changes); `FocusTarget` and `Element::focus_target` (`focus()` moves focus inside the target, in whichever window shows it); `window_host`, `WindowRequest`, `WindowPlace`; `PointerEvent::window_x`, `window_y`; `Role::Tab`, `TabList`, `TabPanel`, `Splitter`; `settings_dir` (`files.rs`).
- `dovetail-core`: each `Tree` takes only its own marked components (`crates/dovetail-core/tests/two_trees.rs`), so two windows can share state.
- `crates/dovetail-desktop/src/app/multi.rs`: drags across Dovetail windows (floating windows looked at first); Escape gives up a drag; host windows open, close, report moves and close requests, and close with the first window; size handlers and focus requests run after layout, and a window that takes focus comes to the front. AccessKit roles for tabs and splitters.
- `crates/dovetail-docking/src/model.rs`: `DockLayout` with `move_panel` (to a side, into tabs, along an edge, out to float), `dock_floating`, `set_shares`, `keep_known`, `activate`, `remove`; tidying (empty stacks go, one-part splits give way, same-axis splits merge). `TabStack`, `Split`, `Node`, `Axis`.
- `crates/dovetail-docking/src/text.rs`: the text format, `PanelId`, `LayoutReadError`.
- `crates/dovetail-docking/src/views.rs`: `Dock` (made with `use_state`; `keep_in_file`; `layout`), `DockArea`, `FloatingStack`. `add_panel` and `remove_panel` change the panels while the program runs: the others stay, focus in a removed panel goes to the one shown in its place, and a saved layout gives back the places only of panels the dock has when it is read. Tabs drag; drop indicators on stacks, tab bars, tabs and dock edges; splitters; Float and Dock buttons; floating stacks shown as `Window` components ([M19](M19-window-management.md)).
- `PanelInfo::closable` and `Dock::on_close_panel`: the close button, middle click and menu item on a closable panel's tab (D0058).
- `Window`'s `keep_in_front`, set on floating windows (D0059). `crates/dovetail-testing/tests/windows.rs` reads the order of real windows on Windows, in CI.
- Tabs that do not fit in a stack's bar are listed by a button at its end ([D0060](M35-modern-look.md)).
- Keys: F6 and Shift+F6 move between stacks; Ctrl+Page Down and Ctrl+Page Up change tab; Left and Right move along a tab bar.
- `crates/dovetail-docking/tests/`: `close.rs`, `hidden_tabs.rs`, `islands.rs`, `kept_file.rs`, `panels.rs`, `splitter.rs`, `tear_off.rs`, plus model and format unit tests.
- `crates/dovetail-layout/tests/drop.rs`: drop and focus targets without a window.
- `examples/docking`: files, layers, board, console and inspector panels, and closable notes, state in application signals; layout kept in the settings folder or `DOVETAIL_DOCK_FILE`. `--self-test` drags tabs to every side and into stacks, gives up a drag with Escape, resizes a split, floats Console and docks it back, cycles F6, uses Ctrl+Page Down, closes a note from its tab, chooses a hidden tab from the list, and reads the saved file back. While Console floats, it leaves both windows alone until neither draws for a second, and fails after five tries ([#41](https://github.com/obsidianreachltd/dovetail-ui/issues/41), [#64](https://github.com/obsidianreachltd/dovetail-ui/issues/64)). CI runs it on Linux, under Xvfb with Openbox.

## Left to do

- [ ] Check by hand on Windows: drag tabs between windows with a real mouse, and close and reopen the example to see the layout come back. Then set the milestone Done.
- [ ] Check by hand on Windows, with `cargo run -p example-docking`: float two panels and click the main window; both stay in front and the main window takes the click. Minimise and restore the main window; they go and come back. Then accept D0059.

## Notes

- Dragging a tab out of a window needs pointer moves outside the window while the button is held. Windows, macOS and X11 send them.
- Wayland gives no window places: drags between windows do not work there, and floating windows open where the system puts them.
- The layout file is written when its text changes, including when a floating window moves.

## Follow-up

- `keep_in_front` does nothing on macOS and Linux (D0059). On X11, `WM_TRANSIENT_FOR` may serve. On macOS a child window also moves with its owner, so it needs another way.
