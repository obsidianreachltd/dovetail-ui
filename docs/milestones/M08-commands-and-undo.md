# M08 — Commands and undo

| Field | Value |
|---|---|
| ID | M08 |
| Status | In progress |
| Depends on | M06 |
| Last updated | 2026-12-30 |

## Summary

Builds the shared command system in `dovetail-commands`: a command is defined once and run from menus, toolbar buttons, shortcuts and command search, with undo and redo. Document editing and undo across the framework depend on it.

## Scope

- **In:** commands with a name, a shortcut, and an enabled state.
- **In:** menu items, toolbar buttons, shortcuts and command search that all run the same command.
- **In:** the native menu bar on macOS, and in-window menus elsewhere.
- **In:** menus inside menus, in every place a menu shows.
- **In:** an undo and redo stack for edits made through commands.
- **In:** changeable shortcuts, with conflicts reported.
- **In:** what these need underneath: layers above the content, focus taken and given back, keys with nothing focused, disabled controls.
- **Out:** saving documents ([M11](M11-documents.md)).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A command that is defined once can be run from a menu item, a toolbar button, a shortcut and command search. | Met | `dovetail-commands` view tests; `example-commands --self-test` |
| 2 | Enabling or disabling a command changes every place it appears. | Met | View tests; self-test (locking); `tools/access-check/check-menus.ps1` |
| 3 | Native menus work on macOS, and in-window menus work on Windows and Linux. | Met | macOS checklist by hand 2026-12-08; self-test; Linux by hand 2026-12-08 |
| 4 | Tests show that edits made through commands can be undone and redone. | Met | `History` unit tests; self-test |
| 5 | Shortcuts can be changed, and conflicts are reported. | Met | Shortcut unit tests; self-test (Ctrl+Z refused, Ctrl+J works) |
| 6 | A menu can hold submenus, used with the pointer and the keyboard, and given to the system's menus. | Met | `crates/dovetail-commands/tests/submenus.rs`; tray menu unit tests in `dovetail-desktop`; `example-files --self-test` |

## Decisions

Settled in the plan, with no ID:

- macOS menus use Dovetail's own code in `dovetail-desktop/src/platform/macos.rs` through the Objective-C runtime ([D0013](M00-workspace-foundation.md)), not a menu library.
- Menus and command search are layers inside the window, not separate windows. They cannot pass the window's edges, so they move to fit inside it.
- A focused text field handles its own keys (Ctrl+Z, Ctrl+C and so on) before the application's commands see them, so Undo in a field undoes the typing.

### D0061 — A menu can hold menus, opened beside their items (Proposed, 2026-12-30)

- **Decision:** `MenuItem::Submenu` holds a `Menu`, so a submenu has a title and the same items as any menu, to any depth. `MenuBar`, `ContextMenu` and `TrayIcon` all take it.
- **Decision:** with the pointer, a submenu opens when the pointer has rested on its item for 250 ms, or at once with a click. An open submenu closes only when the pointer has rested on another item as long, so it can cross other items on its way in.
- **Decision:** with the keyboard, Right, Enter or Space opens a submenu with its first item highlighted. Left or Escape closes it. Tab closes every menu. Left and Right swap right to left. Where there is no submenu to open or close, they go along the menu bar as before.
- **Decision:** a submenu with no items is greyed out. One whose items are all greyed out still opens, so an empty Open Recent can say so.
- **Decision:** system menus get real submenus: `NSMenu` on macOS, a popup menu in the tray's menu on Windows, and dbusmenu children on Linux.
- **Why:** a section in a menu, as D0032 used for recent files, works for one short list only.
- **Consequences:** `RecentFiles::menu` can go in a section, as before, or in an Open Recent submenu. This replaces only D0032's statement that menus have no submenus.
- **Consequences:** `MenuItem` and `MenuItemSpec` have a new variant, so code that matches on every one must add it.
- **Consequences:** items in a menu bar's menus are now highlighted under the pointer, as a context menu's were.
- **Rejected:** opening at once under the pointer: a move towards an open submenu would close it on the way.
- **Rejected:** following the pointer's direction, as macOS does: more to go wrong, for little over a short wait.

## Built

- `crates/dovetail-core/src/element.rs`: `Style::layer` (`Layer::Fill`, `Below`, `Beside`, `TopCentre`, `At`), `Style::modal`, `Element::autofocus`, `Element::disabled` (in the accessibility tree).
- `dovetail-layout`: a layer is lifted out of its parent's box, sized and placed against the window (moved to fit), and drawn after everything else; nested layers go on top. A layer's parent stays its owning element, so keys reach it. Tab stays inside the topmost modal layer.
- `dovetail-layout` hit testing: the topmost box under the pointer, then the nearest ancestor that handles the event (presses, click focus, pointer handlers, wheel).
- `crates/dovetail-layout/tests/layers.rs`.
- `dovetail-desktop`: a short focus history per window, giving focus back when the focused element goes; keys with nothing focused go to key-handling elements that cannot take focus, topmost first.
- `NamedKey`: F1 to F12 and Insert.
- `Button::enabled` (grey, no focus, no press when off); `TextField::autofocus`; single-line fields leave Up and Down to parents.
- `crates/dovetail-commands/src/commands.rs`: `Commands` (copyable handle, made with `use_state(Commands::new)`): `define`, `set_enabled`, `enabled_when` (checked when shown or run), `is_enabled`, `run`, `info`, `list`, `search` (letters in order, favouring word starts), `set_shortcut` (refuses a clash and returns it), `reset_shortcut`, `conflicts`; `CommandInfo`, `ShortcutConflict`.
- `crates/dovetail-commands/src/shortcut.rs`: `Shortcut`, parsed from text such as `Mod+Shift+Z`, matching exact modifiers, shown as "Ctrl+Shift+Z" or "⇧⌘Z".
- `crates/dovetail-commands/src/history.rs`: `History` with `apply`, `undo`, `redo`, their names, and `add_commands` (Undo Mod+Z; Redo Mod+Y, or Mod+Shift+Z on macOS; each enabled only when possible).
- `crates/dovetail-commands/src/views.rs`: `CommandScope` (runs shortcuts after a focused field has had its keys), `CommandButton`, `Toolbar`, `MenuBar` (F10 opens, arrows move, Enter chooses, Escape or click outside closes; shortcuts shown; disabled items grey), `CommandSearch` (Mod+Shift+P; modal at top centre over a dimmed window). Roles: menu, menu item, list box, toolbar.
- `dovetail-core`: `MenuModel` and the `NativeMenus` host. On macOS the desktop installs `MacMenus` (`platform/macos.rs`) and `MenuBar` hands it its menus: `NSMenu`s with an application menu holding Quit, shortcuts as key equivalents (function and arrow keys too), and a run-time class `DovetailMenuTarget` that maps an item's tag back to its command. An item chosen by its shortcut is handed back to the window first (`UserEvent::MenuShortcut`, with the press from `MenuKey::key_event`), and its command runs only if the window does not use the key, so a focused text field gets Command+Z as it gets Ctrl+Z elsewhere.
- `crates/dovetail-commands/tests/menu_shortcuts.rs`: the press a menu shortcut hands back undoes a focused field's typing, and runs the command with nothing focused.
- `crates/dovetail-commands/tests/`: view and state tests (others added by later milestones).
- `examples/commands`: a list editor with Add, Remove last, Clear, Lock, Undo, Redo, menus, toolbar, command search, and a field that sets Add item's shortcut. `--self-test` runs Add from all four places, undoes and redoes, checks locking disables button and shortcut, and checks a shortcut clash is refused.
- `tools/access-check/check-menus.ps1`: reads menu bar, menus and toolbar through UI Automation on Windows, sees disabled items, runs an item, opens command search.
- `crates/dovetail-commands/src/menu.rs`: open menus and their submenus, shared by `MenuBar` and `ContextMenu`: the rows, the pointer and the keys (D0061). `Menu::submenu` adds one. `MenuItemSpec::Submenu` gives one to the system.

## Left to do

- [ ] Look at a tray submenu by hand on Windows, macOS and Linux, and a menu bar submenu on macOS (D0061).

## Notes

- Menu and command search pop-ups are clipped to the window, because they are layers, not windows.
- macOS trap: menu key equivalents are handled by the system before the window gets the key, unlike the other systems where a focused text field gets keys first. `chosen` in `platform/macos.rs` tells a shortcut from a click by AppKit's current event, and hands the key back to the window.

## Follow-up

- None.
