# M33 report — Guide gaps

| Field | Value |
|---|---|
| ID | M33 |
| Finished on | 2026-12-07 |
| Commit or tag | Not committed yet |
| Plan | [M33 plan](../plans/M33-guide-gaps.md) |

## Summary

The guide now covers what the review of 2026-12-06 found missing: context, themes from a colour, more controls, pictures, dragged rows, the clipboard, ticked menu items and choices, a context menu, CSV export, dropped files, settings that last and shortcuts the user changes. Garden Planner gained each of them, carried through to chapter 10 and translated, and each chapter's self-test checks them. Every sample builds, and every chapter's self-test passes in CI on Windows, Linux and macOS.

## What was delivered

- **Chapter 1:** the install section puts the route from a clone first while there is no release, and says what `dovetail update`, `dovetail update <version>` and `dovetail update --check` do. The README agrees.
- **Chapter 2:** says that "build" means two things.
- **Chapter 3:** themes made from a seed colour with `from_seed`, a `Theme` for part of the window (the Remove button in the error colours), and sharing the theme choice with `provide_context` and `use_context`.
- **Chapter 4:** `enabled`, a `Tooltip`, a `StatusBar`, a picture from the `assets` folder with `Image` and `Fit`, Dovetail's icons in a `Button`, and table rows dragged into an order of their own. A table of the other controls and a section on the other data views point to the controls and data examples.
- **Chapter 5:** Copy and Paste plant with the clipboard, a View menu with a toggle and a choice, a context menu on the table, and what the shortcut calls do.
- **Chapter 6:** Export as CSV with `FileDialog::save`, `FileFilter` and `show_file_dialog`, and gardens dropped on the window with a `DropHandler` and `DroppedFiles`.
- **Chapter 7:** settings kept in a plain file in the settings folder until [M34](../overviews/M34-settings.md), a shortcut editor in the settings window, a main window with a size, limits and a saved place under `run_windows`, and what happens with no windows left on each system.
- **Framework (step 10):** a right-click chooses a row in the data views, `TextField` takes a `placeholder`, `Shortcut::portable` writes a shortcut every system reads back, and a guarded `Window` component closes through its `on_close`.
- **Chapter 8:** colours of its own in the theme with `with_extension`, for the plan.
- **Chapter 9:** where its imports come from, why `KINDS` and `MODES` change type, and the spacing check's messages.
- **Chapter 11:** what `version` is for, and "From here" points to the printing, rich-text, tray, files and languages examples.
- **Names before they are used:** every sample's names are shown or imported in its chapter or an earlier one, and samples that leave lines out say so.
- **Read-through:** every chapter was read through, and the 14 problems it found were fixed.
- **`examples/guide`:** chapters 3 to 10 carry each feature, with new messages in English, German and Arabic, and `assets/seedling.png`.
- **Decision and milestone:** [D0041](../../decisions/D0041-settings-store.md) (Proposed) and [M34](../overviews/M34-settings.md), from step 1.

## Results

| # | Criterion | Result | Evidence |
|---|---|---|---|
| 1 | Each topic in "What it includes" has a section in the chapter its plan names, with samples copied from `examples/guide` | Met | Steps 3 to 8 of the plan list the sections. The less common controls and data views are a table and a section pointing to the examples, as the plan's Risks say. The samples test (`cargo test -p example-guide --test samples`) passes. |
| 2 | Each name a sample uses is introduced or imported in its chapter or an earlier one, checked by reading every chapter through | Met | Every chapter was read through on 2026-12-06. It found four names used before they were shown: `count_text` (chapter 2), the theme menu and `list` (chapter 3), and `padded` (chapter 7). Chapters 2 and 3 now show them in samples, and chapters 3 and 7 say where the rest come from. |
| 3 | Each new feature of Garden Planner is checked by its chapter's self-test | Met | Chapter 3: 4 checks. Chapter 4: 7, with Add disabled, the status bar, the tooltip and the row drag. Chapter 5: 9, with undoing a drag, copy and paste, the context menu and the View menu. Chapter 6: 6, with the CSV file's text and a dropped garden. Chapter 7: 7, with a refused shortcut, a new one that works at once, the settings file, and the main window closing through the unsaved-changes question and keeping its place. All passed on Windows on 2026-12-06. |
| 4 | The README, chapter 1 and the rest of the guide say nothing that the code contradicts, checked by reading every chapter through | Met | The same read-through checked each doubtful claim against the crates, and found ten that the code contradicts or that misled, all fixed. Among them: which controls have `enabled`, which data views take `key` and `row_height`, which examples CI self-tests, and chapter 6 saying it showed one command. Every relative link and in-guide anchor resolves. |
| 5 | Every sample builds, and every chapter's self-test passes in CI on Windows, Linux and macOS | Met | Every sample builds, and every chapter's self-test passed on Windows on 2026-12-06, and in CI on Windows, Linux and macOS on 2026-12-07. |

## Changes from the plan

- **Theme extensions** moved from chapter 3 to chapter 8, where the plan needs a colour for each kind of plant (step 3).
- **Shortcuts the user changes** moved from chapter 5 to chapter 7, which has a settings window to type them in (step 5).
- **The less common controls and data views** are a table and a section that point to the examples, not samples, so chapter 4 stays readable (step 4).
- **Step 10 was added:** the user asked for the plan's four follow-ups to be made in M33 too. They are small framework changes, each with a test: a right-click chooses a row, `TextField`'s `placeholder`, `Shortcut::portable`, and closing a guarded `Window` component through its `on_close`. With the last, Garden Planner's main window became a `Window` with a size, limits and a saved place, so step 7's description became a sample.

## Known issues

- [B0019](../../bugs/B0019-update-check-with-version-says-latest.md): `dovetail update <version> --check` always said this is the latest. Found while writing chapter 1's text, and fixed the same day.
- [B0020](../../bugs/B0020-window-builds-after-its-component-went.md): chapter 7's self-test failed now and then on Linux CI, when the settings window built again after its `Window` component went. Found on 2026-12-07 and fixed the same day in `dovetail-core`.
- The German and Arabic words added are drafts, like the guide's other translations.

## Measurements

| What | Platform | Result |
|---|---|---|
| Self-test checks in chapters 3 to 10 | Windows | 4, 7, 9, 6, 7, 8, 7 and 7 |

## Follow-up

- **Settings that last** move from Garden Planner's own file to the settings store when [M34](../overviews/M34-settings.md) is done. `Shortcut::portable` gives it a form to keep shortcuts in.
