# M29 report — Diagnostics

| Field | Value |
|---|---|
| ID | M29 |
| Finished on | 2026-12-09 |
| Commit or tag | `8515d0f` |
| Plan | [M29 plan](../plans/M29-diagnostics.md) |

## Summary

Dovetail now keeps a log: messages with a level and a part, from the framework and the application, written to a file for each run in the application's settings folder. A panic on the user interface's thread is caught, the rescues save the user's work, a report is written, and the next start can show it in a standard dialog. Everything works on Windows, where every example's and guide chapter's self-test passes, and CI passed on Windows, Linux and macOS on commit `8515d0f`. The checks by hand passed on Linux (X11 and Wayland) and macOS, and every criterion is met.

## What was delivered

- **[D0045](../../decisions/D0045-log-and-panic-reports.md) Accepted,** after the prototype `prototypes/panic-out-of-winit` showed that a panic can be caught in each of the desktop's handler methods on Windows, Linux (X11) and macOS. Its [report](../../architecture/panic-out-of-winit-prototype.md) has the results.
- **The log in `dovetail-core`:** the `log` module, with `Level`, `Filter`, `Record`, `Sink` and `Capture`, and the macros `error!`, `warning!`, `info!` and `detail!`. `DOVETAIL_LOG` chooses a level for each part, and `DOVETAIL_LOG_INPUT` means `input=detail`. A message nothing keeps costs one atomic load.
- **The log's file:** `LogFile` writes a file for each run in `<settings>/<id>/logs/`, keeps the newest 10, and stops at 10 MB. The desktop's `logging.rs` sets it up from the identity, with `stderr` too under `dovetail dev` or with `DOVETAIL_LOG` set.
- **Testing the log:** `log::capture()` collects what a thread logs, and `TestUi::logged` and `TestWindows::logged` return it.
- **The framework's messages:** 29 `eprintln!` lines became log messages, under the parts `window`, `files`, `shell`, `gpu`, `documents`, `locale`, `print` and `input`. New messages: surface errors, slow frames (`frames`), and fonts that cannot be read or characters with no font (`fonts`, through `dovetail-text`'s `set_problem_reporter`). `tests/no_prints.rs` fails on a print in a framework crate.
- **Catching a panic:** `on_panic` and `Rescue`, and the panic hook, in core. The desktop's `app/caught.rs` runs each handler method inside `catch_unwind`, then runs the rescues, writes `<time>-<pid>.crash.txt` and ends with exit code 101 through `platform::end_now`. Documents with recovery and `Settings` register rescues. `TestUi::rescue` runs them in a test.
- **The next start:** `crash_reports()`, `crash_reports_in` and `CrashReport` in core. `CrashReportDialog` in `dovetail-controls`, with Close, Copy and Open folder, in English, German and Arabic. A `read_only` option for `TextField`, and core's `open_folder` hook, which the desktop fills on each system.
- **`examples/documents`:** shows the newest report before its offer to recover. Its self-test makes a copy panic in a timer, checks the report and the recovered edit, and checks the dialog. CI runs it on all three systems.
- **The guide:** a section "When something goes wrong" in chapter 6. Garden Planner, in chapters 6 to 10, logs what it opens and shows the report.
- **`dovetail new`:** the `AGENTS.md` it writes says to log with `dovetail::info!` and the others, not `println!`, and to show a report with `CrashReportDialog`.
- **Documentation:** rules in `AGENTS.md`, a note in `crates.md`, four glossary entries, and examples that run as doctests for the log, `on_panic`, `crash_reports_in` and `CrashReportDialog`.

## Results

| # | Criterion | Result | Evidence |
|---|---|---|---|
| 1 | Warnings, errors and an application's messages go to a log file in the settings folder on all three systems | Met | `log_file.rs`'s tests and `logging.rs`'s test. Checked by hand on Windows: each copy in the documents self-test wrote its own file in `%APPDATA%\dev.dovetailui.examples.documents\logs` (step 3). CI passed on all three systems on commit `8515d0f`, where the documents self-test found its report in the log's folder. Checked by hand on 2026-12-09 on Linux (X11 and Wayland) and macOS: an installed application wrote its log in its settings folder, and a panic under `dovetail dev` showed its message in the terminal |
| 2 | An environment variable chooses the level for each part, and `DOVETAIL_LOG_INPUT` goes through it | Met | 10 unit tests in `log.rs` for the filter's text and `DOVETAIL_LOG_INPUT`, and 4 in `tests/log.rs`. Checked by hand on Windows with `DOVETAIL_LOG=info,loud` (step 3) |
| 3 | A panic on the UI thread saves recovery copies and writes a report before the application ends | Met | `panics.rs`'s tests, `a_panic_writes_a_recovery_copy_of_unsaved_work`, `a_change_waiting_to_be_written_is_written_after_a_panic`, and the documents self-test's panic copy, which passes on Windows. The prototype's guarded catching passed in CI on Linux and macOS on commit `2f040ab`, and the documents self-test, with its panic copy, passed in CI on Windows, Linux and macOS on commit `8515d0f` |
| 4 | On the next start, the application can show the report from a standard dialog | Met | `crash_reports` tests in `crash.rs`, the dialog's tests in `dovetail-controls/tests/crash_dialog.rs`, and the documents self-test's `ReportThenRecover` run on Windows (step 7) |
| 5 | Tests can check what was logged, and that a panic writes a report | Met | `TestUi::logged`, `TestWindows::logged` and `TestUi::rescue`, with `dovetail-testing/tests/logged.rs`, `what_a_real_window_logs_is_seen` and `a_test_runs_the_rescues_a_panic_would`. The documents self-test checks a real report |

## Changes from the plan

- **The end of the process** (step 6): `std::process::exit(101)` ran thread-local destructors on Windows, one of which panicked, so the process aborted. `platform/end.rs`'s `end_now` ends it with `TerminateProcess` or `_exit`, so nothing more runs.
- **No buffer, so no flushing** (step 3): each line is written to the system at once, which survives a panic. It costs about 4 µs a line in a release build.
- **A sink before the host's** (step 2): until a host sets one, messages go to `stderr`, so nothing is lost in a program or test with no host.
- **A capture for each thread** (step 4), because tests run on many threads at once.
- **Fonts through a reporter** (step 5): `dovetail-text` depends on nothing, so it tells its problems to a hook the desktop logs. A character with no font is told once for each block of 128 characters, not once for each script, since `dovetail-text` has no table of scripts.
- **No `app` part** (step 5): nothing in the framework speaks for the application.
- **Opening a folder** (step 7): `open_url` opens only web and mail addresses, so core has an `open_folder` hook.
- **A read-only `TextField`** (step 7) was added for the report box.
- **The prototype's CI step** was replaced by the documents self-test, which checks the same on all three systems.
- **[B0023](../../bugs/B0023-guide-chapter-9-panics-on-close.md),** older than M29, was found while checking and fixed in the guide's code.

## Known issues

- [B0025](../../bugs/B0025-gpu-dropped-before-first-frame-ends-process.md): dropping a window's GPU before its first frame can end the process on Windows. M29 does not drop anything after a panic, so it does not meet it.

## Measurements

| What | Platform | Result |
|---|---|---|
| 10,000 `Info` lines written to the log's file, release build | Windows | 37 to 40 ms, about 4 µs a line |
| The same, debug build | Windows | 49 to 50 ms |
| 10,000 messages nothing keeps, release build | Windows | 48 µs, about 5 ns each |
| The same, debug build | Windows | 200 µs |

## Follow-up

- **Callbacks that outlive their component:** a `Task::after` timer, or a task's progress and end, can run after the component whose state they change has gone, and `update` then panics ([B0023](../../bugs/B0023-guide-chapter-9-panics-on-close.md)). The framework could end them with the component, or drop such changes. Now [M36](../overviews/M36-callbacks-end-with-component.md).
- **Crashes that are not panics,** such as access violations in system code, need the system's dump files. Left out by the overview.
- **Sending reports to a server,** with the user's consent. Left out by the overview.
- **The prototype's report** does not yet have what winit alone does with a panic on Linux and macOS, which would say whether [B0024](../../bugs/B0024-panic-in-a-timer-hangs-on-windows.md) was only on Windows. It does not matter to Dovetail, which no longer relies on winit for it.
