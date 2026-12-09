# M29 plan — Diagnostics

| Field | Value |
|---|---|
| ID | M29 |
| Status | Done |
| Overview | [M29 overview](../overviews/M29-diagnostics.md) |
| Last updated | 2026-12-09 |

## Goal

Let an application and its developer find out what went wrong, through a log written to a file. A panic on the UI thread saves the user's work and leaves a report, and the framework's own warnings go to the same log.

## Starting point

- **Messages go to `stderr`:** about 30 `eprintln!` calls in the framework's crates (not counting the command-line tool):
  - `dovetail-desktop`: windows that cannot open, dropped files, other copies, the shell and notifications, recent files, and GPU recovery in `app.rs`;
  - `dovetail-render/src/gpu.rs`: the device-lost and error callbacks, which wgpu calls on threads of its own;
  - `dovetail-documents`: recovery copies and recent files that cannot be written;
  - `dovetail-print`, `dovetail-locale` and the facade's `run`.
- **`DOVETAIL_LOG_INPUT`** in `dovetail-desktop/src/app.rs` writes every key, input-method and focus event to `stderr` (B0004).
- **Panics:** `task.rs` catches a panic on a task's thread and ends the task with `TaskEnd::Panicked`. Nothing catches a panic on the UI thread. `dovetail-testing`'s `TestWindows` catches a test's panic so it can close the windows.
- **Where to write:** `settings_dir(app)` gives the settings folder, and `write_whole` (M34) writes a file safely. `dovetail::identity()` gives the application's name, id and version, set by `set_identity(identity!())`, which `dovetail new` writes into `main` (M27). Applications without it have no identity.
- **The run functions:** `dovetail-desktop`'s `run` and `run_windows` call winit's `run_app`, and `start` installs the hooks the framework needs.
- **Recovery (M11):** a `Document` with `keep_recovery` writes a recovery copy after a pause, with `write_snapshot`. The application offers what `Recovery::found` returns; there is no standard dialog. `examples/documents`' self-test kills a copy of itself and checks that a second copy recovers the work.
- **Settings (M34):** `Settings` writes a change still waiting when it is dropped, which a panic may skip.
- **`dovetail dev`** starts the application with `DOVETAIL_DEV_STATE` set, so the application can tell it runs under `dev`.

## Steps

1. [x] **Settle D0045, then accept it.** [D0045](../../decisions/D0045-log-and-panic-reports.md) proposes a log of our own in `dovetail-core`, and catching a panic where winit's loop returns. Before it is accepted:
   - **a prototype** in `prototypes/panic-out-of-winit`: a window that panics in a key press, a redraw and a timer. On Windows, Linux (X11 and Wayland) and macOS, check that the panic comes out of `run_app` to a `catch_unwind` round it, that thread-locals and signals can still be read after it, and that the hook sees the backtrace. Record what each system does in the prototype's report;
   - if a system cannot carry the panic out, choose what to do there instead, such as rescuing from the hook with `try_borrow` only, and write it into D0045;
   - the user agrees the decision, which is then set to Accepted.
   - **Progress on 2026-12-09:**
     - the prototype is in `prototypes/panic-out-of-winit`, and its [report](../../architecture/panic-out-of-winit-prototype.md) has the results. It has five cases `--check` runs alone (`resumed`, `redraw`, `resize`, `timer`, `user`) and two for a person (`key`, `click`). It tries two ways of catching: round `run_app` only, and **guarded**, where a wrapper runs each handler method inside `catch_unwind`, keeps the panic and ends the loop;
     - **on Windows,** guarded caught every case in 3 runs of 3. The hook ran first with a backtrace, the borrowed `RefCell` was free, and a file could be written;
     - **relying on winit alone hangs on Windows** for a panic in `new_events` or `about_to_wait`: winit keeps the panic but looks for it only after it dispatches a message. Dovetail runs its timers, task results and root rebuilds there, so this is a bug today: [B0024](../../bugs/B0024-panic-in-a-timer-hangs-on-windows.md);
     - **dropping a GPU that never drew a frame** ends the process on Windows with exit code 2173, with or without a panic: [B0025](../../bugs/B0025-gpu-dropped-before-first-frame-ends-process.md);
     - **D0045 changed** while still Proposed: the desktop catches a panic in each of its handler methods, and ends with `process::exit(101)` without dropping windows or the GPU;
     - **Linux and macOS:** a new CI step, "Panic prototype (M29)", runs `--check` on all three systems. It passed on commit `2f040ab`, so guarded catching works on Linux (X11) and macOS too;
     - Wayland, and a key press and a click on each system, move to this milestone's checks by hand;
   - **Done on 2026-12-09:** the user accepted D0045 as it now stands.
2. [x] **The log in `dovetail-core`:** a `log` module with:
   - `Level` (`Error`, `Warning`, `Info`, `Detail`), and the macros `error!`, `warning!`, `info!` and `detail!`, each taking a part and a format string;
   - the filter read from `DOVETAIL_LOG`, with `DOVETAIL_LOG_INPUT` meaning `input=detail`, and a function to test whether a part's level is on, so costly messages are not made when no one keeps them;
   - `host::set_log_sink`, for the host to say where messages go. A message from any thread goes to the sink behind a `Mutex`;
   - unit tests for the filter's text, for levels, and for messages sent from another thread.
   - **Done on 2026-12-09:**
     - `dovetail-core/src/log.rs`, a public `log` module, with `Level`, `Filter`, `Record`, `Sink`, `enabled`, `write`, `filter` and `set_filter`. The macros `error!`, `warning!`, `info!` and `detail!` are at the crate's root, so the facade has them as `dovetail::info!` and the others;
     - **the filter:** `Filter::parse` reads text such as `warning,gpu=detail,input=off` on top of the default, which keeps `Info` and above. It returns the pieces it could not read, so the host can log them. Level names are read whatever their case; parts are names in code, so their case matters. `Filter::from_env` reads `DOVETAIL_LOG`, and `DOVETAIL_LOG_INPUT` keeps the `input` part's details;
     - **the cost of a message nothing keeps:** one atomic load of the widest level any part keeps. Past that, a read lock and the filter. A message is made only once it is known to be kept, so a costly `Display` is not run;
     - **the sink:** `host::set_log_sink`, also `log::set_sink`. Messages go to it one at a time, behind a `Mutex`, so lines from threads never mix. **Added beyond D0045:** until a host sets a sink, messages go to `stderr`, as the framework's `eprintln!` calls do today, so nothing is lost in a program or test with no host;
     - **tests:** 10 unit tests in `log.rs` for levels, the filter's text, wrong pieces, `DOVETAIL_LOG_INPUT`, the widest level and a record's line. `tests/log.rs` has 4 more for the global sink and filter, one at a time: the macros, the filter, a message that is never made, and 800 messages from 8 threads each arriving whole and in order. The macros' examples run as doctests;
     - **an interruption on the way:** the first try at this step was cut off, and left `log.rs`, `lib.rs` and the test file full of null bytes, and some build files damaged. `lib.rs` was restored from git and the others written again.
3. [x] **The log's file and `stderr`,** set up by the desktop's `start`:
   - `logs/<time>.log` in the settings folder of the application's identity, with only the last 10 kept. Each line has the time since start, the level, the part and the message;
   - flushed after each message at `Warning` and above, so a crash loses none of them. Measure what logging 10,000 `Info` lines costs on Windows, and record it here;
   - `stderr` as well under `dovetail dev` or with `DOVETAIL_LOG` set;
   - no file with no identity, and none in tests.
   - **Done on 2026-12-09:**
     - `LogFile` in `dovetail-core/src/log_file.rs`, exported from `log`. `LogFile::start(dir, first_line)` makes `logs/` if needed and a file named by the time in UTC and the process's id, such as `2026-12-09T14-03-22Z-4711.log`. The id keeps two copies started in the same second apart. It removes the oldest `.log` files so 10 are left (`KEPT_RUNS`), and leaves other files, such as step 6's reports, alone. `into_sink(also_stderr)` gives the sink;
     - `dovetail-desktop/src/logging.rs`: `start` sets the filter from the environment, and with an identity writes to the settings folder named by the identity's id, or its name when it has no id. The first line says the application, its version, Dovetail's version, the system and the process. Pieces of `DOVETAIL_LOG` that could not be read are logged as a warning. `finish` sends messages to `stderr` again. Neither runs in pumped tests;
     - **done differently: no buffer, so no flushing.** Each line is written to the system at once, which is enough to survive a panic or `process::exit`, since the system keeps what was written. Only a crash of the whole machine could lose lines. It costs little, as measured below;
     - **the 10 MB limit** from the Risks: past `MOST_BYTES`, one line says the log is full, and the rest of the run is not written;
     - **measured** on Windows 11 with `measure_ten_thousand_lines` in `tests/log.rs`, ignored unless asked for. 10,000 `Info` lines through `info!` into a file: 37 to 40 ms in a release build (about 4 µs a line), 49 to 50 ms in a debug build. 10,000 messages nothing keeps: 48 µs in release (about 5 ns each), 200 µs in debug;
     - **checked by hand on Windows:** `examples/documents`' self-test starts three copies, and each wrote its own file in `%APPDATA%\dev.dovetailui.examples.documents\logs`. With `DOVETAIL_LOG=info,loud`, the lines went to `stderr` too, with a warning that `loud` could not be read;
     - **tests:** 5 for the file in `log_file.rs` (the time's text, the first line and records, keeping the newest runs, a full file, a folder that cannot be made) and 1 in `logging.rs` for the folder's name and the first line.
4. [x] **Testing the log** in `dovetail-testing`: `TestUi` and `TestWindows` collect what is logged while they run, and `logged(level)` returns it, so a test can check a message was written (criterion 5).
   - **Done on 2026-12-09:**
     - **a capture in core:** `log::capture()` gives a `Capture` that collects every message written on its thread while it lives, at every level, whatever the filter keeps. Messages the filter keeps still go to the sink too. `records`, `at_least(level)` and `clear` read it. Captures can be nested, and dropping one stops it. `enabled` is true for every level while a capture runs on the thread, so a message a test needs is made;
     - **why a capture for each thread:** the filter and the sink are the same for every thread, and tests run on many threads at once. A capture keeps each test's messages apart. Messages from other threads, such as a task's work, are not collected, and the documentation says so;
     - **`TestUi::logged(level)` and `TestWindows::logged(level)`** return the messages at `level` or more important, oldest first. Each starts its capture first, so what the first build logs is kept. `TestWindows` is made once for all window tests, so its list holds every test's messages;
     - **tests:** `dovetail-testing/tests/logged.rs` checks a detail from the first build and a warning and an information from clicks, and that a test on another thread sees only its own. `what_a_real_window_logs_is_seen` in `tests/windows.rs` checks `TestWindows`. `tests/log.rs` in core checks nested captures, every level, the sink still getting what it keeps, and another thread not being collected. `capture`'s example runs as a doctest;
     - **checked:** after step 3, every example's and guide chapter's self-test passed on Windows.
5. [x] **The framework's messages go to the log** (criteria 1 and 2):
   - each `eprintln!` in the framework's crates becomes a message with a part: `window`, `files`, `shell`, `gpu`, `documents`, `print`, `locale` and `app`;
   - `DOVETAIL_LOG_INPUT`'s lines become `detail!("input", ..)`;
   - new messages: GPU device loss and its recovery, surface errors, a font that cannot be read, text with no font for its characters (once for each script), and a frame that takes over 100 ms (at most once a second);
   - a test that scans the framework's crates, other than `dovetail-cli`, and fails on `eprintln!` or `println!` outside tests;
   - update B0004's record and `AGENTS.md` for `DOVETAIL_LOG`.
   - **Done on 2026-12-09:**
     - **the prints:** 29 `eprintln!` lines in the desktop, render, documents, locale, print and facade packages are now log messages. The parts used are `window`, `files`, `shell`, `gpu`, `documents`, `locale`, `print` and `input`. `app` was not needed: nothing in the framework speaks for the application. Failures that end something, such as a window that could not open, are errors. Things the application carries on without, such as notifications that are turned off, are warnings;
     - **the input log:** its lines are `detail!("input", ..)`, so `DOVETAIL_LOG=input=detail` and `DOVETAIL_LOG_INPUT=1` both turn them on, and each line has the log's time. `DOVETAIL_LOG_INPUT` also sends the log to `stderr`, as before;
     - **new messages:** surface errors in `dovetail-render` (a lost surface and a refused image are warnings; a timeout and an out-of-date surface are details); a frame that takes over 100 ms, under `frames`, at most once a second; and problems with fonts, under `fonts`;
     - **fonts:** `dovetail-text` depends on nothing, so it cannot use the log. It tells a `TextProblem` to a reporter that the desktop sets with `set_problem_reporter`, and the desktop writes it to the log. A font that cannot be read is told once for each file. A character no font has is told once for each block of 128 characters, not once for each script: `dovetail-text` has no table of scripts, and a block is close enough to keep the log short;
     - **the scan:** `dovetail-core/tests/no_prints.rs` fails on `println!`, `eprintln!`, `print!`, `eprint!` or `dbg!` in any framework package outside test modules and comments. It leaves out `dovetail-cli`, which prints to its user, `dovetail-testing`, which prints its test runner's results, and the log's own sinks. `ui_clock.rs` now also accepts the two real-time reads the slow-frame message makes;
     - **documents:** `AGENTS.md` says the framework logs and does not print. B0004 and the examples' table of environment variables describe `DOVETAIL_LOG` and the input part;
     - **checked:** clippy on Windows, macOS and Linux, the workspace tests, and every example's and guide chapter's self-test on Windows. Chapter 9's self-test failed once with exit code 101, then passed 9 runs in a row. Its output was not kept, so the cause is not known; it is watched for in step 10.
6. [x] **Catching a panic on the UI thread** (criterion 3), as step 1 decided:
   - `dovetail_core::on_panic(callback)` registers a rescue, and the desktop's panic hook keeps the report;
   - the desktop's `Runner` runs each of its handler methods inside `catch_unwind`, keeps a panic and ends the loop. Once `run_app` returns, `run` and `run_windows` run the rescues, write `<time>.crash.txt` with `write_whole`, and end with `process::exit(101)`, dropping nothing. This also fixes [B0024](../../bugs/B0024-panic-in-a-timer-hangs-on-windows.md), with a test that panics in a `Task::after` callback;
   - `dovetail-documents` registers a rescue that writes a recovery copy of each document with changes, and `Settings` one that writes a change waiting;
   - a test with `TestUi`'s rescues, and a test in `examples/documents`' self-test: a copy of the program edits a board and is made to panic with a hidden `--panic-after-edit` switch. The self-test checks that the report exists, that it holds no part of the board, and that a second copy recovers the edit.
   - **Done on 2026-12-09:**
     - **in core:** `on_panic(rescue)` returns a `Rescue`, and dropping it removes the rescue. A rescue returns a short note for the report, such as "a recovery copy of a Board was written", or `None` when it had nothing to save. `host::run_rescues` runs them all, each inside its own `catch_unwind`. `host::install_panic_hook` keeps the hook already there and calls it too. On any thread, it logs an error under `panic`, logs the backtrace as information, and keeps a `PanicReport` that `host::take_panic_report` gives on that thread. `log::write_crash_report` writes `<time>-<pid>.crash.txt` with `write_whole`, and keeps the newest 10;
     - **in the desktop:** `app/caught.rs` has `Caught`, which winit calls instead of the `Runner`. It runs each of the `Runner`'s five methods inside `catch_unwind`. After a panic, `run` runs the rescues, writes the report into the log's folder and ends with code 101, without calling `finish` or dropping anything. The report holds the program, Dovetail's version, the system, the GPU, the message, the place, the thread, what the rescues saved and the backtrace. With no identity there is no folder, so the report goes to the log. `run_windows` goes through `run`, so it is covered too. The hook is installed only outside tests;
     - **done differently: the end.** `std::process::exit(101)` ran the main thread's thread-local destructors on Windows. One of them panicked while dropping, so the process aborted with `0xC0000409`. `platform/end.rs` ends the process with `TerminateProcess` on Windows and `_exit` on Unix, so nothing more runs. The log has no buffer and the report is written whole, so nothing is lost. This keeps D0045's intent, which is to end at once and drop nothing;
     - **in tests:** `Pumped` uses `Caught` too. After a pump it hands a caught panic back to the test with `resume_unwind`, so the test fails as before, but no unwinding crosses winit. `TestUi::rescue` runs the rescues and returns their notes, without panicking;
     - **rescues:** `DocumentFile::keep_recovery` registers one that writes a snapshot of unsaved changes at once, without waiting for edits to stop. `Settings::keep_in_file` registers one that writes a change still waiting. Both read with `try_` methods and give up if their state is in use;
     - **[B0024](../../bugs/B0024-panic-in-a-timer-hangs-on-windows.md) is fixed.** The documents example's hidden `--panic-after-edit` copy panics in a `Task::after` callback, which runs from `new_events`. So one copy checks both the timer case and the rescue, rather than a separate test for each. Its snapshots wait 10 minutes, so only the rescue can keep the work. The self-test points the copy's settings folder at a temporary folder (`APPDATA`, `HOME` on macOS or `XDG_CONFIG_HOME`). It checks that the copy ends with code 101 and that there is one report, which names the panic, the program and the recovery copy, and does not hold the part named "C7". A second copy then recovers the edit;
     - **CI:** the documents self-test runs on all three systems in place of the panic prototype's step. The prototype stays for its report;
     - **tests:** `panics.rs` in core (rescues in order, one that panics, one dropped while they run, the hook's report), the crash file in `log_file.rs`, `caught.rs`'s report text, `a_panic_writes_a_recovery_copy_of_unsaved_work` in documents, `a_change_waiting_to_be_written_is_written_after_a_panic` in `kept_settings.rs`, and `a_test_runs_the_rescues_a_panic_would` in `dovetail-testing`;
     - **checked:** clippy on Windows, macOS and Linux, the workspace tests, the window tests, and the self-tests of all 20 examples and 10 guide chapters on Windows. The panic copy on Linux and macOS will first run in CI.
7. [x] **The next start** (criterion 4):
   - `crash_reports()` lists the reports not yet seen, newest first, and `CrashReport` has the text, the time and `mark_seen`;
   - a standard `CrashReportDialog` in `dovetail-controls`: what happened in plain words, the report in a read-only text box, and **Copy**, **Open folder** and **Close**. Its words are messages in English, German and Arabic;
   - `examples/documents` shows it on start when a report is waiting, before its offer to recover, and its self-test checks the dialog with the report from step 6;
   - tests with `TestUi` for the dialog's buttons and its accessibility.
   - **Done on 2026-12-09:**
     - **in core:** `crash_reports()` lists the reports not yet seen in the log's folder, newest first, and `crash_reports_in(dir)` lists those in any folder. `CrashReport` has `text`, `time` (the file's time), `path`, `folder` and `mark_seen`. Marking a report seen renames it to end with `.crash.seen.txt`, and the newest 10 reports are kept, seen or not. `log::folder()` gives the log's folder from the identity, so the desktop and the list agree on it. The desktop's own copy was removed;
     - **opening a folder:** `open_url` opens only web and mail addresses, so core has a new hook, `open_folder`, with `host::set_folder_opener`. The desktop installs one that uses Explorer, `open` on macOS or `xdg-open`, and none in tests;
     - **a read-only text field:** `TextField` has a new `read_only` option. The text can be selected, moved through and copied, but keys and tools that would change it are refused, and assistive tools are told it is read-only. Refused keys go on to the parents, so Enter and Escape still reach the dialog;
     - **`CrashReportDialog`** in `dovetail-controls` uses `Dialog` with the error icon. It says "<app> stopped unexpectedly", using the identity's name, and says that what could be saved was saved. The report is in a read-only box of ten lines. **Close** comes first, so it takes focus. It marks the report seen and calls `on_close`, and Escape does the same. **Copy** puts the report on the clipboard and then says "Copied". **Open folder** shows the report's folder. Its words are messages in English, German and Arabic. Its example runs as a doctest;
     - **examples/documents** shows the newest report on start. It holds back `keep_recovery` until the dialog is closed, so the offer to recover comes second, never at the same time. In the self-test, the copy after the panic now runs with the same settings folder. It checks that the report is shown first and holds the panic's message, and that Close marks it seen. Then it checks that recovery is offered and gives back the edit;
     - **tests:** `crash.rs` in core (listing, order, marking seen), and `dovetail-controls/tests/crash_dialog.rs`. The dialog tests cover its title and focus, the read-only box and what assistive tools are told, typing refused, Copy, Open folder, Close and Escape marking the report seen, and its words in German and Arabic;
     - **found while checking:** chapter 10's self-test failed in 2 of 8 runs. The backtrace showed the cause of [B0023](../../bugs/B0023-guide-chapter-9-panics-on-close.md), which is older than M29: a timer from the guide's spacing check changes a component's state after its window has closed. The step 5 failure of chapter 9 was most likely the same. The bug now records the cause and two ways to fix it. It is not fixed here;
     - **checked:** clippy on Windows, macOS and Linux, the workspace tests, the window tests, and every example's and guide chapter's self-test on Windows, apart from chapter 10's flaky failure from B0023.
8. [x] **The guide and the new project:**
   - a section in the guide's chapter on files and documents, or the testing chapter, as the read-through finds best: logging from an application, reading the log, and showing a report. Garden Planner logs what it opens and shows the dialog. The samples come from `examples/guide`;
   - `dovetail new`'s `main` already calls `set_identity`; its `AGENTS.md` gets a rule to log with `dovetail::info!` and the others, not `println!`, and `new.rs`'s test checks it.
   - **Done on 2026-12-09:**
     - **where:** in chapter 6, "Documents", as a new section "When something goes wrong", after "Recovery after a crash". A panic's rescue writes the same recovery copy, and the report shows before the offer to recover, so it belongs beside it. It has three parts: "The log" (the macros, parts, the file and where it is, `DOVETAIL_LOG`, and `TestUi::logged`), "A panic" (what happens, rescues and `on_panic`), and "Showing the report" (`crash_reports`, `CrashReportDialog`, and its sample). "What you have" names the log and the report;
     - **Garden Planner**, in chapters 6 to 10, logs each garden the system asks it to open with `info!("files", ..)`, and shows `CrashReportDialog` on start when a report waits. Its offer to recover waits until the report is closed, through a `keep` closure in its state, as in the documents example. The samples `state`, `frame` and `system` changed, and a new `crash-report` sample shows the dialog. Chapter 7's window sample shows `{ report }` too, with a line that points back to chapter 6. A Rust block written by hand is refused by the samples test, so the `info!` line is quoted in the text and shown in the "Files from the system" sample;
     - **`dovetail new`:** its `AGENTS.md` says to log with `dovetail::info!` and the others, not `println!`, and to show a crash's report with `CrashReportDialog`. `new.rs`'s test checks both. Its `main` already calls `set_identity`, so a new project gets a log file and reports from its first run;
     - **checked:** the samples test, the CLI tests, clippy, the workspace tests, and every guide chapter's self-test on Windows. Chapter 9's self-test failed once in 5 runs, from [B0023](../../bugs/B0023-guide-chapter-9-panics-on-close.md), whose backtrace showed the same timer; the bug notes it.
9. [x] **Writing it down:** `crates.md`, the glossary (log, part, panic report, rescue), the API documentation with examples, and a line in `AGENTS.md`.
   - **Done on 2026-12-09:**
     - **`crates.md`** has a note "From M29": the log, the panic hook, rescues and `crash_reports` in core with only the standard library; the desktop's catching, report and `end_now`; font problems through a hook; `CrashReportDialog` and core's `open_folder`; and the test that no framework crate prints;
     - **the glossary** has Log, Panic report, Part (of the log) and Rescue;
     - **the API documentation:** every public item already had documentation, which `missing_docs` checks. `crash.rs` now has a module overview and an example for `crash_reports_in` and `mark_seen`, run as a doctest. The log, `on_panic` and `CrashReportDialog` already had examples;
     - **`AGENTS.md`** says that code holding unsaved work registers a rescue with `on_panic`. Step 5 had already added the rule that the framework logs and does not print.
10. [x] **The report,** then the status in the overview, this plan and the matrix.
   - **Progress on 2026-12-09:** the [report](../reports/M29-diagnostics.md) is written, and the matrix shows 3 of 5 criteria met (2, 4 and 5). The status stays In progress until the checks by hand in the Testing section are made on Linux and macOS, which meets criterion 1.
   - **Progress on 2026-12-09:** CI passed on Windows, Linux and macOS on commit `8515d0f`, with the documents self-test's panic copy and report, which met criterion 3. 4 of 5 criteria are met.
   - **Done on 2026-12-09,** after the checks by hand in the Testing section passed on Linux (X11 and Wayland) and macOS, which met criterion 1: an installed application wrote its log in its settings folder, a panic under `dovetail dev` showed its message in the terminal, and the prototype caught a key press and a click with `--guarded`, and passed `--check` under Wayland. On macOS the menu bar and the Dock were left as they should be. Every criterion is met. The [report](../reports/M29-diagnostics.md) lists the follow-ups.

## Prototypes and open decisions

- [D0045](../../decisions/D0045-log-and-panic-reports.md) (Accepted on 2026-12-09): a log of our own, not the `log` crate, and a panic caught in each of the desktop's handler methods.
- **The prototype** `prototypes/panic-out-of-winit`, in step 1: whether a panic in each kind of callback can be caught on each system. Windows is done; see its [report](../../architecture/panic-out-of-winit-prototype.md).
- **Where the report dialog lives:** `dovetail-controls` has dialogs, the clipboard and messages. Opening a folder needs the system: the plan assumes core's hook that opens web addresses (M26) opens a `file:` address too. If it does not, step 7 adds a `reveal` call to the shell host. *Settled in step 7:* it does not, so core has an `open_folder` hook.
- **Callbacks that outlive their component** (from [B0023](../../bugs/B0023-guide-chapter-9-panics-on-close.md), fixed on 2026-12-09 in the guide's code with `try_update`): a `Task::after` timer, or a task's progress and end, can run after the component whose state they change has gone, and `update` then panics. The framework could end them with the component, or drop such changes itself. It is a larger change than M29's, for the report's Follow-up section in step 10.

## Risks

- **A system may not carry a panic out of winit's loop,** or may abort instead. On Windows it does not, for `new_events` and `about_to_wait` (B0024), so the desktop catches the panic in its own handler instead and does not rely on winit. The prototype checks the same on Linux and macOS.
- **A rescue may itself panic,** for example when a document's state was half changed. Each rescue runs in its own `catch_unwind`, and the report says which failed.
- **Logging may slow drawing,** if the file is flushed often. Only `Warning` and above are flushed at once, and step 3 measures the cost.
- **The report may hold private data,** from a panic message that quotes a document. The report holds what the panic message says, as any crash report does; the dialog shows it to the user before they copy it, and nothing is sent anywhere.
- **Messages from other threads** must not touch the UI thread's state. The sink is behind a `Mutex` and is called only with text.
- **A loop of messages,** such as a frame warning every frame, could fill the disk. Frequent messages are limited, and only 10 files are kept. If a file passes 10 MB, the rest of the run is not written to it, and one line says so.

## Testing

- **Unit tests** in `dovetail-core` for the filter, the levels, the macros, messages from another thread, the folder's file names and removing old files, and reading reports.
- **Headless tests** with `TestUi` for what is logged, the rescues, and the report dialog, found by role and label.
- **The scan** that fails on `eprintln!` in the framework's crates.
- **`examples/documents`' self-test** makes a copy panic, checks the report and the recovered edit, and checks the dialog in a second copy, in CI on Windows, Linux and macOS.
- **Measurement:** the cost of logging 10,000 lines on Windows, recorded in step 3.
- **Checks by hand** on each system: an installed application (M27's package) writes its log in the right folder; a panic under `dovetail dev` shows its message in the terminal; and on Linux, both under X11 and Wayland.
- **The prototype's checks by hand,** from step 1: `cargo run -p prototype-panic-out-of-winit -- --check` in a Wayland session, and `--case key --guarded` and `--case click --guarded` on each system, pressing a key or clicking in the window. Each should print a `caught:` line and end with exit code 101. On macOS, check that the menu bar and the Dock are left as they should be.

## Done when

1. The framework's warnings and errors, and an application's own messages, are written to a log file in the application's settings folder on Windows, Linux and macOS.
2. An environment variable chooses the level for each part, and `DOVETAIL_LOG_INPUT`'s messages go through it.
3. A panic on the UI thread saves recovery copies of open documents and writes a report before the application ends.
4. On the next start, the application can show the report from a standard dialog.
5. Tests can check what was logged, and that a panic writes a report.
