# M07 — Accessibility

| Field | Value |
|---|---|
| ID | M07 |
| Status | In progress |
| Depends on | M06 |
| Last updated | 2026-12-09 |

## Summary

Builds an AccessKit accessibility tree from the component tree, keeps it in step with changes and keyboard focus, and handles actions from assistive tools. Applications must be usable with screen readers from the first release, and adding this later would be much harder.

## Scope

- **In:** a way for each element to describe its role, name, state and actions.
- **In:** descriptions for the built-in controls and text fields.
- **In:** tree updates that send only what changed.
- **In:** tree focus kept the same as keyboard focus.
- **In:** actions from assistive tools.
- **Out:** accessibility of custom canvas contents ([M09](M09-custom-gpu-canvas.md)).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Every built-in control declares a role, name, state and actions. | Met | Unit tests in `crates/dovetail-desktop/src/access.rs` |
| 2 | The AccessKit tree is built from the component tree and updated only where it changed. | Met | `access.rs` tests (second update sends only changes) |
| 3 | Focus in the accessibility tree always matches keyboard focus. | Met | `access.rs` tests; `tools/access-check/check-focus.ps1` with real Tab and Shift+Tab |
| 4 | Narrator (Windows), VoiceOver (macOS) and Orca (Linux) read the Counter example and a text field correctly. | Partly met | VoiceOver and Orca passed by hand 2026-12-08; Narrator not yet |
| 5 | Actions from assistive tools, such as pressing a button, work. | Met | `access.rs` tests; `check-counter.ps1`, `check-switch.ps1`, `check-text-fields.ps1` through UI Automation |

## Decisions

### D0003 — Use AccessKit for accessibility (Accepted, 2026-11-20)

- **Decision:** Dovetail uses AccessKit to reach each system's accessibility services. Dovetail's job is to build a correct tree from its components and keep it up to date.
- **Why:** writing three platform connections ourselves is a lot of work and easy to get wrong.
- **Consequences:** each element can describe its role, name, state and actions.
- **Consequences:** the tree must update when components change and must match keyboard focus.
- **Consequences:** screen readers still need checks by hand on each system.
- **Rejected:** our own platform connections: full control, but too much platform work.

### D0015 — AccessKit through its winit adapter, pinned (Accepted, 2026-11-22)

- **Decision:** `dovetail-desktop` uses `accesskit_winit` `=0.34.2` and `accesskit` `=0.25.2`, pinned exactly in the root `Cargo.toml`. Default features stay on, so Linux uses the async-io runtime.
- **Decision:** only `dovetail-desktop` depends on AccessKit. `dovetail-core` describes roles, names and states in its own types, and stays free of dependencies.
- **Decision:** crates AccessKit needs come with it; they need no decision of their own.
- **Decision:** upgrading AccessKit is a planned step, together with winit, because the adapter must match the winit version.
- **Why:** the winit adapter picks and wires the right platform adapter for each system.
- **Consequences:** Linux builds pull in many more crates (zbus for D-Bus, async-io, serde): with winit 0.30.13, crate counts went from 13 to 37 on Windows, 29 to 37 on macOS, and 69 to 141 on Linux. All were permissive when checked on 2026-11-22; `accesskit_winit` is Apache-2.0.
- **Consequences:** the event loop carries AccessKit's events as a user event type.
- **Consequences:** a window must be made hidden, given its adapter, then shown.
- **Rejected:** the platform adapters directly: same dependencies, more glue; only useful without winit.
- **Rejected:** Windows and macOS only: 72 fewer crates on Linux, but no Orca.
- **Rejected:** tokio on Linux: could be a feature later for applications that already use it.

## Built

- `crates/dovetail-core/src/element.rs`: `Role` (from `Button`, `Switch`, `CheckBox`, `TextInput`, `MultilineTextInput`, `Label`, `Heading`, `Group`, `Image`, and many more added by later milestones), and `Element` fields `role`, `label` (accessible name), `toggled`, `on_access`. Changes to them mark accessibility out of date.
- `crates/dovetail-core`: `AccessAction`, the requests a tool can make of an element.
- `crates/dovetail-desktop/src/access.rs`: builds the AccessKit tree. The window is the root, named by its title, with the display scale as transform. Elements with a role, or that focus or press, become nodes; others pass their children up. Text becomes a label; blank text is left out. Buttons, switches and check boxes take their name from their text. Text fields carry their value, a text run per line (grapheme lengths, positions, widths, word starts) and the selection. Node ids are hashes of layout `BoxKey`s, stable between updates.
- `access.rs`: keeps the nodes last sent and sends only those that differ; builds nothing while no tool listens (`update_if_active`); sends the whole tree when a tool first asks.
- `access.rs`: focus is the focused element's node, or the window's. Actions: focus moves keyboard focus and shows the ring; click presses; set selection, replace selected text and set value go to `on_access`.
- `dovetail-desktop` app: the event loop carries `accesskit_winit` events; each UI window is made hidden, given its adapter, then shown; window events go to the adapter.
- Controls: `Button` is a button; `Toggle` a switch with its state; `TextField` a text input or multi-line one, with a `label` property, carrying out tools' edits as undoable edits; `Text` a label.
- `tools/access-check/`: PowerShell scripts that read and drive examples through UI Automation on Windows: `check-counter.ps1`, `check-text-fields.ps1`, `check-switch.ps1`, `check-focus.ps1`, `check-menus.ps1`.

## Left to do

- [ ] Run the screen reader checklist with Narrator on Windows. Then mark criterion 4 Met and the milestone Done.

Checklist, with `examples/counter` and `examples/text-field`:

1. The window's title is read when it opens.
2. Tab to the button: "Increment, button" is read.
3. Press it with the screen reader's command (Narrator: Caps Lock+Enter). The count changes and the new count can be read.
4. In the text field example, Tab to the name field: its name or value and "edit" are read.
5. Type a word, then move the caret with the arrows: each letter is read as the caret passes.
6. Select text with Shift and the arrows: the selection is read.
7. The toggle reads as a switch, with on or off, and changes when pressed.

## Notes

- A text field is described in full (text runs with selection), or screen readers cannot follow the caret.
- Plain containers stay in the tree as nodes, because AccessKit needs every node's parent.
- Windows trap: because windows are made hidden first, Windows may report winit's hidden helper window as a process's main window. Tools must find windows by title, not by `MainWindowHandle`.
- The UI Automation scripts send no key presses to other windows; `check-focus.ps1` checks the window is in front before every key.

## Follow-up

- None.
