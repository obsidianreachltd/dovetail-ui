# M36 report — Callbacks that end with their component

| Field | Value |
|---|---|
| ID | M36 |
| Finished on | 2026-12-09 |
| Commit or tag | `623474a` |
| Plan | [M36 plan](../plans/M36-callbacks-end-with-component.md) |

## Summary

Every callback, timer and task now has an owner, the component that made it. Removing that component ends its timers and tasks without calling them back ([D0046](../../decisions/D0046-callbacks-belong-to-a-component.md)). A late `update` or `set` on state that has gone logs a warning and is dropped, so an application can no longer panic the way [B0023](../../bugs/B0023-guide-chapter-9-panics-on-close.md) did. The guide uses `update` again. All five criteria are met, and CI passed on Windows, Linux and macOS.

## What was delivered

- **[D0046](../../decisions/D0046-callbacks-belong-to-a-component.md),** accepted on 2026-12-09: timers and tasks belong to a component, and a late change to state that has gone is logged.
- **`dovetail-core`, owners:** `owner()` and `with_owner(owner, ..)`, exported from the root and the facade. The owner is set while a component builds and while a callback or handler runs, and put back after a panic.
- **`dovetail-core`, callbacks and handlers:** `Callback`, `KeyHandler`, `PointerHandler` and `DropHandler` keep the owner they were made under and run as it. They are still one pointer each. `Callback::owner()` gives it.
- **`dovetail-core`, timers and tasks:** each keeps the owner it started under. Removing the component drops their callbacks without calling them, and marks its tasks cancelled, so `cx.check()` stops their work. Timers and tasks with no owner run as before.
- **`dovetail-core`, late changes:** `update` and `set` are `#[track_caller]`. On state that has gone they log `warning!("state", ..)` with the caller's file and line, and do nothing. `try_update` is unchanged, and reading state that has gone still panics.
- **Framework work that must go on:** `Settings`' write and the shared image decoding start with no owner. A `Document` and `Printing` keep the owner from when they were made, so a save or a print started from a question or dialog that then closes still finishes. An image that went while its picture decoded is not told.
- **`dovetail-commands`:** each command runs as the component that defined it, not as the menu or palette that ran it.
- **Documentation:** `Task::after`, `spawn_task`, `Task::is_running`, `update`, `set` and `Dock` say who owns what, with examples that run as doctests. The architecture overview has an "Owners" section, the glossary has "Owner", and `AGENTS.md` has a line for framework code.
- **The guide:** chapters 8 to 10's `check_spacing` uses `update` again, chapter 8 explains that later callbacks end with their component and when `try_update` is still needed, and the samples were copied again.
- **Tests:** `dovetail-core/tests/owners.rs` (8), `dovetail-testing/tests/late_callbacks.rs` (8), unit tests in `reactive.rs` (3) and `task.rs` (1), one each for `Settings`, commands, printing, and two each for documents and images, and a real-window test in `dovetail-testing/tests/windows.rs`.
- **CI, for a while:** the step "Guide late callbacks (M36)" ran chapters 8, 9 and 10's self-tests 20 times each on all three systems. Once it had passed, it was taken out at the user's request, and the window self-test job's time limit went back to 30 minutes. The guide self-test step still runs each chapter once.

## Results

| # | Criterion | Result | Evidence |
|---|---|---|---|
| 1 | A component's `Task::after` timer never runs after it is removed | Met | `a_timer_never_runs_after_its_component_is_removed` and `a_timer_started_by_a_timer_ends_with_the_same_component` in `late_callbacks.rs`; `removing_a_component_ends_only_its_own_timers_and_tasks` in `task.rs`. Each fails with the call in `dispose` taken out |
| 2 | A task's progress and end never run after its component is removed, and its work is cancelled | Met | `a_task_never_calls_back_after_its_component_is_removed` in `late_callbacks.rs`: no callback comes, and the work sees `cx.check()` fail and stops |
| 3 | Timers and tasks started outside any component still run | Met | `a_timer_started_outside_any_component_runs_as_before`, `a_task_started_outside_any_component_runs_to_its_end` and `a_timer_with_no_owner_runs_after_the_component_is_removed` in `late_callbacks.rs` |
| 4 | Chapters 8 to 10 use `update` again, and pass 20 self-test runs in a row on each system | Met | They use `update`. The CI step "Guide late callbacks (M36)" passed 20 runs of each on Windows, Linux and macOS on 2026-12-09, at `623474a`. By hand on Windows, chapter 8 once failed 1 of 20 at its plant drag, which no timer or task reaches ([B0026](../../bugs/B0026-guide-chapter-8-drag-step-flaky.md)), then passed 20 of 20 |
| 5 | Tests cover each case with `TestUi` and `TestWindows` | Met | `TestUi`: the 8 tests in `late_callbacks.rs`. `TestWindows`: `a_window_that_closes_while_a_timer_waits_is_not_called_back`, which closes a real window while its timer waits and its task runs, and fails without the fix |

## Changes from the plan

- **The owner is kept behind the callback's pointer** (step 2), not beside it as D0046's consequences say, so `Callback` is no bigger. The first try made it 16 bytes bigger, and clippy's `result_large_err` failed on the desktop's `DragState`. D0046 is Accepted, so it was not edited, and the plan records the difference.
- **The UI thread is not woken** when a component's timers end (step 3). The removal already happens on the UI thread, and a wake that finds nothing due does no harm.
- **Element handlers and commands were added** (step 5). Key, pointer and drop handlers had no owner, so a timer from a long press or a canvas drag did not end with its component. Commands ran as whatever ran them, such as a menu that then closes.
- **`Settings`, `Document`, image decoding and `Printing` were changed** (step 5) so that their work is not lost when the component that started it goes. Each has a test that fails without the change.
- **A bug was found and recorded** (step 7): chapter 8's drag step timed out once in 40 runs, [B0026](../../bugs/B0026-guide-chapter-8-drag-step-flaky.md).
- **The new window test looked at every warning at first,** and failed on macOS in CI on a slow frame an earlier test had logged. It now looks only for warnings with the part `state`.
- **The CI step of 20 runs was taken out** once it had passed on all three systems, at the user's request. The plan had it as a lasting step.

## Known issues

- [B0026](../../bugs/B0026-guide-chapter-8-drag-step-flaky.md): the guide's chapter 8 self-test sometimes times out waiting for a dragged plant to move. Once in 40 runs on Windows, and not in CI's 60 runs on each system.

## Measurements

| What | Platform | Result |
|---|---|---|
| Size of a `Callback` and the element handlers | All | One pointer each, as before |
| Chapter 8 self-test, one run | Windows | About 2.6 s |
| Chapter 10 self-test, one run | Windows | About 2.8 s |
| Chapters 8, 9 and 10, 20 runs each, by hand | Windows | 19, 20 and 20 passed; chapter 8 then 20 of 20 |
| Chapters 8, 9 and 10, 20 runs each, in CI | Windows, Linux, macOS | All passed |
| Real-window test, closing while a timer waits | Windows | Passes in about 2 s |

## Follow-up

- **[B0026](../../bugs/B0026-guide-chapter-8-drag-step-flaky.md):** find why chapter 8's drag step sometimes does not move the plant.
- **Closures inside `dovetail-data`,** such as a property grid's setters, run as the data view's own components, not the application's. None starts a timer or task today. If one ever does, it ends with the view's row.
- **Skipping a callback whose owner has gone,** D0046's rejected alternative, for callbacks the system holds, such as a notification clicked after its component has gone. Today a change it makes is logged and dropped.
