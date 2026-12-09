# M36 — Callbacks that end with their component

| Field | Value |
|---|---|
| ID | M36 |
| Status | Done |
| Depends on | M29 |
| Last updated | 2026-12-09 |

## Summary

Every callback, timer and task has an owner, the component that made it. A timer from `Task::after`, and a task's progress and end from `spawn_task`, stop when that component is removed, so a late callback can no longer change state that has gone. Before, such a callback panicked, and since [M29](M29-diagnostics.md) a panic ends the application.

## Scope

- **In:** callbacks, element handlers, timers and tasks owned by the component that started them; removing it ends them, and cancels a task's work.
- **In:** timers and tasks started outside any component work as before.
- **In:** a late `update` or `set` on state that has gone is logged as a warning, not a panic.
- **In:** framework work that must outlive its starter (`Settings`, documents, image decoding, printing) keeps running.
- **In:** the guide's chapters 8 to 10 use `update` again.
- **Out:** async functions or a runtime of their own.
- **Out:** timers meant to outlive their component, beyond starting them with no owner.
- **Out:** skipping whole callbacks held by the system, such as a tray icon's or a notification's (see Follow-up).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A `Task::after` timer started by a component never runs after the component is removed. | Met | `a_timer_never_runs_after_its_component_is_removed`, `a_timer_started_by_a_timer_ends_with_the_same_component` in `late_callbacks.rs`; `removing_a_component_ends_only_its_own_timers_and_tasks` in `task.rs` |
| 2 | A task's progress and end callbacks never run after their component is removed, and its work is cancelled. | Met | `a_task_never_calls_back_after_its_component_is_removed` in `late_callbacks.rs` |
| 3 | Timers and tasks started outside any component still run as before. | Met | `a_timer_started_outside_any_component_runs_as_before`, `a_task_started_outside_any_component_runs_to_its_end`, `a_timer_with_no_owner_runs_after_the_component_is_removed` |
| 4 | The guide's chapters 8 to 10 use `update` again, and their self-tests pass 20 runs in a row on each system. | Met | CI passed 20 runs of each on Windows, Linux and macOS on 2026-12-09, at `623474a` |
| 5 | Tests cover each case with `TestUi` and `TestWindows`. | Met | `dovetail-testing/tests/late_callbacks.rs`; `a_window_that_closes_while_a_timer_waits_is_not_called_back` in `windows.rs` |

## Decisions

### D0046 — Timers and tasks belong to a component, and a late change to state that has gone is logged (Accepted, 2026-12-09)

- **Decision:** a `Callback` is owned by the component building when it was made, or, outside a build, by the owner of the callback that is running. That is the component whose code wrote the closure. A callback passed down as a property belongs to the parent.
- **Decision:** a timer or task is owned by the component building when it starts, or else the owner of the running callback. Event handlers, a timer's callback and a task's end run as their owner, so work they start has the same owner.
- **Decision:** when the tree removes a component, its timers are cancelled and its tasks marked cancelled, so `cx.check()` stops the work. Both leave the task list, and their callbacks are dropped uncalled. `Task::is_running` is false from then on. The work's thread is not stopped: it ends when it next checks, and its result is dropped.
- **Decision:** a timer or task started with no owner (in a test or `main`) runs as before. `with_owner(owner, || ..)` runs code as another owner, or as none with `None`; `owner()` gives the current one. A framework object that outlives the component using it takes `owner()` when made, or starts its work with no owner.
- **Decision:** `update` and `set` on a signal whose component is gone write `warning!("state", ..)` naming the caller's file and line, and do nothing. `try_update` still returns `StateError::Disposed` and logs nothing. `map` and `get` still panic, having no value to give. `StateError::InUse` still panics.
- **Why:** a timer or task could fire after its component was removed (for example when a window closed), and `update` then panicked and ended the application. The guide worked round it with `try_update`, but every application would have had to remember to.
- **Consequences:** closing a window or panel cancels the work it started. Work that must go on, such as a save, starts with no owner or under its object's owner.
- **Consequences:** moving a docked panel removes its content's components, so their timers and tasks end. Keep state, and start lasting work, outside the panel's content.
- **Consequences:** a change that goes nowhere shows in the log and in `TestUi::logged`, not as a crash. This narrows [D0010](M02-component-and-state-core.md)'s rule for `update` and `set`; D0010 otherwise stands.
- **Consequences:** calling a callback sets and restores a thread-local. The owner is stored behind the callback's own `Rc`, so `Callback` stays one pointer (the record expected one more word; that made `Callback` 16 bytes bigger and failed clippy's `result_large_err`).
- **Rejected:** leaving it to each application with `try_update`: easy to forget, and nothing warns.
- **Rejected:** `use_timer` and `use_task` that own their callbacks: only for code that builds, and most timers start in event handlers.
- **Rejected:** owner from the element an event went to: work started from a timer or a task's end would have no owner.
- **Rejected:** skipping a whole callback whose owner has gone: callbacks are called in many places the framework does not see. Kept as a follow-up.
- **Rejected:** keeping the panic with a better message: ends the application for a change nobody could see.

## Built

- `dovetail-core` `reactive.rs`: thread-local `OWNER`, kept apart from the building component used for subscriptions, so running as an owner does not subscribe reads; `owner()` and `with_owner(owner, f)`, restored by a guard's `Drop` after a panic; `reactive::building` runs the build as its component.
- `dovetail-core` `reactive.rs`: `pub(crate) Owned<F>`, a handler with its owner behind one `Rc`, shared by `Callback`, `KeyHandler`, `PointerHandler` and `DropHandler`. `CursorHandler` has no owner, as it only reads.
- `dovetail-core` `view.rs`: `Callback` keeps its owner and `call` runs as it; `Callback::owner()`.
- `dovetail-core` `task.rs`: each `TASKS` entry keeps its owner; `end_owned_by(id)` ends a component's timers and tasks; `reactive::dispose` calls it last, after state drops. It does not wake the UI thread.
- `dovetail-core` `reactive.rs`: `update` and `set` are `#[track_caller]` and log a late change.
- `dovetail-core`, `dovetail` facade: `owner` and `with_owner` exported at the root, with doctests. `Task::after`, `spawn_task`, `Task::is_running`, `update` and `set` document ownership with doctests.
- `dovetail-core` `kept.rs`: `Settings`' write timer starts with no owner and holds a weak pointer.
- `dovetail-documents`: a `Document` keeps `owner()` from when it was made; its recovery timer and `choose` (Open and Save As dialogs) start as that owner.
- `dovetail-controls` `media.rs`: shared image decoding starts with no owner; each waiting image's callback runs as that image, and `finish` skips an image whose state has gone.
- `dovetail-print`: `Printing` keeps `owner()` from when made; its PDF and `lp` tasks start as it.
- `dovetail-commands`: each command runs as the component that defined it, not the menu or palette that ran it.
- `dovetail-docking`: `Dock`'s documentation says moving a panel ends its content's work.
- Guide chapters 8 to 10: `check_spacing` uses `update` in its later callbacks; chapter 8 says when `try_update` is still needed.
- Docs: "Owners" section in `../architecture/overview.md`; "Owner" in `../glossary.md`; a line in `AGENTS.md`.
- Tests: `dovetail-core/tests/owners.rs` (including `element_handlers_run_as_the_component_that_made_them`); `dovetail-testing/tests/late_callbacks.rs` (8, including `a_late_change_to_state_that_has_gone_is_logged_not_a_panic`); 3 unit tests in `reactive.rs`, 1 in `task.rs`.
- Tests of framework work that goes on: `a_change_from_a_component_that_goes_is_still_written` (`dovetail-core/tests/kept_settings.rs`); `a_recovery_copy_is_written_when_the_editing_panel_goes`, `save_as_from_a_question_that_closes_still_saves` (`dovetail-documents/tests/documents.rs`); `an_image_still_loads_when_the_one_that_started_its_decoding_goes`, `an_image_that_went_while_it_waited_is_not_told` (`dovetail-controls/tests/media.rs`); `a_save_started_from_a_dialog_that_closes_still_ends` (`dovetail-print/tests/print.rs`); `a_command_runs_as_the_component_that_defined_it` (`dovetail-commands/src/commands.rs`).
- Real-window test: `a_window_that_closes_while_a_timer_waits_is_not_called_back` in `dovetail-testing/tests/windows.rs`.

## Left to do

Nothing.

## Notes

- **Removal tests must look only at warnings with the part `state`.** The test log holds the whole program's warnings; an earlier test's slow-frame warning failed CI on macOS.
- **A kept `Task` with a "waiting" flag** can wait forever if its timer is cancelled. `Settings` had this (`pending` stayed set, so no later change was written); check any new `Task` kept in state.
- **Things left owned on purpose:** the tooltip's delay and the palette's long press end with their control (their `try_update` guards stay); an animation's frame timer ends with its `Image`; the installer's task belongs to its window; a Linux file dialog's task belongs to whoever showed it.
- **Callbacks from menus, the tray and notifications** carry owners. A late one, such as a notification clicked after its component has gone, has its change logged and dropped.
- **The CI step of 20 runs** per chapter was removed after it passed. The guide self-test step still runs each chapter once.

## Follow-up

- [#35](https://github.com/obsidianreachltd/dovetail-ui/issues/35): chapter 8's drag step sometimes does not move the plant.
- **Closures inside `dovetail-data`,** such as a property grid's setters, run as the data view's own components. None starts a timer or task today; if one does, it will end with the view's row.
- **Skipping a callback whose owner has gone,** for callbacks the system holds, such as a notification clicked after its component has gone. Today its change is logged and dropped.
