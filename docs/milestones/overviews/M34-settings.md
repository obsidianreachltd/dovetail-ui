# M34 — Settings that last

| Field | Value |
|---|---|
| ID | M34 |
| Status | Done |
| Depends on | M10, M11, M19 |
| Plan | [M34 plan](../plans/M34-settings.md) |
| Report | [M34 report](../reports/M34-settings.md) |

## Summary

Give applications a way to keep the user's settings between runs: named values in a text file in `settings_dir`, written safely, as [D0041](../../decisions/D0041-settings-store.md) proposes.

## Why it matters

- **Most applications keep the user's choices,** such as a theme or a unit. Dovetail has no way to do this, so each application writes a file of its own.
- **[M33](M33-guide-gaps.md)'s review of the guide found the gap.** Garden Planner's theme is lost when it closes. Until this milestone is done, the guide shows a plain file in `settings_dir`.
- **The files Dovetail already keeps can be left half written.** `SavedWindows` ([M19](M19-window-management.md)), `Dock` ([M10](M10-docking.md)) and `RecentFiles` ([M11](M11-documents.md)) write in place, so a crash while writing breaks the file.

## What it includes

- **`Settings` in `dovetail-core`,** as D0041 sets out: `keep_in_file`, `get`, `set`, `remove`, and `value` for a signal that keeps its changes.
- **The file format:** a version line, then `name = value` lines in order of name.
- **Safe writing:** a helper in `dovetail-core`'s `files.rs` that writes a fresh file and renames it over the old one. `Settings`, `SavedWindows`, `Dock` and `RecentFiles` all use it.
- **Tests without a window** for reading, writing, wrong lines, values that do not parse, and a file that cannot be read.
- **An example:** an example that keeps a setting, with a self-test that closes it and opens it again.
- **The guide:** chapter 7 keeps Garden Planner's theme with `Settings`, in place of the plain file M33 shows.

## What it leaves out

- **Structured settings,** such as lists or a struct the application derives. Applications write these as text of their own for now.
- **Two copies of an application writing at once.** The one that writes last wins.
- **The system's own stores,** such as the registry or `NSUserDefaults`, as D0041 explains.
- **A settings window built from the values.** Applications build their own with the controls.

## Done when

1. An application keeps a value with `Settings`, and reads it back after it is closed and opened again, checked by a self-test on Windows, Linux and macOS.
2. A file with a wrong line keeps its other values, and the error is reported, checked by a test.
3. A write stopped part way leaves the old file whole, for `Settings`, `SavedWindows`, `Dock` and `RecentFiles`, checked by a test.
4. Chapter 7 of the guide keeps Garden Planner's theme with `Settings`, checked by its self-test.
5. D0041 is Accepted, or replaced by a decision that is.
