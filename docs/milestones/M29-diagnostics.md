# M29 — Diagnostics

| Field | Value |
|---|---|
| ID | M29 |
| Status | Done |
| Depends on | M11, M15, M19 |
| Last updated | 2026-12-09 |

## Summary

A log of Dovetail's own, with a level and a part on each message, written to a file for each run in the application's settings folder. A panic on the UI thread is caught, rescues save the user's work, a report is written, and the next start can show it in a standard dialog. An installed application has no `stderr` to show, so without this a user could only say that it closed.

## Scope

- **In:** the log (levels, parts, macros, filter from `DOVETAIL_LOG`), a file per run, `stderr` under `dovetail dev`.
- **In:** the framework's own messages sent to the log: GPU and surface errors, fonts, failed system calls, slow frames, input.
- **In:** catching a panic on the UI thread, rescues, a crash report, and ending the process.
- **In:** listing reports at the next start, and `CrashReportDialog`.
- **In:** test helpers to read what was logged and run the rescues.
- **Out:** sending reports to a server, and the consent that needs.
- **Out:** crashes that are not panics (access violations), which need the system's dump files.
- **Out:** telemetry, and a log viewer inside the application.
- **Out:** callbacks that outlive their component: [M36](M36-callbacks-end-with-component.md).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | The framework's warnings and errors, and an application's own messages, are written to a log file in the application's settings folder on Windows, Linux and macOS. | Met | `log_file.rs` and `logging.rs` tests; documents self-test in CI on all three systems; checked by hand on Windows, Linux (X11, Wayland) and macOS with an installed application |
| 2 | An environment variable chooses the level for each part, and `DOVETAIL_LOG_INPUT`'s messages go through it. | Met | 10 unit tests in `log.rs`, 4 in `dovetail-core/tests/log.rs`; checked by hand with `DOVETAIL_LOG=info,loud` |
| 3 | A panic on the UI thread saves recovery copies of open documents and writes a report before the application ends. | Met | `panics.rs` tests, `a_panic_writes_a_recovery_copy_of_unsaved_work`, `a_change_waiting_to_be_written_is_written_after_a_panic`, documents self-test's panic copy in CI on all three systems |
| 4 | On the next start, the application can show the report from a standard dialog. | Met | `crash.rs` tests, `dovetail-controls/tests/crash_dialog.rs`, documents self-test |
| 5 | Tests can check what was logged, and that a panic writes a report. | Met | `dovetail-testing/tests/logged.rs`, `what_a_real_window_logs_is_seen`, `a_test_runs_the_rescues_a_panic_would` |

## Decisions

### D0045 — A log of our own, and reports of panics (Accepted, 2026-12-09)

- **Decision:** Dovetail has its own log in `dovetail-core`, with no dependencies. The desktop catches a panic in each of its winit handler methods, ends the loop, runs rescues, writes a report and ends the process at once.
- **Why:** about 30 `eprintln!` calls went nowhere in an installed application. A panic on the UI thread ended the program with nothing saved. winit alone does not reliably carry a panic out of its loop (see Notes).
- **Consequences, the log:**
  - four levels: `Error`, `Warning`, `Info`, `Detail`;
  - each message has a part, a short name such as `gpu`, `input`, `fonts`. Macros take the part first: `warning!("gpu", "device lost: {why}")`;
  - parts used by the framework: `window`, `files`, `shell`, `gpu`, `documents`, `locale`, `print`, `input`, `frames`, `fonts`, `panic`. There is no `app` part: nothing in the framework speaks for the application;
  - messages are sent from any thread, to one sink behind a `Mutex`, so lines never mix. Only text crosses threads;
  - a message nothing keeps costs one atomic load, and is never formatted;
  - until a host sets a sink, messages go to `stderr`, so nothing is lost with no host;
  - `DOVETAIL_LOG` takes `warning,gpu=detail,input=off`: a level for every part, then one per part. Level names ignore case; part names do not. With no variable, `Info` and above are kept. Unreadable pieces are logged as a warning;
  - `DOVETAIL_LOG_INPUT=1` means `input=detail`, and also sends the log to `stderr`;
  - the file is `<settings>/<identity id, or name>/logs/<UTC time>-<pid>.log`, such as `2026-12-09T14-03-22Z-4711.log`. The pid keeps two copies in one second apart. With no identity there is no file, and none in pumped tests;
  - the newest 10 runs are kept (`KEPT_RUNS`). Past 10 MB (`MOST_BYTES`), one line says the log is full and the rest of the run is not written;
  - no buffer: each line goes to the system at once, so a panic or forced exit loses nothing;
  - also to `stderr` under `dovetail dev` (`DOVETAIL_DEV_STATE` set) or when `DOVETAIL_LOG` is set;
  - the framework never prints: `eprintln!` and the like are banned outside `dovetail-cli`, `dovetail-testing`'s runner output and the log's own sinks.
- **Consequences, a panic:**
  - the desktop installs a panic hook at start, keeping and calling the one already there. On any thread it logs an error under `panic` and the backtrace as `Info`. On the UI thread it also keeps a `PanicReport`. It touches no application state, since a `RefCell` may be borrowed;
  - a panic on a task's thread ends only the task (`TaskEnd::Panicked`);
  - `Caught` wraps the `Runner`: each of its five handler methods runs inside `catch_unwind`. A panic is kept, the loop is told to exit, and no more application code runs. No unwinding crosses winit, Objective-C or Windows' own code;
  - once `run_app` returns, the rescues run, each in its own `catch_unwind`. A rescue is registered with `on_panic` and returns a short note, or `None` if it had nothing to save. Rescues read state with `try_` methods and give up if it is in use;
  - the report `<time>-<pid>.crash.txt` is written with `write_whole` beside the logs, newest 10 kept. It holds the program, its version, Dovetail's version, the system, the GPU, the message, place, thread, the rescues' notes and the backtrace. Nothing from a document beyond what the panic message says. With no identity it goes to the log only;
  - the process ends with code 101 through `platform::end_now` (`TerminateProcess` on Windows, `_exit` on Unix). Nothing is dropped and no destructors run;
  - at the next start, `crash_reports()` lists unseen reports, newest first. Marking one seen renames it to `.crash.seen.txt`.
- **Consequences, other:** libraries that use the `log` crate, such as wgpu, do not reach our log; wgpu's errors that matter come through its callbacks. An application can add its own bridge. A crash that is not a panic ends the program with nothing saved.
- **Rejected:** the `log` crate's interface: a dependency for `dovetail-core`, and module paths are not parts a user can name. `tracing`: more than needed, and larger. Catching only where `run_app` returns: hangs on Windows (see Notes). Catching round each call into the application and keeping the window open: state may be half changed, and there are dozens of such calls. Saving in the panic hook: borrows may still be held, so it would panic again and abort. `std::process::exit(101)`: runs thread-local destructors, one of which panicked on Windows and aborted with `0xC0000409`.

## Built

- `crates/dovetail-core/src/log.rs`: `log` module with `Level`, `Filter` (`parse`, `from_env`), `Record`, `Sink`, `enabled`, `write`, `filter`, `set_filter`, `set_sink`, `capture`/`Capture`, `folder`, `write_crash_report`. Macros `error!`, `warning!`, `info!`, `detail!` at the crate root (`dovetail::info!`).
- `crates/dovetail-core/src/log_file.rs`: `LogFile::start(dir, first_line)`, `into_sink(also_stderr)`, `KEPT_RUNS`, `MOST_BYTES`, crash file writing.
- `crates/dovetail-core/src/panics.rs`: `on_panic`, `Rescue` (dropping it removes the rescue), `host::run_rescues`, `host::install_panic_hook`, `host::take_panic_report`, `PanicReport`.
- `crates/dovetail-core/src/crash.rs`: `crash_reports()`, `crash_reports_in(dir)`, `CrashReport` (`text`, `time`, `path`, `folder`, `mark_seen`).
- `crates/dovetail-core/src/files.rs`: `open_folder` and `host::set_folder_opener`; the desktop fills it with Explorer, `open` or `xdg-open`.
- `crates/dovetail-desktop/src/logging.rs`: `start` sets filter and file from the identity, first line names app, versions, system and process; `finish` returns to `stderr`. Logs `dovetail-text` problems.
- `crates/dovetail-desktop/src/app/caught.rs`: `Caught`, the guarded handler, and the report text. `Pumped` uses it too and hands a panic back to the test with `resume_unwind`.
- `crates/dovetail-desktop/src/platform/end.rs`: `end_now(code)`.
- `crates/dovetail-text`: `TextProblem`, `ProblemReporter`, `set_problem_reporter`. An unreadable font is told once per file; a character with no font once per block of 128 characters.
- `dovetail-render`: surface errors (lost surface, refused image as warnings; timeout, out of date as details). Desktop: frames over 100 ms under `frames`, at most once a second.
- `dovetail-documents`: `DocumentFile::keep_recovery` registers a rescue that writes a snapshot at once. `Settings::keep_in_file` registers one that writes a waiting change.
- `dovetail-controls`: `CrashReportDialog` (error icon, "<app> stopped unexpectedly", read-only ten-line box, Close first and focused, Copy, Open folder; Escape closes; English, German, Arabic). `TextField` has a `read_only` option.
- `dovetail-testing`: `TestUi::logged(level)`, `TestWindows::logged(level)`, `TestUi::rescue`.
- `examples/documents`: shows the newest report before its offer to recover. Hidden `--panic-after-edit` switch panics in a `Task::after` callback; the self-test checks exit code 101, one report naming the panic and recovery copy but not the part "C7", the dialog, and recovery. Runs in CI on all three systems.
- Tests: `dovetail-core/tests/log.rs` (incl. ignored `measure_ten_thousand_lines`), `dovetail-core/tests/no_prints.rs`, `kept_settings.rs`, `dovetail-testing/tests/logged.rs`, `dovetail-controls/tests/crash_dialog.rs`.
- Guide: chapter 6 section "When something goes wrong"; Garden Planner (chapters 6 to 10) logs opened files and shows the report; sample `crash-report`.
- `dovetail new`: its `AGENTS.md` says to log with `dovetail::info!` and show `CrashReportDialog`; checked by `new.rs`.
- `prototypes/panic-out-of-winit`: `--check` runs cases `resumed`, `redraw`, `resize`, `timer`, `user`; `--case key|click --guarded` for a person; `--drop` drops after the loop.

## Left to do

Nothing.

## Notes

- **winit does not carry every panic out on Windows.** winit 0.30.13 catches each callback's panic but checks for it only after dispatching a window message. A panic in `new_events` or `about_to_wait` (where Dovetail runs timers, task results and root rebuilds) then hangs the program until some message arrives. The guarded handler avoids this on every system.
- **Do not drop the GPU after a panic.** On Windows, dropping a `Gpu` and its `WindowSurface` that never drew a frame ends the process with exit code 2173, with or without a panic ([#34](https://github.com/obsidianreachltd/dovetail-ui/issues/34)). With only one of the Vulkan and DX12 backends it is fine.
  - It is destroying the wgpu instance that ends the process: dropping the device, or a surface while the instance lives on, is fine. It happens whether or not the surface was configured, in any drop order, inside the event loop or after it, and with every implicit Vulkan layer turned off. It was seen with an NVIDIA TITAN RTX and driver 616.56, so it is probably the driver's.
  - Applications do not meet it: after a panic they end with `process::exit`, and no `Gpu` is made until a window draws. A `TestWindows` test that panics while its first window opens does: the process ends with 2173 instead of 101, after the panic's message.
  - Keeping the instance alive avoids it. Dovetail does not, since only a rare test's exit code changes.
- **Captures are per thread,** since tests run in parallel. Messages from other threads, such as a task's work, are not collected. `enabled` is true for every level while a capture runs on the thread. `TestWindows` is shared by all window tests, so its list holds every test's messages.
- **The guarded way works on all systems:** prototype cases were caught with the hook first, a backtrace, the `RefCell` free and a file written, on Windows, Linux (X11, Wayland) and macOS. On macOS the menu bar and Dock were left as they should be.
- **Measurements (Windows 11):** 10,000 `Info` lines to file: 37 to 40 ms release (about 4 µs a line), 49 to 50 ms debug. 10,000 messages nothing keeps: 48 µs release (about 5 ns each), 200 µs debug. Backtrace capture in the hook: 26 to 40 ms release, 156 to 168 ms debug; paid once while ending.
- **A report may hold private data** if the panic message quotes a document. The dialog shows it before the user copies it, and nothing is sent.

## Follow-up

- Crashes that are not panics need the system's dump files. Not planned.
- Sending reports to a server, with the user's consent. Not planned.
- A bridge from the `log` crate into the log, so wgpu's own messages are kept. Not planned.
