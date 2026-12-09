# M34 report — Settings that last

| Field | Value |
|---|---|
| ID | M34 |
| Finished on | 2026-12-09 |
| Commit or tag | `fded4ac` |
| Plan | [M34 plan](../plans/M34-settings.md) |

## Summary

Applications can now keep the user's settings between runs with `Settings`: named values in a text file, read when the application starts and written safely, once each event has been handled. Every file Dovetail keeps is now written through one helper, `write_whole`, so none can be left half written. The themes example and Garden Planner in the guide keep their choices this way, and every criterion is met.

## What was delivered

- **[D0041](../../decisions/D0041-settings-store.md) Accepted,** with a `Setting<T>` handle in place of the signal it first proposed, `names(prefix)`, trimmed values, a panic on a name that is not allowed, and syncing before the rename.
- **`write_whole`** in `dovetail-core`'s `files.rs`: writes `name.saving`, syncs it to the disk, and renames it over the file. On a failure it removes the fresh file and leaves the old one as it was. Like `std::fs::write`, it does not make the folder.
- **Kept files moved onto it:** `SavedWindows`, `Dock` and `RecentFiles`, which wrote in place, and `Document` and `Recovery`, whose own copies of the same code are gone.
- **`Settings` and `Setting<T>`** in `dovetail-core`'s new `kept.rs`, exported from core and the facade:
  - `keep_in_file`, `get`, `set`, `remove`, `names`, `setting`, `write_error`, `flush` and `to_text`;
  - `SettingsReadError` and `WrongLine`, which say which lines of a file were skipped;
  - readers kept for each name, so a change builds again only the components that read that name;
  - changes written by a timer with no delay, so all the changes made while handling one event are written once, and a change still waiting is written when the settings go.
- **A crate-private `Signal::get_untracked`,** which `Settings` uses to reach its store without making the component a reader of every value.
- **Names for the theme's choices** in `dovetail-theme`'s new `names.rs`: `Display` and `FromStr` for `ThemeMode` (`system`, `light`, `dark`) and `Density` (`comfortable`, `compact`), with `name()` and `ParseChoiceError`.
- **`examples/themes`** keeps its theme and its three look switches. `--settings <folder>` chooses where. Its self-test closes the window and runs the example again to find them, and CI now runs it on all three systems.
- **The guide:** chapters 7 to 10 keep Garden Planner's theme and shortcuts with `Settings`, in place of the plain file M33 showed. The section "Settings that last" in chapter 7 explains `Settings`, the file and `setting`. Chapter 7's self-test opens Garden Planner again and finds both.
- **Documentation:** a rule in `AGENTS.md` and in the `AGENTS.md` that `dovetail new` writes, a note in `crates.md`, a glossary entry, and examples that run as doctests for `Settings` and `write_whole`.

## Results

| # | Criterion | Result | Evidence |
|---|---|---|---|
| 1 | An application keeps a value with `Settings` and reads it back after it is closed and opened again, checked by a self-test on Windows, Linux and macOS | Met | `cargo run -p example-themes -- --self-test` chooses the dark theme and compact density, closes the window, checks `settings.txt`, and runs the example again with `--reopen`, which checks that the window is dark and compact. It passed on Windows, and in CI's "Themes self-test (M14, M34)" step on Windows, Linux and macOS on commit `fded4ac`. With the write on drop turned off it fails, so it does test closing. |
| 2 | A file with a wrong line keeps its other values, and the error is reported, checked by a test | Met | `a_file_with_wrong_lines_keeps_its_other_values` in `dovetail-core/tests/kept_settings.rs`, and `wrong_lines_are_skipped_and_the_rest_kept` in `kept.rs`, which reports each wrong line with its number. |
| 3 | A write stopped part way leaves the old file whole, for `Settings`, `SavedWindows`, `Dock` and `RecentFiles`, checked by a test | Met | `a_write_stopped_part_way_leaves_the_old_file_whole` (the helper, stopped after half a value), and a test for each kept file that blocks the fresh file: `a_write_that_fails_leaves_the_old_file_whole` in `kept_settings.rs` and in `saved.rs`, `dovetail-docking/tests/kept_file.rs`, and `a_recent_list_that_cannot_be_written_is_left_whole` in `dovetail-documents`. Each would fail with the old code, which wrote in place. |
| 4 | Chapter 7 of the guide keeps Garden Planner's theme with `Settings`, checked by its self-test | Met | `cargo run -p example-guide --bin chapter-07 -- --self-test` checks the kept file, then shows `MainWindow` again on the same folder and finds the Dark theme and the new shortcut. It passed on Windows and in CI on all three systems. |
| 5 | D0041 is Accepted, or replaced by a decision that is | Met | D0041 was Accepted on 2026-12-09, after step 1 settled its open points. |

## Changes from the plan

- **`write_whole` does not make the folder.** Saving a document into a folder that is not there must fail, and a test in `dovetail-documents` checks that. The kept files make the settings folder themselves, as they did before.
- **The Linux recent-files list (`xbel.rs`) did not move to `write_whole`.** Other programs write the same file, so its fresh file has the process id in its name, which a single `.saving` name would lose. It already renames a fresh file, so it is never half written. D0041 says it moves; it is Accepted and was not edited, and the plan records the difference.
- **`Settings` can be copied,** like `RecentFiles`, rather than shared by cloning, so a `Setting<T>` can hold it and still be `Copy`.
- **Writes are grouped by a timer with no delay,** not at the end of a frame. The desktop has no hook there, and the timer runs once the waiting events are handled, which is at most once a frame.
- **`flush`, `Setting::reset`, `Setting::name`, `to_text` and `Default`** were added beyond D0041, for tests, for clippy and for convenience.
- **The store's tests use `Tree`, not `TestUi`,** since `dovetail-testing` depends on core.
- **The themes self-test opens the example again in a second run,** since the program ends with its last window.
- **CI did not run the themes self-test,** though the plan said it did. A step was added.
- **Chapters 8 to 10 changed too,** since they carry Garden Planner's code forward. The chapters write the type as `dovetail::Settings`, since the settings window's component is already called `Settings`.

## Known issues

- None. The open bugs in the [bug list](../../bugs/README.md) are not about this milestone's work.

## Measurements

| What | Platform | Result |
|---|---|---|
| One safe write of a 1 KB file, without `sync_all` (median of 200, twice) | Windows 11 | 0.74 to 0.77 ms; 0.87 to 0.90 ms at the 90th percentile |
| One safe write of a 1 KB file, with `sync_all` (median of 200, twice) | Windows 11 | 1.18 to 1.25 ms; 1.45 to 1.49 ms at the 90th percentile, up to 3 ms |

## Follow-up

- **A change waiting when the process ends without closing its windows,** as after a panic or `std::process::exit`, is lost: at most what was changed while handling one event. [M29](../overviews/M29-diagnostics.md), which catches a panic on the UI thread and saves what it can, should flush `Settings` too.
- **`names` does not make the component a reader,** so a component that lists names is not built again when one is added. Garden Planner reads them only at start. Add a reader for a prefix if an application needs it.
- **A wrong line is lost the next time the file is written.** Keeping it as it was is left out, as the plan's Risks say.
- **Chapter 7's settings window component shares its name with `dovetail::Settings`.** Renaming the component, for example to `SettingsPane`, would let the guide import the type. Worth doing in the next review of the guide.
- **`rustdoc` with warnings as errors fails on `dovetail-theme`** for a redundant link target in `lib.rs`, from before this milestone. CI does not run that check. Fix it with R01's API documentation.
