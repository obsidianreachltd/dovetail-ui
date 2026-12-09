# M29 — Diagnostics

| Field | Value |
|---|---|
| ID | M29 |
| Status | In progress |
| Depends on | M11, M15, M19 |
| Plan | [M29 plan](../plans/M29-diagnostics.md) |
| Report | [M29 report](../reports/M29-diagnostics.md) |

## Summary

Let an application and its developer find out what went wrong, through a log written to a file. A panic on the UI thread saves the user's work and leaves a report, and the framework's own warnings go to the same log.

## Why it matters

- **A panic loses work:** when code on the UI thread panics, the application ends at once. [M11](M11-documents.md)'s recovery copies are only as new as their last save. A task's panic is already caught, but nothing else is.
- **Nothing is written down:** with no log, a user can say only that the application closed. Problems from the GPU, fonts or the system go to `stderr`, which an installed application has nowhere to show.
- **The framework speaks in several ways,** where one log would serve them all:
  - `DOVETAIL_LOG_INPUT` writes to `stderr`;
  - device loss is handled silently;
  - the prototypes print their own lines.
- **The first release:** an editor that people install from [M27](M27-packaging.md)'s packages needs a way to report problems.

## What it includes

- **A log:**
  - messages with a level (error, warning, information or detail) and the part of the framework or application that wrote them;
  - written to a file in the application's settings folder, with old files removed after a set number;
  - also written to `stderr` while running under `dovetail dev`;
  - Dovetail's own, or the `log` crate's interface, as the plan decides.
- **Choosing what is logged:** a level for each part, set by an environment variable. `DOVETAIL_LOG_INPUT` becomes one of these parts.
- **The framework's own messages**, sent to the log:
  - GPU device loss and surface errors;
  - missing fonts and glyphs;
  - failed system calls in the platform code;
  - slow frames.
- **A panic on the UI thread:**
  - the panic is caught where the desktop runs the application's code;
  - recovery copies of open documents are saved, where they can be;
  - a report is written. It holds the message, the backtrace, the versions, the system and the GPU, with no document contents;
  - the application then ends.
- **The next start:** the application is told that a report is waiting. A standard dialog offers to show the report, copy it or open its folder, alongside M11's offer to recover.
- **Testing:** tests can read what was logged, and can make a panic and check that a report is written.

## What it leaves out

- Sending reports to a server, and the consent that needs.
- Crashes that are not panics, such as access violations in system code, which need the system's own dump files.
- Measuring use (telemetry).
- A viewer for the log inside the application, beyond opening its folder.

## Done when

1. The framework's warnings and errors, and an application's own messages, are written to a log file in the application's settings folder on Windows, Linux and macOS.
2. An environment variable chooses the level for each part, and `DOVETAIL_LOG_INPUT`'s messages go through it.
3. A panic on the UI thread saves recovery copies of open documents and writes a report before the application ends.
4. On the next start, the application can show the report from a standard dialog.
5. Tests can check what was logged, and that a panic writes a report.
