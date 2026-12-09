# A panic out of winit's event loop: prototype report

This report answers the open question in step 1 of the [M29 plan](../milestones/plans/M29-diagnostics.md): when the application's code panics on the UI thread, can the desktop catch it, save the user's work and write a report, on every system? [D0045](../decisions/D0045-log-and-panic-reports.md) proposes an answer, and is accepted once this report's results from every system are in.

The code is in `prototypes/panic-out-of-winit`. It is throw-away code, but it stays in the repository so these results can be checked again. It has no `unsafe` and no Dovetail code beyond `dovetail-render`, which draws the window so that it is shown on Wayland.

Run it without a person:

```sh
cargo run -p prototype-panic-out-of-winit -- --check
```

Or one case at a time, including the two that need a person:

```sh
cargo run -p prototype-panic-out-of-winit -- --case key --guarded
cargo run -p prototype-panic-out-of-winit -- --case click
```

## The question

- **winit runs the application's code inside its event loop.** On macOS that code is called from Objective-C, and on Windows from the system's window procedure. A panic must not unwind through either.
- **Dovetail's reactive state is in thread-locals and `RefCell`s.** A panic happens while some are borrowed. After it, the rescues must be able to read them.
- **Dovetail runs code in several kinds of callback:** window events, user events from other threads, and timers, task results and the root's rebuilds in `new_events` and `about_to_wait`. A panic in any of them must be caught.

## The design tried

- **Seven cases,** each panicking in one kind of callback while a thread-local `RefCell` is borrowed:
  - `resumed`, while the application starts;
  - `redraw`, in the second `RedrawRequested`, after the window is drawn;
  - `resize`, in `Resized`, after the program asks for a new size;
  - `timer`, in `new_events`, once a 300 ms `WaitUntil` is due;
  - `user`, in `user_event`, sent from another thread;
  - `key` and `click`, for a person to try.
- **A panic hook,** as D0045's, keeps the message, where it happened, the thread and a backtrace, and calls the hook that was there before.
- **Two ways to catch the panic:**
  - **round `run_app` only,** relying on winit to carry the panic out of its loop, as D0045 first proposed;
  - **guarded (`--guarded`):** a wrapper handler runs each method inside `catch_unwind`. On a panic it keeps it, calls `exit()` and runs nothing more. The panic is dealt with once `run_app` returns.
- **After the catch,** the program checks that the hook ran first and saw a backtrace, that the `RefCell` is free, that the application's state and window can still be read, and that a file can be written. It prints a `caught:` line and ends with `process::exit(101)`.
- **With `--drop`,** it drops the GPU, the window and the rest one at a time instead, saying which, to see whether dropping is safe after a panic.
- **`--check`** runs each automatic case in a copy of the program three ways: guarded (which must pass), round `run_app` only, and guarded with `--drop`, with `quiet` too, a case that ends its loop with no panic before the window is drawn.

## Results

### Windows

Run on 2026-12-09 on Windows 11 with an NVIDIA TITAN RTX, three times:

| Case | Guarded | Round `run_app` only | Guarded, then dropped |
|---|---|---|---|
| `resumed` | Caught, 3 of 3 | Caught, 3 of 3 | Ends with exit code 2173 while the GPU is dropped |
| `redraw` | Caught, 3 of 3 | Caught, 3 of 3 | Dropped |
| `resize` | Caught, 3 of 3 | Caught, 3 of 3 | Dropped |
| `timer` | Caught, 3 of 3 | Caught 1 of 3; the others still waiting after 10 s | Dropped |
| `user` | Caught, 3 of 3 | Caught, 3 of 3 | Dropped |
| `quiet` (no panic) | — | — | Ends with exit code 2173 while the GPU is dropped |

In every caught case the hook ran first, on the main thread, with a backtrace of 111 to 134 lines. The `RefCell` was free and still held what was pushed before the panic, the window's size could be read, and a file was written. A caught panic ended the program 1 to 2 seconds after it started, most of which is setting up the GPU.

### Linux and macOS

CI's "Panic prototype (M29)" step passed on Linux under `xvfb-run` (X11) and on macOS, on commit `2f040ab` on 2026-12-09. `--check` fails unless every guarded case is caught with the hook first, a backtrace, the `RefCell` free and a file written, so the guarded way works on both. The lines that are not a pass or fail, what winit alone does and what dropping does, are in that run's log and are not yet copied here. Wayland is checked by hand.

### A panic in a timer, on Windows

Relying on winit alone, the `timer` case did not end the program. In earlier runs it ended 12 to 20 seconds late, or never. A trace showed the timer was due on time (0.5 ms late) and the hook ran at once.

winit 0.30.13's Windows loop runs each callback inside its own `catch_unwind` and keeps the panic. But it looks for a kept panic only after it dispatches a window message. `new_events` and `about_to_wait` run round the wait, outside that. With no message waiting, the panic is never looked for, and every later callback is skipped, so the program cannot exit either. It ends only if some message happens to arrive.

Dovetail's desktop runs due timers, task results and the root's rebuilds in exactly those two callbacks. So today a panic in a `Task::after` callback can hang a Dovetail application on Windows. This is [B0024](../bugs/B0024-panic-in-a-timer-hangs-on-windows.md). The guarded way does not depend on winit, and caught the timer case every time.

### Dropping after the loop ends, on Windows

Dropping the `Gpu` and its `WindowSurface` after the loop ends the process with exit code 2173 when the window was never drawn, with or without a panic. Once it has been drawn, the drop is fine. With only one of wgpu's Vulkan and DX12 backends, it is fine. This is [B0025](../bugs/B0025-gpu-dropped-before-first-frame-ends-process.md). Ending with `process::exit` after a panic, without dropping, avoids it.

### Checked by hand

On 2026-12-09, in M29's checks: `--check` passed in a Wayland session on Linux, and `--case key --guarded` and `--case click --guarded` each printed a `caught:` line and ended with exit code 101 on Linux (X11 and Wayland) and macOS. On macOS, the menu bar and the Dock were left as they should be. The cases without `--guarded` were not run, since Dovetail does not rely on them.

## Measurements

- **The backtrace:** capturing and resolving it in the hook took 156 to 168 ms in a debug build and 26 to 40 ms in a release build (49 to 60 lines), on Windows. It is paid once, when the program is ending anyway, so it does not matter. The hook prints its time on the other systems too.
- **From start to `caught:`:** 1 to 2 seconds, most of which is setting up the GPU.

## What decides

- **Whether the guarded way catches every case on Linux and macOS,** as on Windows. It does, on X11, Wayland and macOS.
- **Whether winit alone carries the panic out on Linux and macOS.** It does not change the decision, since the guarded way does not rely on it, but it says whether B0024 is only on Windows.

## Recommendation

Change D0045 before it is accepted, as it now says:

- **Catch the panic in each of the desktop's handler methods,** keep it, end the loop, and deal with it once `run_app` returns. Do not rely on winit to carry it out of the loop.
- **End the program with `process::exit(101)`** after the rescues and the report, without dropping windows or the GPU.
- **Fix B0024 with the same change** in M29's step 6.

CI has shown the guarded cases caught on Linux (X11) and macOS, so D0045 can be accepted. Wayland and the cases for a person are checked by hand in M29's checks, and do not hold the decision back: nothing in the guarded way depends on the system.
