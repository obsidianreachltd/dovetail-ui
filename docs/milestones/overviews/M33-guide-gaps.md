# M33 — Guide gaps

| Field | Value |
|---|---|
| ID | M33 |
| Status | In progress |
| Depends on | M28, M32 |
| Plan | [M33 plan](../plans/M33-guide-gaps.md) |
| Report | [M33 report](../reports/M33-guide-gaps.md) |

## Summary

Fill the gaps that a review of the [guide](../../guide/README.md) found on 2026-12-06, so that a developer new to Dovetail can build a real application from it without reading the framework's code.

## Why it matters

- **The guide teaches only part of the framework.** Everyday needs are not covered at all: file dialogs, the clipboard, drag and drop, images, the main window's size, settings that last, and most controls.
- **Some samples cannot be followed as written.** They use names that are introduced in a later chapter, or that are never imported.
- **A few things the guide says are wrong.** One example: what happens when a `run_windows` application has no windows left.
- **[M28](M28-guide.md) wrote the guide, and [M30](M30-api-review.md) reviewed the API it shows.** This milestone makes the guide cover the rest. The first users of the first release ([R01](R01-first-release.md)) will learn Dovetail from it.

## What it includes

- **Missing topics,** each a section with samples from `examples/guide` and a check in its chapter's self-test:
  - file dialogs outside documents, such as exporting a garden as CSV;
  - context: `provide_context` and `use_context`;
  - the main window's size, its limits and its saved place, and when the application ends;
  - keeping the user's settings between runs;
  - the clipboard;
  - drag and drop: rows in a table, and files dropped on the window;
  - images, Dovetail's icons outside commands, and the `assets` folder;
  - ticked menu items and choices, a context menu, and shortcuts the user changes;
  - controls the guide only names: tabs, tooltips, status bars, progress bars, radio groups, collapsible sections, links, and `enabled`;
  - data views beyond the table: lists, trees, property grids, and choosing several rows;
  - making a theme from a colour, and a theme for part of the window.
- **Structure:**
  - each name a sample uses is introduced or imported in its chapter, or before it;
  - a sample that leaves lines out says so.
- **Pointers to the specialised packages:** printing and PDF, rich text, and the tray, notifications and taskbar, from chapter 11's "From here".
- **Corrections:** the README and chapter 1 agree about whether Dovetail is released, and the unclear sentences the review found are rewritten.
- **Small framework changes found while writing,** added on 2026-12-06 from the plan's follow-ups, each with a test, and used in the guide:
  - a right-click chooses the row under it in the data views;
  - `TextField` takes a `placeholder`;
  - `Shortcut::portable` writes a shortcut as text every system reads back;
  - a `Window` component's close guard closes it through its `on_close`, so a document's main window can be a `Window` with a size, limits and a saved place.

## What it leaves out

- **The checks by hand of the getting-started chapter on a clean machine of each system:** step 7 of [M28](M28-guide.md)'s plan.
- **Larger framework changes the guide would like.** M33 records them in its plan, but does not make them. Examples:
  - an API for settings that last, which [M34](M34-settings.md) builds, as [D0041](../../decisions/D0041-settings-store.md) proposes;
  - a way to close and open a docked panel again;
  - simple shapes in a canvas, already an M28 follow-up.
- **Installing from published crates:** when the crates are published for [R01](R01-first-release.md), chapter 1 changes as M28's follow-ups say.
- **New chapters on the specialised packages:** chapter 11 points to their examples.

## Done when

1. Each topic in "What it includes" has a section in the chapter its plan names, with samples copied from `examples/guide`.
2. Each name a sample uses is introduced or imported in its chapter or an earlier one, checked by reading every chapter through.
3. Each new feature of Garden Planner is checked by its chapter's self-test.
4. The README, chapter 1 and the rest of the guide say nothing that the code contradicts, checked by reading every chapter through.
5. Every sample builds, and every chapter's self-test passes in CI on Windows, Linux and macOS.
