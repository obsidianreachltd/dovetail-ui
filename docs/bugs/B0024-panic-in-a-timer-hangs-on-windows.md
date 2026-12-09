# B0024 — A panic in a timer or a task's result can hang the application on Windows

| Field | Value |
|---|---|
| ID | B0024 |
| Status | Fixed |
| Severity | High |
| Milestone | M29 |
| Found on | 2026-12-09 |
| Platform | Windows |

## Summary

On Windows, a panic in code that the desktop runs from winit's `new_events` or `about_to_wait` does not end the program. The window stops responding, and the program waits until some unrelated window message arrives, or for ever. Timers (`Task::after`), a task's `on_end`, and the root's rebuilds all run there.

## Steps to reproduce

1. Run `cargo run -p prototype-panic-out-of-winit -- --case timer`. It panics in `new_events` once a 300 ms timer is due.
2. Do not move the mouse over its window or press a key.
3. Repeat a few times.

The same happens in a Dovetail application whose `Task::after` callback panics, since the desktop runs due timers in `new_events`.

## Expected

The panic comes out of `run_app` at once, so the program ends, as it does for a panic in a window event.

## Actual

The panic hook runs at once, and then nothing happens. In 2 runs of 3 the program was still waiting after 10 seconds; in others it ended after 12 to 20 seconds.

## Notes

- The cause is in winit 0.30.13's Windows event loop (`platform_impl/windows/event_loop.rs`). Each callback runs inside winit's own `catch_unwind`, which keeps the panic. But winit looks for a kept panic only in `dispatch_peeked_messages`, after it dispatches a message. `new_events` and `about_to_wait` run outside that, round the wait. With no message waiting, the panic is never looked for, and later callbacks are skipped, so the program cannot exit either.
- A panic in a window event or a user event is found at once, since those come from dispatched messages.
- Linux and macOS are being checked by the prototype's CI step (M29 step 1).

## Fix

The desktop no longer relies on winit to carry a panic out of its loop, as [D0045](../decisions/D0045-log-and-panic-reports.md) decided. M29's step 6 added `app/caught.rs` to `dovetail-desktop`:

1. winit calls `Caught`, which runs each of the `Runner`'s methods inside `catch_unwind`. No unwinding reaches winit.
2. A panic is kept, and the loop is told to exit. After that, no more of the application's code runs, and each call only asks the loop to exit again.
3. Once `run_app` returns, the rescues run, the report is written, and the process ends with code 101.

The end uses `TerminateProcess` on Windows and `_exit` on Unix, not `std::process::exit`. On Windows, `exit` ran the main thread's thread-local destructors, and one of them panicked while dropping, so the process aborted with `0xC0000409` instead of 101.

Checked on 2026-12-09 on Windows: the documents example's self-test starts a copy that edits a board and panics in a `Task::after` callback, which runs from `new_events`. The copy ends with code 101, its report is written, and the next copy recovers its work. The self-test runs in CI on Windows, Linux and macOS. The commit is not made yet.
