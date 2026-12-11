# M20 — Testing tools

| Field | Value |
|---|---|
| ID | M20 |
| Status | Done |
| Depends on | M07, M15 |
| Last updated | 2026-12-09 |

## Summary

Give application developers a supported way to test their user interface: find elements by role and label, click, type and scroll through the window itself, and check what is shown, with or without a GPU. Tests that find elements by what they are do not break when the layout moves, and input through the window can never type into another program.

## Scope

- **In:** `dovetail-testing`, used from ordinary `cargo test` tests.
- **In:** running a component with no window or GPU, at a chosen size and scale.
- **In:** running in real windows, for painting, the GPU or the system.
- **In:** finding elements by role, label, text and state from the accessibility data, with clear messages for no match or several.
- **In:** input through the window: click, double-click, drag, hover, scroll, text, keys, shortcuts and paste.
- **In:** waiting with a time limit, and a test clock moved by hand.
- **In:** checking text, state, place, the accessibility tree, and pictures against saved ones.
- **In:** moving examples' self-tests onto these tools where it shortens them, and a test in `dovetail new` projects.
- **Out:** recording tests by using the application.
- **Out:** driving other applications or the system's own dialogs.
- **Out:** testing through the system's accessibility interfaces; `tools/access-check/` stays for that.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A test can build a component without a window or GPU, find a button by its label, click it, and check the text that changes, on Windows, Linux and macOS in CI. | Met | `a_click_on_a_button_found_by_its_label_changes_the_text` in `crates/dovetail-testing/tests/testing.rs`; CI on all three. |
| 2 | Finding an element that matches nothing or several gives a message that names what was searched for and what is there. | Met | `a_search_with_no_match_says_what_the_window_has`, `a_search_with_several_matches_lists_them` in `testing.rs`. |
| 3 | A test can type into a text field, press shortcuts and paste, with no key presses sent to the system. | Met | `typing_shortcuts_and_pasting_go_through_the_window` (`testing.rs`); `typing_and_pasting_go_to_the_window` (`tests/windows.rs`, CI on all three). |
| 4 | A test moves the clock forward to finish an animation or a delay without waiting for it. | Met | `moving_the_clock_shows_a_tooltip_without_waiting`; `dovetail-controls/tests/media.rs`; clock tests in `dovetail-core/src/task.rs`. |
| 5 | A painted element can be compared with a saved picture, and the difference saved when it fails. | Met | `crates/dovetail-testing/tests/pictures.rs`, on WARP, Metal, lavapipe and NVIDIA. |
| 6 | A project made by `dovetail new` includes a test that passes. | Met | `crates/dovetail-cli/tests/new_project.rs` runs the project's `cargo test`, CI on all three. |

## Decisions

### D0026 — Real-window tests run from `cargo test`, driving the event loop step by step (Accepted, 2026-11-25)

- **Decision:** real-window tests are a test target with `harness = false`. Its `main` runs on the main thread and drives the one event loop a step at a time with winit's `pump_app_events`.
  - One driver per test target owns the event loop and the GPU; its tests run one after another and share them.
  - Waiting pumps the loop, with a time limit and a message naming what it waited for.
  - Actions that need winit's `ActiveEventLoop` (opening windows, input) are queued and done on the next step.
  - New windows are brought to the front and focused, as a precaution.
  - A failed wait reports what each window received: redraw requests, frames shown and skipped, last hidden and focus events.
  - The runner is in `dovetail-testing`: it catches each test's panic, prints as libtest does, and supports `--ignored` and a name filter. It runs nothing without `--ignored`.
  - A test that leaves a window open fails, and the runner closes it.
  - The desktop's own runner is driven this way, so tests run the framework's window code.
  - Headless tests stay ordinary `#[test]` functions.
- **Why:** winit allows one event loop per process; on macOS it must be on the main thread, and libtest runs tests on other threads; `run_app` forces tests into long machines of steps.
- **Consequences:**
  - window tests run with `cargo test` on all three systems, and read as straight-line code;
  - only the first window pays the GPU set-up;
  - a `harness = false` target has none of libtest's other options;
  - window tests take focus while they run, but input still goes through the window;
  - tests in one target run one at a time; split targets for separate processes.
- **Rejected:**
  - `#[test]` with an event loop on any thread: not allowed on macOS, and still one loop per process.
  - A program per test: each pays GPU set-up and it is outside `cargo test`. Kept as the fallback if pumping stops working.
  - `run_app` with tests as callbacks: long, hard-to-read step machines.

### D0027 — Testing foundations: windowless input in `dovetail-session`, a clock in core, and `dovetail-testing` (Accepted, 2026-11-25)

- **Decision, `dovetail-session`:** a `Session` is one window's component tree with its layout, focus, hover and input state, and no window. Headless tests and the desktop run the same `Session`.
  - Depends on `dovetail-core` and `dovetail-layout` only: no winit, wgpu or AccessKit.
  - Holds the update cycle, settling focus, hover, size and scroll reports, press and release, click to focus, capture, click counting, the wheel, Tab and context menu keys, `dispatch_key`, IME events, scroll bar dragging, drag and drop, caret blink state, the focus ring, and carrying out accessibility requests.
  - Is given, not read from the system: the `Measure`, the caret blink time, whether scroll bars overlay, the size and scale.
  - The desktop keeps winit and event translation, the canvas and painting, IME areas, window titles, and finding the window under the pointer for drags between windows.
  - The accessibility tree is split: the session builds a public windowless description; the desktop only turns it into AccessKit's types. Text runs stay in the desktop, since they need `dovetail-text`.
- **Decision, the clock:**
  - `dovetail_core::now()` gives the UI thread's time; every `Instant::now()` on the UI thread reads it instead.
  - `set_clock` installs another, as `set_clipboard` and `set_file_dialogs` do. None installed means real time.
  - `Task::after` keeps its signature and stays cancellable, but uses no thread: it waits in a list in core, and the desktop wakes at the next due time.
  - A test clock stays still until moved; moving it fires due timers in order.
  - Background tasks (`TaskContext::sleep`) and `SystemTime` keep real time.
- **Decision, `dovetail-testing`:**
  - a dev-dependency, not re-exported by `dovetail-ui`, so test code never ships;
  - no features: headless tests, the test clock and searching;
  - `pictures` adds `dovetail-render` and `dovetail-image`;
  - `windows` adds `dovetail-desktop` for the D0026 runner;
  - Dovetail's own crates use it as a dev-dependency; none may be its dependency.
- **Decision, picture tolerance** (settled in the plan): 2 levels in each channel (`TOLERANCE`), and 5 pixels in each thousand may differ by more (`ODD_PIXELS_PER_THOUSAND`). It passes on WARP, Metal, lavapipe and NVIDIA.
- **Why:** the input logic and accessibility tree were private to the desktop, and time was real, so headless tests skipped real behaviour and waited in real time.
- **Consequences:**
  - headless tests behave as a window does, with no window or GPU;
  - time in tests is exact; examples' self-tests keep real time, so real timing is still tested;
  - new UI-thread code must read `dovetail_core::now()`, which a test enforces;
  - `dovetail-core` still has no dependencies.
- **Rejected:**
  - input logic in `dovetail-layout`: layout would also hold the update cycle, focus and time.
  - making `UiWindow` public: tests would depend on winit.
  - re-exporting `dovetail-testing` from `dovetail-ui`: a dependency loop, and test code could ship.
  - passing the time to every function: `Task::after`, `Selection` and recovery have no session to ask.
  - keeping `Task::after` on a sleeping thread: tests would still wait.

## Built

- `crates/dovetail-session`: `Session`, `Settings`, `Update`, `Request`, `WHEEL_STEP`; `Drag<W>` in `drag.rs` (`Drag<WindowId>` in the desktop, `Drag<()>` in tests); `AccessTree`, `AccessNode`, `TextField` in `access.rs`; `Session::access_tree`.
- Tests: `crates/dovetail-session/tests/session.rs` (click, Tab and Enter, release elsewhere, tree with no window), `cursor.rs`, `scroll_bars.rs`.
- `crates/dovetail-core/src/clock.rs`: `Clock`, `now()`, `set_clock`, `TestClock` with `advance`. `task.rs`: `next_timer`, `timers_waiting`, and clock tests.
- `crates/dovetail-desktop/src/access.rs` only converts `AccessTree` to AccessKit and sends changes.
- `crates/dovetail-desktop/src/app/pumped.rs`: `Pumped` drives the desktop's runner with `pump_app_events`; `with(work)` queues work on a `Context`. In pumped mode, closing the last window does not end the loop, the clipboard is in memory, and there are no native menus or file dialogs.
- `WindowStats` in `app.rs`; `Context::window_stats`, `ui_session`, `focus_window`.
- `Painter::use_built_in_font` in `dovetail-render`, so pictures measure as `FixedPitch`.
- `crates/dovetail-testing`:
  - `lib.rs`: `TestUi::new`, `TestUi::with(view, Options { size, title, measure, settings })`, `resize`; searches `role`, `label`, `text`, with `toggled` and `disabled`; `find`, `try_find`, `find_all`, `find_within`, `has`, `focused`, `Found`, `FindError`; input `click`, `click_at`, `double_click`, `right_click`, `hover`, `move_to`, `leave`, `press_at`, `release`, `drag`, `dragging`, `drag_end`, `scroll`, `focus`, `press`, `key`, `type_text`, `shortcut`, `command()`, `paste`, `clipboard`; time `advance`, `run_tasks`, `wait_until`, `PATIENCE` (10 s); `describe`.
  - `find.rs`: searching over an accessibility tree, shared by `TestUi` and `TestWindows`.
  - `pictures.rs` (feature `pictures`): `picture`, `window_picture`, `assert_picture`, `assert_picture_within`, `assert_window_picture`, `TOLERANCE`, `ODD_PIXELS_PER_THOUSAND`. Saved pictures in `tests/pictures/{name}.png`; failures write the actual and a difference picture to `target/dovetail-pictures/`; `DOVETAIL_UPDATE_PICTURES=1` saves instead.
  - `windows.rs` (feature `windows`): `TestWindows`, `run_window_tests`.
- `click`, `double_click` and `right_click` fail the test when the click would miss the element, in `TestUi` and `TestWindows` ([#46](https://github.com/obsidianreachltd/dovetail-ui/issues/46)).
- Tests: `crates/dovetail-testing/tests/testing.rs`, `clicks.rs`, `pictures.rs` (ignored, need a GPU), `windows.rs` (`harness = false`, `--ignored`), `ui_clock.rs` (scans UI-thread code for `Instant::now()`; allowed places carry a `// real time:` comment).
- `dovetail-controls` tests on `TestUi`: `controls.rs`, `media.rs` (animation by clock), the tooltip test in `everyday.rs`, and later files.
- Examples on `TestWindows` include `counter` and `form` (others added by later milestones).
- `dovetail new` writes a `#[cfg(test)]` module in `src/main.rs` and adds `dovetail-testing` as a dev-dependency by path; `crates/dovetail-cli/tests/new_project.rs` runs it.
- CI: the window job runs picture tests with the GPU tests (one at a time on Linux) and the window tests, on all three systems; both block.
- Guide: [testing](../architecture/testing.md).
- Prototype: `prototypes/window-tests` (`cargo test -p prototype-window-tests --test pumped -- --ignored`).

## Left to do

Nothing.

## Notes

- **The `dovetail new` test is in `src/main.rs`:** a test in `tests/` cannot reach a binary's components.
- **Picture tolerance:** WARP put one edge pixel of 1224 further off than 2 levels; a changed digit gives 71 different pixels of 1224, where 6 may. A failure reports the largest difference.
- **macOS window tests:** one prototype run had every window opened after the last one closed never draw. It has not come back and the cause is unknown. Bringing windows to the front is the precaution; the per-window stats are there to trace it if it returns.
- **Timings (Windows, debug):** first window to first frame, with GPU set-up, about 1 s (615 to 948 ms on macOS CI); each later window open, draw and close about 105 ms; a resize drawn in 13 ms.
- **`Context::pointer_leave`** does what a real pointer leaving does, so it also ends a scroll bar's highlight.
- **The session gives a text field's text as its value;** the desktop used to add it.
- **A test clock can hide timing bugs;** the examples' self-tests keep real time for that.

## Follow-up

- Move the remaining low-level tests in `dovetail-data`, `dovetail-commands`, `everyday.rs` and `text_field.rs` onto `TestUi` where it makes them shorter.
- Move the self-tests of `window`, `text-field`, `controls`, `themes`, `commands`, `data`, `images`, `gpu-canvas`, `docking` and `documents` onto `TestWindows`, one at a time, adding what each needs: input methods, reading pixels, scroll bars and stepped wheels, window places, drags between windows, file dialogs, resizing, minimising and device loss.
- [#31](https://github.com/obsidianreachltd/dovetail-ui/issues/31): the controls self-test's tooltip step times out now and then.
