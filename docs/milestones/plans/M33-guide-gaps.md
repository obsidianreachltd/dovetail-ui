# M33 plan — Guide gaps

| Field | Value |
|---|---|
| ID | M33 |
| Status | Done |
| Overview | [M33 overview](../overviews/M33-guide-gaps.md) |
| Last updated | 2026-12-07 |

## Goal

Fill the gaps that a review of the guide found on 2026-12-06, so that a developer new to Dovetail can build a real application from it without reading the framework's code.

## Starting point

- **The guide** has eleven chapters ([M28](../overviews/M28-guide.md)). It builds one application, Garden Planner, with a program for each of chapters 1 to 10 in `examples/guide`. A test copies each sample from those programs, and CI runs each chapter's self-test.
- **The review** of 2026-12-06 found 23 gaps. These were fixed on the same day, outside a milestone:
  - **Icons:** chapter 5 covers icons, Dovetail's own and an application's own SVG files. The samples test now checks SVG blocks too.
  - **Chapter 1** shows the project `dovetail new` makes as it now is, with `messages/en.ftl`. `dovetail dev` now watches `messages/`.
  - **Chapter 10** explains that a self-test needs `dovetail-testing` with its `windows` feature, and shows the self-test's imports.
  - **Chapter 2** shows `if` and `for` in `ui!`, and keys.
  - **Chapter 3** covers scrolling and the rest of `Style`. The body of chapters 3 to 6 now takes the window's height with `grow`, so the bottom of the panels is no longer cut off.
  - **Chapter 8** has a spacing check:
    - it runs on another thread with `spawn_task`, with progress and a Cancel button;
    - a timer, `Task::after`, holds back the progress box for a moment;
    - a `Dialog` says what the check found;
    - chapters 9 and 10 carry it, with its words in English, German and Arabic.
- **The other gaps are this milestone's work.** Each step below names the review's finding it answers.
- **Every chapter's program builds on the last.** A feature added in one chapter is carried through each later chapter's program, up to chapter 10. From chapter 9 on, its words go in the message files in English, German and Arabic.

## Steps

1. [x] **Settings that last** (finding 10): find out whether Dovetail has, or should have, a way to keep an application's settings between runs. Today there are only `SavedWindows`, `Dock::keep_in_file` and `RecentFiles::kept_in`.
   - If a new API is needed, record a decision, and put the API in a milestone of its own. The guide then shows a file in `settings_dir` until that milestone is done.
   - If no API is needed, the guide shows a file in `settings_dir`.
   - **Done on 2026-12-06:** a new API is needed. [D0041](../../decisions/D0041-settings-store.md) proposes `Settings` in `dovetail-core`, and [M34](../overviews/M34-settings.md) builds it. Step 7 shows a plain file in `settings_dir` until M34 is done.
2. [x] **Names before they are used** (findings 16, 17 and 21). This comes first, so the later steps' samples follow it.
   - Chapter 4: where `SortOrder` comes from.
   - Chapter 5: show `Garden::add`.
   - Chapter 6:
     - show `Parts` and its `chosen`, which chapter 7 shows today;
     - say that `Garden` changes meaning from chapter 5's signals to the saved data.
   - Chapter 8: an imports sample with `PointerHandler`, `PointerKind`, `WheelEvent`, `CursorIcon`, `Camera`, `Dialog`, `DialogButton` and `TaskProgress`, and where `SLOP` and `MARGIN` are defined.
   - Chapter 9:
     - its imports from `dovetail::locale`;
     - why `KINDS` and `MODES` change type;
     - the spacing check's messages.
   - Chapter 8's file-format sample: say which lines it leaves out, or show them.
   - **Done on 2026-12-06:**
     - chapter 4 imports `SortOrder` and says why it is in `dovetail`;
     - chapter 5 shows `Garden`, with `chosen` and `add`;
     - chapter 6 says that `Garden` now means the saved data, and shows `Parts`. Chapter 7 says `Parts` grows;
     - chapter 8 shows the plan's imports, `SLOP` and `MARGIN` in the plan's sample, and the dialog and progress imports with the task's. Its file-format sample says which lines it leaves out;
     - chapter 9 shows its imports from `dovetail::locale` and its key imports, why `KINDS` and `MODES` change type, and the spacing check's messages, worded in `check_view`.
3. [x] **Chapter 3, context and themes** (findings 8 and 20):
   - give a value to everything inside a component with `provide_context`, and read it with `use_context`;
   - make a theme from a colour with `ThemeData::from_seed` and `from_scheme`;
   - use a `Theme` for part of the window;
   - add values of your own to a theme with `with_extension`.
   - **Done on 2026-12-06:**
     - chapter 3 makes its themes from a leaf green with `from_seed`, and says what `from_scheme` is for;
     - the Remove button is in a theme of its own, built from `theme()` with the error colours. Chapter 4 keeps it. Chapter 5 says why it goes, as the button becomes a command;
     - `App` gives the theme choice to the components inside it with `provide_context`, and `Planner` reads it with `use_context`. Every later chapter does the same, and chapter 7's settings window reads it too, which chapter 7 explains;
     - `with_extension` moved to chapter 8, where the plan needs colours of its own for each kind of plant and the soil. Chapters 9 and 10 keep them.
4. [x] **Chapter 4, controls, images and data views** (findings 13, 15, 19 and 12):
   - show `Tabs`, `Tooltip`, `StatusBar`, `ProgressBar`, `RadioGroup`, `Collapsible`, `Link` with `open_url`, and `enabled: false`;
   - show `Picture` with `Fit`, an image from the `assets` folder, and Dovetail's icons in a `Button`;
   - show `DataList`, `DataTree` with children loaded when opened, `PropertyGrid`, choosing several rows, and rows of different heights, or point to `examples/data` for the less common ones;
   - drag table rows to reorder plants, with `RowDrag` and `RowsDropped`.
   - **Done on 2026-12-06:**
     - Garden Planner's Add button is disabled until there is a name, and shows `icons::plus`. From chapter 5 the Add command has the icon, and stays enabled, as it adds "New plant" without a name;
     - the spacing field has a `Tooltip`, and a `StatusBar` counts the plants, in place of the count above the list. Chapters 9 and 10 translate the tooltip;
     - a seedling picture, `assets/seedling.png`, shows with `Image` and `Fit` while no plant is chosen, built in with `include_bytes!`;
     - table rows can be dragged into an order of their own, which clears the sort. Chapter 5 makes the move a step that can be undone, and chapter 6 saves it in the document, sorted as shown;
     - the other controls (`RadioGroup`, `Tabs`, `Collapsible`, `Link` with `open_url`, `ProgressBar`, `ToggleButton`, `ButtonGroup`, the date, time and colour fields, and `Dialog`) are in a table with their main properties, pointing to the controls example. Garden Planner has no natural use for them, and the chapter would grow too long;
     - `DataList`, `DataTree` with children loaded when opened, `PropertyGrid`, choosing several rows and `RowHeight` are described, pointing to the data example, for the same reason;
     - chapter 7's dock area takes the height left over with `grow`, so the status bar fits below it.
5. [x] **Chapter 5, commands** (findings 11 and 14):
   - Copy and Paste plant commands, with `set_clipboard_text` and `clipboard_text`;
   - a View menu with a ticked toggle (`define_toggle`) and a choice (`define_choice`);
   - a context menu on the table;
   - shortcuts the user changes, with `set_shortcut`, `reset_shortcut` and `conflicts`.
   - **Done on 2026-12-06:**
     - Copy plant and Paste plant put a plant on the clipboard as a tab-separated line, and paste any text as a new plant;
     - a View menu has a ticked Status bar (`define_toggle`, turned on with `set_on`) and a choice of centimetres or inches (`define_choice`). The window reads them with `is_on` and `chosen`;
     - the table has a `ContextMenu` with Copy, Paste, Duplicate and Remove;
     - chapters 6 to 10 carry all three, and chapters 9 and 10 translate their words;
     - shortcuts the user changes moved to chapter 7's settings window (step 7), where they belong. Chapter 5 says what the calls do and points there.
6. [x] **Chapter 6, files** (findings 7 and 12):
   - an "Export as CSV" command, with `FileDialog::save` and `FileFilter`;
   - gardens dropped on the window from the file manager, with `DroppedFiles`.
   - **Done on 2026-12-06:**
     - **File > Export as CSV...** asks where to write, with `FileDialog::save`, `FileFilter` and `show_file_dialog`, and writes a header and a row for each plant. A new `note` signal in `Parts` puts what happened in the status bar;
     - a `.garden` file dropped on the window opens, through a `DropHandler` that reads `DroppedFiles`. Row drags still go to the table;
     - chapter 6's self-test exports a garden and checks the file's text, and drops a second garden on the window;
     - chapters 7 to 10 carry both, and chapters 9 and 10 translate the CSV's header and the messages.
7. [x] **Chapter 7, windows** (finding 9, and step 1):
   - the main window's size, limits and saved place;
   - correct what chapter 7 says about a `run_windows` application with no windows left: on macOS it keeps running, as `ExitPolicy` says;
   - settings that last, as step 1 decided: a plain file in `settings_dir` until [M34](../overviews/M34-settings.md) is done.
   - **Done on 2026-12-06:**
     - a new section says that `dovetail::run` lets the system size and place the main window, and that a main window with a size, limits and a saved place is a `Window` under `run_windows`, with the same properties as the Settings window. Garden Planner kept `run`, and the section pointed to the multi-window example. Step 10 replaced this with a main window of Garden Planner's own;
     - "Several main windows" now says that on macOS the application keeps running with no windows, and how `ExitPolicy` and `run_windows_with` choose;
     - `Kept` keeps the theme and changed shortcuts in `settings.txt` in the settings folder, a line for each, until M34 is done. `App` reads it before the theme is made;
     - the settings window has a shortcut editor (step 5's move): choose a command, type a shortcut, Set or Reset. A clash with another command is shown by the command's name. The shortcuts kept are given back when the commands are defined;
     - chapter 7's self-test checks a refused shortcut, a new one that works at once, and the file kept;
     - chapters 8 to 10 carry it, and chapters 9 and 10 translate its words.
8. [x] **Chapter 11 and corrections** (findings 18, 22 and 23):
   - "From here" points to the printing, rich-text, tray, files and languages examples;
   - say what `dovetail update --check` and `dovetail update <version>` do;
   - make the README and chapter 1 agree about whether Dovetail is released. While it is not, chapter 1 puts the route from a clone first;
   - rewrite the unclear sentence about `version` in chapter 11;
   - in chapter 2, say that "build" means two things: compiling the program, and a component building its view again.
   - **Done on 2026-12-06:**
     - chapter 11's "From here" says what each of the five examples shows that Garden Planner does not;
     - chapter 1 says what `dovetail update`, `dovetail update <version>` and `dovetail update --check` do, and that a command built from a copy does not update itself;
     - there is no release yet, so chapter 1 and the README both install from a clone first, and keep the one-line install under "once there is a release". Chapter 1 and the README say what a new project depends on in each case;
     - chapter 11 says what `version` is for, and that the crate's own is used without it;
     - chapter 2 says that "build" means compiling the program and a component building, and that the chapter is about the second;
     - checking `dovetail update` found [B0019](../../bugs/B0019-update-check-with-version-says-latest.md): a version with `--check` always said this is the latest. It was fixed the same day.
9. [x] **Read-through and report:**
   - read every chapter through on GitHub, checking each claim against the code and each name against where it is introduced;
   - then write the report.
   - **Done on 2026-12-06:** the read-through found 14 problems, all fixed:
     - names used before they were shown: `count_text` in chapter 2, the theme menu, `list` and `toolbar` in chapter 3, and `padded` in chapter 7;
     - claims the code contradicts: which controls have `enabled`, which examples hold the other controls, which data views take `key` and `row_height`, which commands have toolbar buttons, the commands chapter 6's sample leaves out, the theme `theme()` gives with no `Theme` around it, the place of the plant count in a message's comment, and which examples CI self-tests;
     - a stray heading in chapter 7, the picture's size in chapter 4's opening, and chapter 1's `dovetail --help` check, which now follows the install from a clone;
     - the [report](../reports/M33-guide-gaps.md) is written. CI passed on Windows, Linux and macOS on 2026-12-07, which finished M33.

10. [x] **The follow-ups** (added on 2026-12-06, at the user's request): make the four framework changes below, under "Prototypes and open decisions", each with a test, and use them in the guide.
    - **Done on 2026-12-06:**
      - `dovetail-data`: a right-click chooses the row under it, unless it is chosen already, so a menu can act on several. Test `a_right_click_chooses_the_row_unless_it_is_chosen_already`. Chapter 5 says so;
      - `dovetail-controls`: `TextField` takes a `placeholder`, shown in the theme's `on_surface_variant` while the field is empty, and given to screen readers as its description. Test `a_placeholder_shows_in_a_quieter_colour_until_there_is_text`. Chapter 7's shortcut field shows `Mod+Shift+G`, and chapter 4's table names it;
      - `dovetail-commands`: `Shortcut::portable` writes text such as `Mod+Shift+G` that `parse` reads back. Test `portable_text_reads_back_on_every_system`. Garden Planner keeps that, not the text typed;
      - `dovetail-desktop`: when a close guard agrees, a window that a `Window` component opened is closed through its `on_close`, as its close button does. Real-window test `a_guarded_window_component_closes_through_on_close`;
      - chapter 7: Garden Planner's main window is a `MainWindow` component, a `Window` with a size, a smallest size and a saved place, started with `run_windows`. Chapter 7's self-test runs it whole, and closes it through the unsaved-changes question. Chapters 8 to 10 carry it.

## Prototypes and open decisions

- **Settings that last:** step 1, settled on 2026-12-06. The user chose a new API in a milestone of its own: [D0041](../../decisions/D0041-settings-store.md) (Proposed) and [M34](../overviews/M34-settings.md). What was found:
  - **Dovetail has no way to keep an application's own settings.** `dovetail-core`'s `settings.rs` holds the system's settings, such as less motion and the text size, which the application reads but does not keep.
  - **Three objects each keep one thing,** each in a text format of its own, with a version line, written whenever it changes:
    - `SavedWindows::keep_in_file`, for the windows' places (D0029);
    - `Dock::keep_in_file`, for the panels' layout (D0016);
    - `RecentFiles::kept_in`, for recent files.
  - **Each writes in its own way.** `SavedWindows` writes the file in place with `std::fs::write`, so a crash while writing can leave half a file. `Document` and `Recovery` write a fresh file and rename it over the old one.
  - **`settings_dir(app)`** gives the folder for an application's settings on each system. Garden Planner keeps its three files there. Its theme, chosen in the settings window, is lost when it closes.
- **Where each topic goes:** the steps follow the review's suggestions. A topic may move to another chapter if it fits the story better. Each move is recorded here.
  - **Shortcuts the user changes** moved from chapter 5 to chapter 7 (step 5): they need a place to type a shortcut, and chapter 7 has the settings window.
  - **Theme extensions** moved from chapter 3 to chapter 8 (step 3). Chapter 3 has nothing of its own to keep in a theme, but the plan needs a colour for each kind of plant.

- **Follow-ups:** framework changes the guide would like, found while writing it. On 2026-12-06 the user asked for them to be made too, as step 10.
  - **A right-click did not choose a row** in `DataList`, `DataTable` or `DataTree` (step 5), so a context menu acted on the row chosen before.
  - **`dovetail::run` takes only a title** (step 7), so a one-window application could not size or keep its main window. `run_windows` with a `Window` could, but a document's close guard closed such a window directly, without its `on_close`, leaving the component showing a window that was gone.
  - **A shortcut had no text that every system reads back** (step 7). `Shortcut`'s `Display` writes it as the system shows it, such as `⇧⌘G` on macOS, which `Shortcut::parse` does not read. M34's settings store would need one too.
  - **`TextField` had no placeholder** (step 7).

## Risks

- **The chapters grow long.** Chapters 4 and 5 gain the most. Keep each section short, and show the less common parts as a pointer to an example rather than as a sample.
- **Every feature has to be carried to chapter 10.** Each one is carried through each later chapter's program and, from chapter 9 on, translated. Add the smallest version of each feature, and check every later chapter's self-test after each step.
- **The German and Arabic words are drafts.** Like the guide's other translations, readers of those languages check them later.

## Testing

- **The samples test** (`cargo test -p example-guide --test samples`) checks that every sample is copied from code that builds.
- **Each chapter's self-test** checks each new feature in a real window, and CI runs every chapter's self-test on Windows, Linux and macOS.
- **Tests without a window:** chapter 10's `TestUi` tests cover anything with a timer or a task.
- **Read-through:** step 9 checks the text by hand.

## Done when

Copied from the overview. Change it in the overview first, then copy it here.

1. Each topic in "What it includes" has a section in the chapter its plan names, with samples copied from `examples/guide`.
2. Each name a sample uses is introduced or imported in its chapter or an earlier one, checked by reading every chapter through.
3. Each new feature of Garden Planner is checked by its chapter's self-test.
4. The README, chapter 1 and the rest of the guide say nothing that the code contradicts, checked by reading every chapter through.
5. Every sample builds, and every chapter's self-test passes in CI on Windows, Linux and macOS.
