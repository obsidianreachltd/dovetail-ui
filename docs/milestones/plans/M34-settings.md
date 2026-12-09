# M34 plan — Settings that last

| Field | Value |
|---|---|
| ID | M34 |
| Status | Done |
| Overview | [M34 overview](../overviews/M34-settings.md) |
| Last updated | 2026-12-09 |

## Goal

Give applications a way to keep the user's settings between runs: named values in a text file in `settings_dir`, written safely, as [D0041](../../decisions/D0041-settings-store.md) proposes.

## Starting point

- **The folder:** `settings_dir(app)` in `dovetail-core`'s `files.rs` gives the settings folder on each system. The facade also has it as `dovetail::desktop::settings_dir`.
- **Reading a kept file:** `files.rs` has `KeepFileError<E>` and `read_kept`, which treats a missing file as no error. `SavedWindows` and `Dock` use them.
- **Three kept files that are written in place,** with `std::fs::write`, so a crash while writing can leave half a file:
  - `SavedWindows::write` in `dovetail-core/src/saved.rs`;
  - `Dock`'s `save` in `dovetail-docking/src/views.rs`;
  - `RecentFiles::keep` in `dovetail-documents/src/recent.rs`.
- **Three writers that already write a fresh file and rename it,** each with its own code:
  - `write_whole` in `dovetail-documents/src/document.rs`, which writes `name.saving` and removes it when the write fails;
  - `Recovery` in `dovetail-documents/src/recovery.rs`;
  - the Linux recent-files list in `dovetail-desktop/src/xbel.rs`.
  None of them calls `sync_all` before renaming.
- **Readers that are built again:** `dovetail-core/src/settings.rs` keeps a set of readers (`ComponentId`) for each system setting, and builds again only the readers of a setting that changed (M18). `Settings` can keep readers for each name in the same way.
- **No hook on a signal:** `Signal` in `reactive.rs` has no way to run code when it is set, and core has no effects. So D0041's `value::<T>(name, default) -> Signal<T>`, "a signal that keeps each change it is given", cannot be built as written. Step 1 settles this.
- **The guide's chapter 7** keeps Garden Planner's theme and changed shortcuts in its own `Kept` type, a plain `settings.txt` of lines such as `theme 2` and `shortcut plant.add Mod+Shift+G`, written in place. The theme is kept as an index into `MODES`. Its self-test reads the file back. `docs/guide/07-windows.md` says this lasts until M34 is done.
- **`ThemeMode`** in `dovetail-theme` has neither `FromStr` nor `Display`, so it cannot be kept by name.
- **`examples/themes`** chooses a theme and has switches for compact density, islands and the flat look, with a self-test. It keeps nothing between runs.

## Steps

1. [x] **Settle D0041, then accept it.** Settle these points, write the answers into D0041 while it is still Proposed, and set it to Accepted (criterion 5):
   - **`value`:** replace `value::<T>(name, default) -> Signal<T>` with a small handle, `Setting<T>`, that is `Copy`, has `get()` and `set(value)`, and writes through `Settings`. The alternative is a hook on `Signal` that runs when it is set, which changes core's reactive code for one user. See below.
   - **Listing names:** add `names(prefix) -> Vec<String>`, so chapter 7 can find every `shortcut.` name. D0041 has no way to list them.
   - **Spaces round a value:** a value is the rest of the line after `=`, trimmed. Leading and trailing spaces are not kept. This is simpler than escaping them, and settings rarely need them.
   - **A name that is not allowed** (`set` with a space in the name, say) is a mistake in the program, so `set` panics, saying why. Names are constants in code.
   - **Writing safely also syncs:** the helper calls `sync_all` on the fresh file before it renames it, so a power cut cannot leave an empty file. Step 2 measures what this costs.
   - **Files without the version line,** such as chapter 7's old `settings.txt`, are read as no values and give a format error. Nothing has been released, so nothing needs to move from the old format.
   - **Done on 2026-12-09:** the user chose the `Setting<T>` handle, made with `Settings::setting`. D0041 now has the handle, `names(prefix)`, trimmed values, the panic on a name that is not allowed, syncing before the rename, and files without a version line. The signal and having no handle are listed under its alternatives. D0041 is Accepted, which meets criterion 5.
2. [x] **Safe writing in `files.rs`:** a public `write_whole(path, bytes)`, exported from `dovetail-core`. It:
   - makes the folder if needed;
   - writes `name.saving` beside the file, calls `sync_all`, and renames it over the file;
   - removes `name.saving` when any of this fails, and returns the system's error.
   
   Unit tests: a fresh file; replacing a file; a folder that cannot be written; and a write that fails part way, through an inner function that takes the writer, leaves the old file whole and no `.saving` file behind. Measure one write of a 1 KB file on Windows, with and without `sync_all`, and record it here.
   - **Done on 2026-12-09:** `write_whole` in `dovetail-core/src/files.rs`, exported from core and so from the facade. An inner `write_whole_with` takes the code that fills the fresh file, so a test can stop it part way. A path with no file name is refused with `InvalidInput`. Six tests: a fresh file in a new folder, replacing a file, a write stopped part way, a `.saving` path that cannot be made, a folder that cannot be made, and a path with no file name.
   - **Measured** on Windows 11 with the same code outside the crate: 200 writes of a 1 KB file, twice each way. Without `sync_all` a write takes 0.74 to 0.77 ms (median), 0.87 to 0.90 ms at the 90th percentile. With it, 1.18 to 1.25 ms (median), 1.45 to 1.49 ms at the 90th percentile, and up to 3 ms.
   - **What it means:** syncing adds about half a millisecond, which is worth paying for a file that cannot be lost. But a write is then over the millisecond that the risk below allows, so step 4's `Settings` groups its writes: a `set` marks the file to be written, and it is written once at the end of the frame.
   - **Done differently, in step 3:** `write_whole` no longer makes the folder, like `std::fs::write`. Saving a document into a folder that is not there must fail, and `failures_change_nothing` in `dovetail-documents` checks that. The kept files make the settings folder first, as they did before. The test of a folder that cannot be made became `a_missing_folder_is_an_error_and_is_not_made`.
3. [x] **Move every kept file onto it:**
   - `SavedWindows`, `Dock` and `RecentFiles`, which write in place today;
   - `Document` and `Recovery`, whose own copies are removed, and `xbel.rs`, whose error type stays a `String`.
   
   Each of the first three gets a test for criterion 3: the old file is kept whole when the write fails. A folder made at the `.saving` path makes the fresh file impossible to create.
   - **Done on 2026-12-09:**
     - `SavedWindows`, `Dock` and `RecentFiles` make their folder, then write with `write_whole`. `Document`'s own `write_whole` and `Recovery`'s `.recover-new` file are gone: both use core's. A recovery snapshot's fresh file is now `name.recover.saving`, which the search for `.recover` files does not pick up;
     - the tests for criterion 3: `a_write_that_fails_leaves_the_old_file_whole` in `saved.rs`, `dovetail-docking/tests/kept_file.rs`, and `a_recent_list_that_cannot_be_written_is_left_whole` in `dovetail-documents/tests/documents.rs`. Each also checks that the next change writes the file. With the old code each fails, since writing in place does not need the `.saving` path;
     - the docking, documents and multi-window self-tests pass on Windows.
   - **Done differently:** `xbel.rs` is left as it was. The Linux recent-files list is shared with other programs, so its fresh file has the process id in its name, and two programs writing at once do not use the same one. `write_whole`'s single `.saving` name would lose that. It already renames a fresh file, so it is never half written. D0041 says it moves to the helper. It is Accepted and not edited, and this note records the difference.
4. [x] **`Settings` in `dovetail-core`,** in a new `kept.rs` module, since `settings.rs` is the system's settings:
   - `Settings::new()`, made with `use_state(Settings::new).get()`. Cloning shares it, like `SavedWindows`;
   - `keep_in_file(path) -> Result<(), KeepFileError<SettingsReadError>>`. A missing file is no error. A wrong line is skipped, the other values are kept, and the error says which lines were wrong (criterion 2). A file that cannot be read gives no values and is left until a value changes;
   - `get::<T: FromStr>(name) -> Option<T>`, which makes the component building a reader of `name`;
   - `set(name, value: impl Display)`, `remove(name)`, `names(prefix)`, and `write_error()`, as `SavedWindows` has;
   - `setting::<T>(name, default) -> Setting<T>`, the handle from step 1;
   - `to_text()` and the reading code, public in the crate, so tests can check the format.
   
   It writes only when the text changed, at most once a frame, as step 2's measurement asks, and builds again only the readers of the names that changed. Find where the desktop ends a frame, and write there. Tests without a desktop write when they ask, or when `Settings` is dropped. Export `Settings`, `Setting` and `SettingsReadError` from core and the facade.
   - **Done on 2026-12-09,** in `dovetail-core/src/kept.rs`, exported from core and so from the facade:
     - `Settings` is a small handle that can be copied, like `RecentFiles`, rather than shared by cloning. It holds a signal, so a `Setting<T>` can hold it and still be `Copy`. Its values sit behind the signal in a shared cell, and it keeps its own readers for each name, as `settings.rs` does. A crate-private `Signal::get_untracked` reads the cell without making the component a reader of every value;
     - `Setting<T>` holds the `Settings`, the name and nothing else. `setting(name, default)` keeps the default as text in the store, so the handle stays `Copy` for any `T`. Its name is a `&'static str`, since names are written in the program. It has `get`, `set`, `reset` and `name`. A default that does not read back as written panics, saying so;
     - **Done differently: writing once a frame.** The desktop has no hook at the end of a frame. Instead, the first change starts a timer with no delay (`Task::after`), and the timer writes the file. The desktop runs timers once it has handled the events waiting, so every change made while handling them is written once. That is at most once a frame, and needs nothing new in the desktop;
     - **written when the settings go:** a change still waiting is written when the component that made the settings goes. `flush()` writes at once, for tests and for applications that must be sure. Step 7 checks that closing the example's window writes it, since a process that ends without removing its components would not;
     - `WrongLine` gives each skipped line's number and what was wrong, and `SettingsReadError` lists them. A file without the version line gives one wrong line, line 1, and no values. A byte order mark before the version line is allowed;
     - the file's values replace any set before `keep_in_file`. `names(prefix)` does not make the component a reader;
     - `Settings` also has `Default`, which clippy asks for, and `to_text()`.
5. [x] **The file format,** as D0041 sets out: `dovetail-settings 1`, then `name = value` lines in order of name, with `\n` and `\\` escaped, and blank and `#` lines skipped. Tests without a window:
   - text written and read back is the same, including line breaks, backslashes, `=` and non-Latin text in values;
   - the file does not change when nothing has;
   - wrong lines (no `=`, a bad name, a bad escape, a wrong version line) are skipped and reported, and the rest kept;
   - a value that does not parse as `T` gives `None`;
   - a file that cannot be read (a folder at its path) gives `KeepFileError::Io`;
   - a component reading one name is built again when that name changes, and not when another does, with `TestUi`.
   - **Done on 2026-12-09,** with all of the above:
     - the format, in `kept.rs`'s unit tests: values read back as written (line breaks, backslashes, `=`, non-Latin names and values, an empty value), order of name, trimming, comments and blank lines, wrong lines skipped and reported with their numbers, files without the version line (chapter 7's old format, an empty file, version 2), a byte order mark, and which names are allowed;
     - the store, in `dovetail-core/tests/kept_settings.rs`, with a `Tree` rather than `TestUi`, since `dovetail-testing` depends on core and core's tests already use `Tree`: writing once the event is handled and reading on the next run, values that do not parse as `T`, not writing when nothing changed, writing when the settings go, a file with a wrong line (criterion 2), a file that cannot be read, a write that fails (criterion 3), readers built again by name, a setting's default, and a name that is not allowed.
6. [x] **Themes that can be kept:** `FromStr` and `Display` for `ThemeMode` (`system`, `light`, `dark`) and `Density` (`comfortable`, `compact`) in `dovetail-theme`, with tests that each reads back as written.
   - **Done on 2026-12-09,** in `dovetail-theme/src/names.rs`. Each also has `name()`, which gives the same text. Reading ignores case, so a file mended by hand with `Dark` still reads, but does not trim, since `Settings` already does. Text that is not a name gives a `ParseChoiceError`, exported from the crate, which says the names it expected. Three unit tests: each mode and each density reads back as written, and other text says what was expected.
7. [x] **The example:** `examples/themes` keeps its theme and its three look switches with `Settings`, in a folder given by `--settings <folder>` or, without it, in `settings_dir("dovetail-themes")`. The self-test (criterion 1):
   - uses a fresh folder of its own;
   - chooses the dark theme and compact density, and closes the window;
   - opens the application again, with a new `Settings` from the same file, and checks that both came back;
   - checks the file's text.
   
   CI already runs the example's self-test on Windows, Linux and macOS.
   - **Done on 2026-12-09:**
     - the example keeps its theme as `theme` (`light`, `dark`, `custom` or `system`, with `Display` and `FromStr` on the example's `Choice`) and its switches as `look.compact`, `look.islands` and `look.flat`. The chooser takes a `Setting<Choice>` and the switches each a `Setting<bool>`, in place of the signals they had. `App` takes the folder, from `--settings <folder>` or `settings_dir("dovetail-themes")`;
     - **done differently: the window opens again in a second run.** The program ends with its last window, so the self-test cannot open it again in the same run. After every theme passes, it chooses the dark theme and compact density and closes the window in the same callback, so only closing can write the change. It checks the file's text, then runs the example again with `--self-test --reopen <folder>`. The second run checks that the window is dark and compact. This also checks the open point from step 4: closing a window removes its components, so a change still waiting is written. With the write on drop turned off, the self-test fails;
     - it passes on Windows;
     - **CI did not run this self-test,** though this step said it did. A "Themes self-test (M14, M34)" step now runs it on all three systems, under `xvfb-run` on Linux. Criterion 1 is met once it passes there.
8. [x] **The guide's chapter 7** (criterion 4):
   - `Kept` goes. Garden Planner keeps `theme = dark` and `shortcut.plant.add = Mod+Shift+G` with `Settings`, and lists shortcuts with `names("shortcut.")`;
   - the theme is kept by name with `ThemeMode`, not as an index into `MODES`;
   - the self-test checks the kept file in the new format, and that the theme comes back after the window is opened again;
   - copy the samples again with `GUIDE_SAMPLES=write cargo test -p example-guide --test samples`, and rewrite the text round them in `07-windows.md`, removing "until M34 is done".
   - **Done on 2026-12-09:**
     - `Kept` is gone from chapters 7 to 10, which each carry Garden Planner forward. `kept_settings(dir)` makes a `Settings` kept in `settings.txt`. `ThemeChoice` holds a `Setting<ThemeMode>`, kept as `theme`, so the theme's `Select` keeps the choice just by setting it. Shortcuts are kept as `shortcut.` and the command's id, and read back with `names("shortcut.")` and `get::<Shortcut>`;
     - the chapter's settings window component is already called `Settings`, so the chapters write the type as `dovetail::Settings`, and the guide says why. The variable is still `kept`, which kept the changes to the samples small;
     - chapter 7's self-test checks the file in the new format, then shows `MainWindow` again on the same folder and checks that the theme is Dark and Add plant's shortcut is the one set. Chapters 7 to 10 pass their self-tests on Windows;
     - the samples were copied again: chapter 7's settings, kept, kept-read, shortcuts and apply-shortcuts samples, and chapter 9's `App`. The section "Settings that last" in `07-windows.md` now explains `Settings`, the file, safe writing and `setting`. Chapter 9's text needed no change. M33's plan and report still say the guide shows a plain file, which was true when they were written;
     - the scripts that made these changes wrote Windows line endings into some files. They were turned back into Unix ones, as `.gitattributes` asks.
9. [x] **Writing it down:**
   - a line in `AGENTS.md`'s framework rules: keep the user's choices in `Settings`, not in files of your own. Add the same rule to the `AGENTS.md` that `dovetail new` writes, and to its test in `new.rs`;
   - `docs/architecture/crates.md` and the glossary, where they need it;
   - the API documentation for `Settings`, `Setting` and `write_whole`, with a short example.
   - **Done on 2026-12-09:**
     - `AGENTS.md` has a line under "Writing framework code": keep the user's choices in `Settings`, not in files of your own, and a file the framework keeps is written with `write_whole`. The `AGENTS.md` that `dovetail new` writes has the same rule for applications, and `new.rs`'s test checks it is there;
     - `crates.md` has a "From M34" note on `Settings`, `write_whole` and the theme's names. The glossary has "Settings", told apart from the system's settings;
     - `Settings`'s example is now a doctest that runs: a component that keeps a zoom setting in a file. `write_whole` has a short doctest too. `rustdoc` with warnings as errors passes for `dovetail-core`.

10. [x] **The report,** then the status in the overview, this plan and the matrix.
   - **Done on 2026-12-09,** after the themes self-test passed in CI on Windows, Linux and macOS on commit `fded4ac`, which met criterion 1. The [report](../reports/M34-settings.md) lists the follow-ups.

## Prototypes and open decisions

- **[D0041](../../decisions/D0041-settings-store.md)** was Proposed. Step 1 settled it, and it was Accepted on 2026-12-09.
- **`value` as a signal or a handle:** a `Signal` cannot write the file when it is set, because core has no hook on a signal. Decided on 2026-12-09: the handle. The choice was:
  - **A `Setting<T>` handle (proposed):** `Copy`, with `get` and `set`. It reads like a signal and is built on `Settings`, with no change to the reactive code. A control that wants a `Signal` is given one by the component, which copies changes back in its handler.
  - **A hook on `Signal`,** run when it is set: controls could take the signal directly. But it changes core's reactive runtime, and a hook that writes a file would run inside `set`, wherever that is.
  - **No `value` at all:** components call `get` while building and `set` in handlers. This is the smallest, but every application writes the same few lines.
- **No prototype is needed.** The parts are small and the patterns are already in the code: readers for each setting in `settings.rs`, kept files in `saved.rs`, and the fresh-file write in `document.rs`.

## Risks

- **Renaming fails on Windows while another program has the file open,** such as an indexer or a virus scanner. The write fails, `write_error` says why, and the next change tries again, as kept files do today. The old file stays whole.
- **Writing on every change can be slow,** for example while a slider is dragged, now that each write syncs. Step 2 measures it. If one write takes more than a millisecond on Windows, `Settings` writes once at the end of the frame instead of on each `set`. Step 2 measured about 1.2 ms, so `Settings` writes once a frame.
- **A wrong line is lost the next time the file is written,** because it was skipped. That matches "a line that is wrong is skipped" in D0041, and the error says which line. Keeping wrong lines as they were is left out.
- **Changing chapter 7 changes text that was just reviewed** in M33. Step 8 changes only the settings section and its samples, and the samples test checks the rest is the same.

## Testing

- **Unit tests in `dovetail-core`:** the format, wrong lines, values that do not parse, a file that cannot be read, writing only on change, and readers built again by name (steps 4 and 5).
- **Safe writing:** a write stopped part way, for the helper and for `SavedWindows`, `Dock` and `RecentFiles` (steps 2 and 3). The existing tests of `Document` and `Recovery` show they still save the same.
- **`dovetail-theme`:** each `ThemeMode` and `Density` reads back as written.
- **Self-tests in CI on all three systems:** `examples/themes` keeps its choices after it is opened again (criterion 1), and the guide's chapter 7 keeps Garden Planner's theme (criterion 4). Step 7 added the themes self-test to CI, which did not run it before.
- **Measurement:** one write of a 1 KB file with and without `sync_all`, on Windows, recorded in step 2.
- **No checks by hand are needed.** Nothing here depends on a person: the files and folders are the same kind on each system, and CI runs the self-tests on all three. A quick look at the kept file in each system's settings folder is enough, and CI's self-test checks its text.

## Done when

Copied from the overview. Change it in the overview first, then copy it here.

1. An application keeps a value with `Settings`, and reads it back after it is closed and opened again, checked by a self-test on Windows, Linux and macOS.
2. A file with a wrong line keeps its other values, and the error is reported, checked by a test.
3. A write stopped part way leaves the old file whole, for `Settings`, `SavedWindows`, `Dock` and `RecentFiles`, checked by a test.
4. Chapter 7 of the guide keeps Garden Planner's theme with `Settings`, checked by its self-test.
5. D0041 is Accepted, or replaced by a decision that is.
