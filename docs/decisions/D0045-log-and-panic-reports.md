# D0045 — A log of our own, and reports of panics

| Field | Value |
|---|---|
| ID | D0045 |
| Status | Accepted |
| Date | 2026-12-09 |

## Context

[M29](../milestones/overviews/M29-diagnostics.md) needs a log and a way to deal with a panic on the UI thread. Today:

- the framework writes about 30 messages straight to `stderr` with `eprintln!`, in the desktop, render, documents, print, locale and facade crates. An installed application has nowhere to show them;
- `DOVETAIL_LOG_INPUT` is a switch of its own in `dovetail-desktop`;
- a panic on a task's thread is caught (`task.rs`), but a panic on the UI thread ends the program with nothing saved and nothing written down;
- some messages come from other threads: wgpu calls the device-lost and error callbacks on threads of its own.

Two questions must be settled before work starts. Should the log be Dovetail's own or the `log` crate's interface? And how should a panic on the UI thread be caught, given that winit runs the application's code inside its event loop, and that on macOS that code is called from Objective-C?

## Decision

Dovetail has a log of its own in `dovetail-core`, with no dependencies. A panic hook keeps a report. The desktop catches a panic in each of its handler methods, ends the event loop, saves what it can, and ends the program.

**The log:**

- Four levels: `Error`, `Warning`, `Info` and `Detail`.
- Each message has a part, a short name such as `gpu`, `input`, `fonts` or `app`. The macros `error!`, `warning!`, `info!` and `detail!` take the part first, then a format string, as `warning!("gpu", "device lost: {why}")`.
- A message is sent from any thread. The log is kept behind a `Mutex`, and a message that no one will keep costs one check of a level.
- Where messages go is set once, at start, by the host: a file, `stderr`, or both. Tests can collect what is logged instead (`dovetail-testing`).
- The file is `<settings folder>/logs/<time>.log`, made from the application's `Identity` (M27). Each run starts a new file, and only the last 10 are kept. With no identity, there is no file.
- Messages go to `stderr` as well when the program runs under `dovetail dev` (it sets `DOVETAIL_DEV_STATE`) or when `DOVETAIL_LOG` is set.
- `DOVETAIL_LOG` sets the levels, in the form `warning,gpu=detail,input=detail`: a level for every part, then a level for each part named. With no variable, the file keeps `Info` and above.
- `DOVETAIL_LOG_INPUT=1` still works, and means `input=detail`.

**A panic on the UI thread:**

- The desktop installs a panic hook at start, which keeps the one already there and calls it too. The hook works on any thread, takes the message, where it happened and a backtrace, and logs them as an `Error`. A panic on a task's thread ends only the task, as today.
- On the UI thread, the hook also keeps the report's text for the desktop. It touches no application state: a `RefCell` may be borrowed when the panic happens.
- The desktop's handler for winit (`Runner`) runs each of its methods inside `catch_unwind`. A panic is kept, the loop is told to exit, and no more of the application's code runs. No unwinding crosses winit, Objective-C or Windows' own code.
- The [prototype](../architecture/panic-out-of-winit-prototype.md) showed why winit's own forwarding is not enough. On Windows, winit keeps a panic from `new_events` or `about_to_wait` but looks for it only after it next dispatches a message, so the program can wait for ever ([B0024](../bugs/B0024-panic-in-a-timer-hangs-on-windows.md)). Dovetail runs its timers and its root's rebuilds there.
- Once `run_app` returns, the desktop runs the rescues: callbacks that crates register on the UI thread with `dovetail_core::on_panic`. `dovetail-documents` writes a recovery copy of each document with changes, and `Settings` writes a change still waiting. Each rescue runs inside its own `catch_unwind`, so one that panics does not stop the others.
- Then the report is written beside the logs, as `<time>.crash.txt`. It holds the message, where it happened, the backtrace, the application's name and version, Dovetail's version, the system, the GPU, and how many recovery copies were saved. It holds nothing from a document. The program then ends at once with `std::process::exit(101)`, the code a panic gives. Windows, the GPU and the application are not dropped: once a panic has happened their state is not to be trusted, and dropping a GPU that never drew a frame can end the process on Windows ([B0025](../bugs/B0025-gpu-dropped-before-first-frame-ends-process.md)).
- `dovetail_core::crash_reports()` lists the reports the user has not seen. A standard dialog shows the newest, and lets the user copy it or open its folder. Closing the dialog marks the report seen.

## Consequences

- `dovetail-core` keeps no dependencies. Messages from every crate, and from the application, go to one place.
- Libraries that log through the `log` crate, such as wgpu, do not reach our log. wgpu's errors that matter already reach us through its callbacks. An application that wants the `log` crate's messages can add a small bridge itself; a later decision can add one to the framework.
- The `eprintln!` calls in the framework's crates move to the log. A test checks that no framework crate outside the command-line tool calls `eprintln!`.
- A panic in code winit runs outside the desktop's handler, such as winit's own code, is still carried out by winit where it can. A crash that is not a panic ends the program with nothing saved. The overview leaves such crashes out.
- B0024 is fixed by the same change, for applications that do not use the log at all.
- The log's file is written by a thread of its own or flushed after each message, as the plan decides, so a crash does not lose the last lines.

## Alternatives considered

- **The `log` crate's interface,** with Dovetail's own logger behind it. Libraries that use `log` would reach the same file. But it is a new dependency for `dovetail-core`, which has none, and D0002 asks us to build our own. Its targets are module paths, not parts a user can name. A bridge can still be added later.
- **The `tracing` crate.** Spans and structured fields are more than M29 needs, and it is a larger dependency.
- **Catching the panic only where winit's loop returns,** and letting winit carry it out. This needs no change to the handler, but on Windows a panic in `new_events` or `about_to_wait` can hang the program (B0024), and on macOS it relies on winit's own catch before Objective-C.
- **Catching the panic round each call into the application's code** and keeping the window open. The window would stay open, but its state may be half changed, and there are dozens of such calls. A program that panicked is ended, as the overview says.
- **Saving recovery copies inside the panic hook.** The hook runs before unwinding, while the code that panicked may still hold borrows. Saving there would often panic again, which aborts.
