# M29 plan — Diagnostics

| Field | Value |
|---|---|
| ID | M29 |
| Status | In progress |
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

1. [ ] **Settle D0045, then accept it.** [D0045](../../decisions/D0045-log-and-panic-reports.md) proposes a log of our own in `dovetail-core`, and catching a panic where winit's loop returns. Before it is accepted:
   - **a prototype** in `prototypes/panic-out-of-winit`: a window that panics in a key press, a redraw and a timer. On Windows, Linux (X11 and Wayland) and macOS, check that the panic comes out of `run_app` to a `catch_unwind` round it, that thread-locals and signals can still be read after it, and that the hook sees the backtrace. Record what each system does in the prototype's report;
   - if a system cannot carry the panic out, choose what to do there instead, such as rescuing from the hook with `try_borrow` only, and write it into D0045;
   - the user agrees the decision, which is then set to Accepted.
   - **Progress on 2026-12-09:**
     - the prototype is in `prototypes/panic-out-of-winit`, and its [report](../../architecture/panic-out-of-winit-prototype.md) has the results. It has five cases `--check` runs alone (`resumed`, `redraw`, `resize`, `timer`, `user`) and two for a person (`key`, `click`). It tries two ways of catching: round `run_app` only, and **guarded**, where a wrapper runs each handler method inside `catch_unwind`, keeps the panic and ends the loop;
     - **on Windows,** guarded caught every case in 3 runs of 3. The hook ran first with a backtrace, the borrowed `RefCell` was free, and a file could be written;
     - **relying on winit alone hangs on Windows** for a panic in `new_events` or `about_to_wait`: winit keeps the panic but looks for it only after it dispatches a message. Dovetail runs its timers, task results and root rebuilds there, so this is a bug today: [B0024](../../bugs/B0024-panic-in-a-timer-hangs-on-windows.md);
     - **dropping a GPU that never drew a frame** ends the process on Windows with exit code 2173, with or without a panic: [B0025](../../bugs/B0025-gpu-dropped-before-first-frame-ends-process.md);
     - **D0045 changed** while still Proposed: the desktop catches a panic in each of its handler methods, and ends with `process::exit(101)` without dropping windows or the GPU;
     - **still to do:** the results from Linux and macOS, from a new CI step, "Panic prototype (M29)", which runs `--check` on all three systems; the checks by hand in the report, including Wayland; and the user's agreement to accept D0045.
2. [ ] **The log in `dovetail-core`:** a `log` module with:
   - `Level` (`Error`, `Warning`, `Info`, `Detail`), and the macros `error!`, `warning!`, `info!` and `detail!`, each taking a part and a format string;
   - the filter read from `DOVETAIL_LOG`, with `DOVETAIL_LOG_INPUT` meaning `input=detail`, and a function to test whether a part's level is on, so costly messages are not made when no one keeps them;
   - `host::set_log_sink`, for the host to say where messages go. A message from any thread goes to the sink behind a `Mutex`;
   - unit tests for the filter's text, for levels, and for messages sent from another thread.
3. [ ] **The log's file and `stderr`,** set up by the desktop's `start`:
   - `logs/<time>.log` in the settings folder of the application's identity, with only the last 10 kept. Each line has the time since start, the level, the part and the message;
   - flushed after each message at `Warning` and above, so a crash loses none of them. Measure what logging 10,000 `Info` lines costs on Windows, and record it here;
   - `stderr` as well under `dovetail dev` or with `DOVETAIL_LOG` set;
   - no file with no identity, and none in tests.
4. [ ] **Testing the log** in `dovetail-testing`: `TestUi` and `TestWindows` collect what is logged while they run, and `logged(level)` returns it, so a test can check a message was written (criterion 5).
5. [ ] **The framework's messages go to the log** (criteria 1 and 2):
   - each `eprintln!` in the framework's crates becomes a message with a part: `window`, `files`, `shell`, `gpu`, `documents`, `print`, `locale` and `app`;
   - `DOVETAIL_LOG_INPUT`'s lines become `detail!("input", ..)`;
   - new messages: GPU device loss and its recovery, surface errors, a font that cannot be read, text with no font for its characters (once for each script), and a frame that takes over 100 ms (at most once a second);
   - a test that scans the framework's crates, other than `dovetail-cli`, and fails on `eprintln!` or `println!` outside tests;
   - update B0004's record and `AGENTS.md` for `DOVETAIL_LOG`.
6. [ ] **Catching a panic on the UI thread** (criterion 3), as step 1 decided:
   - `dovetail_core::on_panic(callback)` registers a rescue, and the desktop's panic hook keeps the report;
   - the desktop's `Runner` runs each of its handler methods inside `catch_unwind`, keeps a panic and ends the loop. Once `run_app` returns, `run` and `run_windows` run the rescues, write `<time>.crash.txt` with `write_whole`, and end with `process::exit(101)`, dropping nothing. This also fixes [B0024](../../bugs/B0024-panic-in-a-timer-hangs-on-windows.md), with a test that panics in a `Task::after` callback;
   - `dovetail-documents` registers a rescue that writes a recovery copy of each document with changes, and `Settings` one that writes a change waiting;
   - a test with `TestUi`'s rescues, and a test in `examples/documents`' self-test: a copy of the program edits a board and is made to panic with a hidden `--panic-after-edit` switch. The self-test checks that the report exists, that it holds no part of the board, and that a second copy recovers the edit.
7. [ ] **The next start** (criterion 4):
   - `crash_reports()` lists the reports not yet seen, newest first, and `CrashReport` has the text, the time and `mark_seen`;
   - a standard `CrashReportDialog` in `dovetail-controls`: what happened in plain words, the report in a read-only text box, and **Copy**, **Open folder** and **Close**. Its words are messages in English, German and Arabic;
   - `examples/documents` shows it on start when a report is waiting, before its offer to recover, and its self-test checks the dialog with the report from step 6;
   - tests with `TestUi` for the dialog's buttons and its accessibility.
8. [ ] **The guide and the new project:**
   - a section in the guide's chapter on files and documents, or the testing chapter, as the read-through finds best: logging from an application, reading the log, and showing a report. Garden Planner logs what it opens and shows the dialog. The samples come from `examples/guide`;
   - `dovetail new`'s `main` already calls `set_identity`; its `AGENTS.md` gets a rule to log with `dovetail::info!` and the others, not `println!`, and `new.rs`'s test checks it.
9. [ ] **Writing it down:** `crates.md`, the glossary (log, part, panic report, rescue), the API documentation with examples, and a line in `AGENTS.md`.
10. [ ] **The report,** then the status in the overview, this plan and the matrix.

## Prototypes and open decisions

- [D0045](../../decisions/D0045-log-and-panic-reports.md) (Proposed): a log of our own, not the `log` crate, and the panic caught where winit's loop returns. Step 1 settles it.
- **The prototype** `prototypes/panic-out-of-winit`, in step 1: whether a panic in each kind of callback can be caught on each system. Windows is done; see its [report](../../architecture/panic-out-of-winit-prototype.md).
- **Where the report dialog lives:** `dovetail-controls` has dialogs, the clipboard and messages. Opening a folder needs the system: the plan assumes core's hook that opens web addresses (M26) opens a `file:` address too. If it does not, step 7 adds a `reveal` call to the shell host.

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

## Done when

1. The framework's warnings and errors, and an application's own messages, are written to a log file in the application's settings folder on Windows, Linux and macOS.
2. An environment variable chooses the level for each part, and `DOVETAIL_LOG_INPUT`'s messages go through it.
3. A panic on the UI thread saves recovery copies of open documents and writes a report before the application ends.
4. On the next start, the application can show the report from a standard dialog.
5. Tests can check what was logged, and that a panic writes a report.
