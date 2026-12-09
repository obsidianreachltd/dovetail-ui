# B0027 — On macOS, Command+Z in a text field undoes the document instead of the typing

| Field | Value |
|---|---|
| ID | B0027 |
| Status | Open |
| Severity | Medium |
| Milestone | M08 |
| Found on | 2026-12-09 |
| Platform | macOS |

## Summary

On macOS, a menu shortcut is handled by the menu bar before the window sees the key. So Command+Z in a focused text field runs the Edit menu's Undo, which undoes the last change to the document, and the typing in the field stays.

## Steps to reproduce

1. On a Mac, run `cargo run -p example-commands`.
2. Press Add item in the toolbar twice. The list shows "Items: 2".
3. Click in the "Shortcut for Add item" field and type `abc`.
4. Press Command+Z.

## Expected

The field's typing is undone, and the list still has 2 items, as Ctrl+Z does on Windows and Linux.

## Actual

Item 2 is removed ("Items: 1"), and `abc` stays in the field.

## Notes

- The native menu bar is built in `crates/dovetail-desktop/src/platform/macos.rs`. `key_equivalent` gives each menu item its key, so AppKit runs the item before the key reaches winit.
- On Windows and Linux the menus are drawn in the window, and a focused text field gets its keys first. So this happens only on macOS.
- Redo (Command+Shift+Z) and any other menu shortcut that a text field also uses are likely to have the same problem.
- A fix: when a text field has focus, the menu item's action, or AppKit's key-equivalent handling, sends the key to the window first, and runs the command only if the field does not use it.
- Workaround: none. The text field has no context menu, and no other key undoes its typing.
