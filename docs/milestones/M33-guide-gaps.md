# M33 — Guide gaps

| Field | Value |
|---|---|
| ID | M33 |
| Status | Done |
| Depends on | M28, M32 |
| Last updated | 2026-12-09 |

## Summary

The [guide](../guide/README.md) now covers the everyday needs that a review on 2026-12-06 found missing, so a developer new to Dovetail can build a real application from it without reading the framework's code. Garden Planner gained each feature, carried to chapter 10 and translated, and each chapter's self-test checks it. Four small framework changes found while writing were made too.

## Scope

- **In:** file dialogs outside documents (CSV export), context, the main window's size, limits and saved place, when the application ends.
- **In:** settings that last, the clipboard, dragged table rows and dropped files.
- **In:** images, Dovetail's icons outside commands, the `assets` folder.
- **In:** ticked menu items and choices, a context menu, shortcuts the user changes.
- **In:** controls and data views the guide only named, as a table and section pointing to the examples.
- **In:** themes from a colour, a theme for part of the window, theme extensions.
- **In:** every name a sample uses is introduced or imported first; samples that leave lines out say so.
- **In:** chapter 11's "From here" points to the printing, rich text, tray, files and languages examples; README and chapter 1 agree on release status.
- **In:** framework changes: a right-click chooses a row; `TextField::placeholder`; `Shortcut::portable`; a guarded `Window` component closes through its `on_close`.
- **Out:** checks by hand of chapter 1 on a clean machine of each system ([M28](M28-guide.md), step 7).
- **Out:** the settings API, built in [M34](M34-settings.md).
- **Out:** closing and opening a docked panel again; simple shapes in a canvas (an M28 follow-up).
- **Out:** installing from published crates; chapter 1 changes for [R01](R01-first-release.md).
- **Out:** chapters on the specialised packages; chapter 11 points to their examples.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Each topic in "What it includes" has a section in the chapter its plan names, with samples copied from `examples/guide`. | Met | Sections in chapters 3 to 7 and 11; rarer controls and data views are a table and a section pointing to examples. `cargo test -p example-guide --test samples` passes. |
| 2 | Each name a sample uses is introduced or imported in its chapter or an earlier one, checked by reading every chapter through. | Met | Read-through on 2026-12-06 found and fixed four names used early. |
| 3 | Each new feature of Garden Planner is checked by its chapter's self-test. | Met | Self-tests of chapters 3 to 7 gained 4, 7, 9, 6 and 7 checks. |
| 4 | The README, chapter 1 and the rest of the guide say nothing that the code contradicts, checked by reading every chapter through. | Met | Read-through found and fixed ten claims the code contradicted; every link and anchor resolves. |
| 5 | Every sample builds, and every chapter's self-test passes in CI on Windows, Linux and macOS. | Met | CI on all three systems, 2026-12-07. |

## Decisions

None. The settings question this milestone raised became [D0041](M34-settings.md), built in M34.

## Built

- [Chapter 1](../guide/01-getting-started.md): installs from a clone first while there is no release; says what `dovetail update`, `update <version>` and `update --check` do. The README agrees.
- [Chapter 2](../guide/02-components-and-state.md): says "build" means compiling and a component building again; shows `count_text`.
- Chapter 3: themes from a seed colour with `ThemeData::from_seed` (and what `from_scheme` is for); a `Theme` for part of the window (Remove button in error colours); the theme choice shared with `provide_context` and `use_context`.
- Chapter 4: `enabled`, `Tooltip`, `StatusBar`, `Image` with `Fit` from `assets/seedling.png` (`include_bytes!`), `icons::plus` in a `Button`, rows dragged into order with `RowDrag` and `RowsDropped`; a table of other controls and a section on other data views.
- Chapter 5: Copy and Paste plant (`set_clipboard_text`, `clipboard_text`, tab-separated line); View menu with `define_toggle` and `define_choice`; a `ContextMenu` on the table; what the shortcut calls do.
- Chapter 6: Export as CSV with `FileDialog::save`, `FileFilter`, `show_file_dialog`; `.garden` files dropped with a `DropHandler` reading `DroppedFiles`; a `note` signal in `Parts` for the status bar.
- Chapter 7: a shortcut editor in the settings window; `MainWindow`, a `Window` with a size, smallest size and saved place under `run_windows`; what happens with no windows left (`ExitPolicy`, `run_windows_with`; macOS keeps running). Settings now use `Settings` (M34).
- Chapter 8: plant and soil colours in the theme with `with_extension`; the plan's imports, `SLOP` and `MARGIN`.
- Chapter 9: imports from `dovetail::locale`; why `KINDS` and `MODES` change type; the spacing check's messages.
- Chapter 11: what `version` is for; "From here" to the specialised examples.
- `examples/guide`: chapters 3 to 10 carry each feature, with messages in English, German and Arabic.
- `dovetail-data`: a right-click chooses the row under it unless already chosen; test `a_right_click_chooses_the_row_unless_it_is_chosen_already`.
- `dovetail-controls`: `TextField`'s `placeholder`, in `on_surface_variant`, given to screen readers as the description; test `a_placeholder_shows_in_a_quieter_colour_until_there_is_text`.
- `dovetail-commands`: `Shortcut::portable` writes text such as `Mod+Shift+G` that `Shortcut::parse` reads back on every system; test `portable_text_reads_back_on_every_system`.
- `dovetail-desktop`: when a close guard agrees, a window a `Window` component opened closes through its `on_close`; real-window test `a_guarded_window_component_closes_through_on_close`.

## Left to do

Nothing.

## Notes

- **Every feature is carried to chapter 10.** A change to one chapter's program goes into each later chapter's program, and from chapter 9 its words go into the English, German and Arabic message files. Run every later chapter's self-test after a change.
- **Keep chapters short.** Show rare parts as a pointer to an example, not a sample.
- **`Shortcut`'s `Display` is for showing,** such as `⇧⌘G` on macOS, which `parse` does not read. Keep shortcuts with `Shortcut::portable`.
- **A context menu on a data view** acts on the rows chosen, since a right-click chooses the row under it.
- **The German and Arabic words added are drafts,** like the guide's other translations.

## Follow-up

- None.
