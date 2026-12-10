# M34 — Settings that last

| Field | Value |
|---|---|
| ID | M34 |
| Status | Done |
| Depends on | M10, M11, M19 |
| Last updated | 2026-12-09 |

## Summary

Applications keep the user's settings between runs with `Settings`: named values in a text file in `settings_dir`, read at start and written safely after each event. Every file Dovetail keeps is now written through one helper, `write_whole`, so a crash never leaves half a file.

## Scope

- **In:** `Settings` and `Setting<T>` in `dovetail-core`.
- **In:** the file format: a version line, then `name = value` lines in order of name.
- **In:** `write_whole`, used by `Settings`, `SavedWindows`, `Dock`, `RecentFiles`, `Document` and `Recovery`.
- **In:** headless tests for reading, writing, wrong lines, values that do not parse, and unreadable files.
- **In:** `examples/themes` keeps its choices, with a self-test that opens it again.
- **In:** guide chapter 7 keeps Garden Planner's theme and shortcuts with `Settings`.
- **Out:** structured settings (lists, derived structs); applications write these as text of their own.
- **Out:** two copies of an application writing at once; the last write wins.
- **Out:** the system's own stores (registry, `NSUserDefaults`).
- **Out:** a settings window built from the values.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | An application keeps a value with `Settings`, and reads it back after it is closed and opened again, checked by a self-test on Windows, Linux and macOS. | Met | `cargo run -p example-themes -- --self-test`; CI step "Themes self-test (M14, M34)" on all three systems. |
| 2 | A file with a wrong line keeps its other values, and the error is reported, checked by a test. | Met | `a_file_with_wrong_lines_keeps_its_other_values` (`dovetail-core/tests/kept_settings.rs`), `wrong_lines_are_skipped_and_the_rest_kept` (`kept.rs`). |
| 3 | A write stopped part way leaves the old file whole, for `Settings`, `SavedWindows`, `Dock` and `RecentFiles`, checked by a test. | Met | `a_write_stopped_part_way_leaves_the_old_file_whole`; `a_write_that_fails_leaves_the_old_file_whole` in `kept_settings.rs` and `saved.rs`; `dovetail-docking/tests/kept_file.rs`; `a_recent_list_that_cannot_be_written_is_left_whole`. |
| 4 | Chapter 7 of the guide keeps Garden Planner's theme with `Settings`, checked by its self-test. | Met | `cargo run -p example-guide --bin chapter-07 -- --self-test`, on Windows and in CI on all three systems. |
| 5 | D0041 is Accepted, or replaced by a decision that is. | Met | Accepted on 2026-12-09. |

## Decisions

### D0041 — Settings that last: named values in a text file, kept by core, written safely (Accepted, 2026-12-09)

- **Decision:** `dovetail-core` has `Settings`: named values kept in a text file, read at start and written safely when one changes. Core still has no dependencies.
- **The type:**
  - made while a component builds, with `use_state(Settings::new).get()`. It is `Copy` (a handle round a signal), like `RecentFiles`;
  - `keep_in_file(path) -> Result<(), KeepFileError<SettingsReadError>>` reads the file and from then on writes it. A missing file is no error. An unreadable file gives no values and is left until a value changes. The file's values replace any set before;
  - `get::<T: FromStr>(name) -> Option<T>`: `None` if missing or not a `T`. Makes the building component a reader of that name only;
  - `set(name, value: impl Display)` and `remove(name)`. A name that is not allowed panics: names are constants in code;
  - `names(prefix) -> Vec<String>` lists kept names in order, such as every `shortcut.` name. It does not make the component a reader;
  - `setting::<T>(name: &'static str, default) -> Setting<T>`: a `Copy` handle with `get`, `set`, `reset` and `name`. The default is kept as text and must read back as written, or it panics. A control wanting a `Signal` gets one from the component, which copies changes back in its handler;
  - also `write_error`, `flush`, `to_text` and `Default`.
- **The file:** UTF-8 text a person can mend.
  - first line `dovetail-settings 1` (a byte order mark before it is allowed);
  - then `name = value` lines, in order of name, so the file does not change when nothing has;
  - names are letters, digits, `.`, `-` and `_`;
  - a value is the rest of the line after `=`, trimmed; line breaks and backslashes are written `\n` and `\\`;
  - blank lines and lines starting `#` are skipped;
  - a wrong line is skipped and reported (`WrongLine` with its number, in `SettingsReadError`); the rest are kept. No version line: no values and line 1 is wrong. No older format is read.
  - the usual file is `settings.txt` in `settings_dir(app)`; the application chooses the path, so it may keep several.
- **Writing safely:** `write_whole(path, bytes)` in `files.rs` writes `name.saving`, calls `sync_all`, then renames it over the file. On failure it removes the fresh file and leaves the old one. It does not make the folder, like `std::fs::write`: a document saved to a missing folder must fail. Kept files make their folder first.
- **Writes are grouped:** the first change starts a timer with no delay (`Task::after`), which writes once after the waiting events are handled, at most once a frame. A waiting change is also written when the settings' component goes, and in a panic through `on_panic`.
- **Why:** each application wrote its own file and got folder, format, errors and safe writing wrong; `SavedWindows`, `Dock` and `RecentFiles` wrote in place and could be left half written.
- **Consequences:** a kept type needs `FromStr` and `Display`. Structured settings are the application's own text or file. Two copies running at once: last write wins.
- **Rejected:** TOML or JSON (a parser or dependency in core); the system's own stores (three ways to test, `unsafe` outside the platform folder, not readable by a person); one file for everything Dovetail keeps (a broken one would lose all); `value::<T>(name, default) -> Signal<T>` (core's `Signal` has no hook on set, and the file would be written inside `set`); no handle (every application writes the same lines); a derived struct (needs a derive macro and nested format).

## Built

- `crates/dovetail-core/src/kept.rs`: `Settings`, `Setting<T>`, `SettingsReadError`, `WrongLine`; readers kept per name; exported from core and the facade. Doctest: a component keeping a zoom setting.
- `crates/dovetail-core/src/files.rs`: `write_whole` (with an inner `write_whole_with` for tests); refuses a path with no file name with `InvalidInput`. Doctest.
- `crates/dovetail-core/src/reactive.rs`: crate-private `Signal::get_untracked`, so `Settings` reads its store without tracking every value.
- Moved onto `write_whole`: `SavedWindows` (`dovetail-core/src/saved.rs`), `Dock` (`dovetail-docking/src/views.rs`), `RecentFiles` (`dovetail-documents/src/recent.rs`), `Document` and `Recovery` (snapshot's fresh file is `name.recover.saving`).
- `crates/dovetail-theme/src/names.rs`: `Display`, `FromStr` and `name()` for `ThemeMode` (`system`, `light`, `dark`) and `Density` (`comfortable`, `compact`); reading ignores case, does not trim; `ParseChoiceError` names what was expected.
- `examples/themes`: keeps `theme` (`light`, `dark`, `custom`, `system`) and `look.compact`, `look.islands`, `look.flat`. `--settings <folder>` chooses the folder, else `settings_dir("dovetail-themes")`. The self-test chooses dark and compact, closes the window, checks the file, and runs again with `--self-test --reopen <folder>`.
- `.github/workflows/ci.yml`: step "Themes self-test (M14, M34)", under `xvfb-run` on Linux.
- `examples/guide` chapters 7 to 10: `kept_settings(dir)`, `ThemeChoice` holding a `Setting<ThemeMode>` kept as `theme`, shortcuts kept as `shortcut.<command id>` read with `names("shortcut.")` and `get::<Shortcut>`. Chapter 7's self-test shows `MainWindow` again on the same folder.
- [07-windows.md](../guide/07-windows.md), "Settings that last".
- Tests: `kept.rs` unit tests (format), `dovetail-core/tests/kept_settings.rs` (store, with `Tree`), `files.rs` (6), `saved.rs`, `dovetail-docking/tests/kept_file.rs`, `dovetail-documents/tests/documents.rs`, theme names (3).
- AGENTS.md rule, and the same rule in the `AGENTS.md` that `dovetail new` writes (checked by `new.rs`'s test); [crates.md](../architecture/crates.md) note; glossary entry "Settings".
- `crates/dovetail-core/src/files.rs`: `app_settings_dir()`, the application's own folder, named by its identity's id, or its name. The log's folder (`log_file.rs`) is `logs` in it, so settings and log are in one folder ([#43](https://github.com/obsidianreachltd/dovetail-ui/issues/43)). Guide chapters 6 to 10, `examples/documents` and the notes `dovetail new` writes use it. Test: `the_log_is_in_the_applications_settings_folder`; doctest.

## Left to do

Nothing.

## Notes

- **One safe write of 1 KB on Windows 11:** about 0.75 ms without `sync_all`, 1.2 ms median with it (up to 3 ms). That is why writes are grouped once a frame and not done on each `set`.
- **The Linux recent-files list (`dovetail-desktop/src/xbel.rs`) does not use `write_whole`,** though D0041 says it moves. Other programs write the same file, so its fresh file has the process id in its name. It already renames a fresh file, so it is never half written.
- **Renaming can fail on Windows** while another program, such as a virus scanner, has the file open. `write_error` says why, and the next change tries again; the old file stays whole.
- **A wrong line is lost the next time the file is written,** since it was skipped. This is by design.
- **Store tests use `Tree`, not `TestUi`,** because `dovetail-testing` depends on core.
- **The program ends with its last window,** so a self-test that opens an application again must run it a second time.
- **In the guide, the settings window's component is also called `Settings`,** so the chapters write the type as `dovetail::Settings`.
- The settings in `dovetail-core/src/settings.rs` are the system's (less motion, text size), not these.

## Follow-up

- A change still waiting when the process ends without closing its windows or panicking, as after `std::process::exit`, is lost. At most one event's changes.
- `names` does not make the component a reader, so a component listing names is not built again when one is added. Add a reader for a prefix if an application needs it.
- Rename the guide's settings window component (for example to `SettingsPane`) so the guide can import `Settings`. Next guide review.
- `RecentFiles::new(app, limit)` still names its folder itself, so `recent.txt` can land outside `app_settings_dir()`. Make it use the application's folder, or remove it in favour of `kept_in`, as an API change.
- `settings_dir` is reached as both `dovetail::settings_dir` and `dovetail::desktop::settings_dir`. Keep one.
- `rustdoc` with warnings as errors fails on `dovetail-theme` for a redundant link target in `lib.rs`. CI does not run that check. Fix with R01's API documentation.
