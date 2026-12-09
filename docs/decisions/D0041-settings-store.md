# D0041 — Settings that last: named values in a text file, kept by core, written safely

| Field | Value |
|---|---|
| ID | D0041 |
| Status | Accepted |
| Date | 2026-12-09 |

## Context

Most applications keep the user's choices between runs: a theme, a unit, whether a panel is shown. Dovetail has no way to do this. [M33](../milestones/overviews/M33-guide-gaps.md)'s review of the guide found the gap: Garden Planner's theme, chosen in its settings window, is lost when it closes.

What there is today:

- **`settings_dir(app)`** in `dovetail-core` gives the folder for an application's settings on each system.
- **Three objects each keep one thing,** each in a text format of its own with a version line, written whenever it changes:
  - `SavedWindows::keep_in_file`, for the windows' places ([D0029](D0029-window-management.md));
  - `Dock::keep_in_file`, for the panels' layout ([D0016](D0016-docking-foundations.md));
  - `RecentFiles::kept_in`, for recent files.
- **All three write the file in place** with `std::fs::write`, so a crash while writing can leave half a file. `Document` and `Recovery` write a fresh file and rename it over the old one, which cannot.
- **`dovetail-core`'s `settings.rs`** holds the system's settings, such as less motion and the text size. The application reads them but does not keep them.

Without an API, each application writes a file of its own, and must get the folder, the format, the errors and safe writing right by itself.

## Decision

`dovetail-core` gains `Settings`: named values, kept in a text file in `settings_dir`, read when the application starts and written safely whenever one changes. It has no dependencies, so core still has none.

### The type

- **`Settings`** is made while a component builds, with `use_state(Settings::new).get()`, like `SavedWindows`. Cloning shares it.
- **`keep_in_file(path)`** reads the file, if it is there, and from then on writes it whenever a value changes. It returns the same `KeepFileError` as `SavedWindows`. A file that is missing is not an error. A file that cannot be read gives no values, and is left as it is until a value changes.
- **`get::<T: FromStr>(name) -> Option<T>`** reads a value. A value that is missing, or does not parse as `T`, gives `None`. It remembers the component as a reader, so the component builds again when the value changes.
- **`set(name, value: impl Display)`** changes a value and writes the file. **`remove(name)`** takes one away. A name that is not allowed is a mistake in the program, since names are constants in code, so `set` panics and says why.
- **`names(prefix) -> Vec<String>`** lists the names kept that start with `prefix`, in order, such as every `shortcut.` name.
- **`setting::<T>(name, default) -> Setting<T>`** gives a handle to one setting. It is `Copy`, like a signal. Its `get()` gives the kept value, or `default`, and makes the component a reader. Its `set(value)` keeps the value and writes the file. This is how a component holds a setting it changes, such as a theme. A control that wants a `Signal` is given one by the component, which copies changes back to the handle in its handler.

### The file

- **Plain text,** UTF-8, so a person can read and mend it:
  - the first line is `dovetail-settings 1`;
  - each line after it is `name = value`;
  - names are made of letters, digits, `.`, `-` and `_`, and are kept in order of name, so the file does not change when nothing has;
  - a value is the rest of the line after `=`, trimmed, so spaces at its start and end are not kept. A line break or backslash in a value is written as `\n` or `\\`;
  - a blank line, or a line that starts with `#`, is skipped.
- **A line that is wrong is skipped,** and `keep_in_file` reports it as a format error, but the other values are kept. A file without the version line gives no values and a format error. Nothing has been released, so no older format is read.
- **The default file** is `settings.txt` in `settings_dir(app)`. The application chooses the path, so it can keep more than one.

### Writing safely

- **A new helper in `dovetail-core`'s `files.rs`** writes a kept file safely: it writes a fresh file beside the old one, syncs it to the disk, then renames it over the old one. A crash or a power cut leaves either the old file or the new one, never half of one.
- **`Settings`, `SavedWindows`, `Dock` and `RecentFiles`** all write through it. `Document`, `Recovery` and the Linux recent-files list already write this way, each with code of its own, and move to it.

## Consequences

- An application keeps the user's choices in a few lines, without choosing a folder or a format of its own.
- The guide's chapter 7 can keep Garden Planner's theme, as [M33](../milestones/overviews/M33-guide-gaps.md) wants.
- The three files Dovetail already keeps can no longer be left half written.
- The work goes in a milestone of its own, [M34](../milestones/overviews/M34-settings.md). Until it is done, the guide shows a plain file in `settings_dir`.
- Values are text, so a type that is kept needs `FromStr` and `Display`. Structured settings, such as a list, are written by the application as text of its own, or kept in a file of its own.
- Two copies of the application running at once write the same file, and the one that writes last wins. Merging their changes is left out.

## Alternatives considered

- **No API, and the guide shows a file:** each application would get the format, the errors and safe writing right by itself, and most would write in place. It is what the guide shows until M34 is done.
- **A format such as TOML or JSON:** needs a parser in core, which has no dependencies, or a dependency and a decision record. `name = value` lines cover what settings need.
- **The system's own store** (the registry on Windows, `NSUserDefaults` on macOS, and `dconf` or a file on Linux): three ways to test, `unsafe` code outside the platform folder, and a store a person cannot read or copy. A text file in `settings_dir` is what Linux applications use anyway.
- **One file for everything Dovetail keeps,** with the windows, the dock and recent files inside it: their formats are already settled and each writes often. Keeping them apart means a broken one does not lose the others.
- **`value::<T>(name, default) -> Signal<T>`,** a signal that keeps each change it is given, as this record first proposed: core's `Signal` has no hook that runs when it is set, and core has no effects. Adding one would change the reactive runtime for one user, and would write a file inside `set`, wherever that is. Chosen against on 2026-12-09, for the `Setting<T>` handle.
- **No handle at all,** with components calling `get` while they build and `set` in handlers: smaller, but every application would write the same few lines.
- **Settings as a struct the application derives**, read and written whole: needs a derive macro and a format for nested values. Named values are smaller, and a struct can be built on them later.
