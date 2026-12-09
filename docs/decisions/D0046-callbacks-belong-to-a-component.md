# D0046 — Timers and tasks belong to a component, and a late change to state that has gone is logged

| Field | Value |
|---|---|
| ID | D0046 |
| Status | Proposed |
| Date | 2026-12-09 |

## Context

A timer from `Task::after`, and a task's progress and end from `spawn_task`, run later, on the UI thread. By then the component that started them may have been removed, and its state with it. A callback that then changes that state with `update` or `set` panics, and since [M29](../milestones/overviews/M29-diagnostics.md) a panic ends the application. [B0023](../bugs/B0023-guide-chapter-9-panics-on-close.md) was this bug in the guide. The guide now uses `try_update`, but every application would have to remember to do the same.

Today the framework does not know which component a timer or a task is for. Event handlers run outside any build, so "the component that is building" is not enough. [D0010](D0010-copy-arena-handles.md) says a handle used after its component is removed "gives a clear error (`Disposed`), or a panic with a clear message". It does not say which `update` does.

[M36](../milestones/overviews/M36-callbacks-end-with-component.md) asks for both questions to be decided.

## Decision

Each timer and task has an **owner**: the component it was started for. When the owner is removed, its timers and tasks end at once, and their callbacks never run. A change to state that has gone, from code the framework cannot tie to a component, is **logged as a warning and dropped**, not a panic.

- **Who owns a callback:** a `Callback` remembers the component that was building when it was made, or, outside a build, the owner of the callback that was running. That is the component whose `ui!` or code wrote the closure, so it is the one whose state the closure uses.
- **Who owns a timer or a task:** the component that is building when it starts, or else the owner of the callback that is running. Event handlers, a timer's callback and a task's end all run as their owner, so a timer started from a click, or a second task started from a task's end, has the same owner as the code that started it.
- **What ends with the owner:** when the tree removes a component, its timers are cancelled and its tasks are marked cancelled, so `cx.check()` stops the work. Both are taken out of the task list, and their callbacks are dropped, not called. `Task::is_running` is false from then on. The work's thread is not stopped: it ends when it next checks, and what it gives is dropped.
- **No owner:** a timer or task started outside any component, as in a test or in `main`, runs as it does today. `with_owner(owner, || ..)` runs code as another owner, or as none with `None`, and `owner()` gives the owner now. A framework object that outlives the component using it, such as `Settings` or an image cache, takes `owner()` when it is made and starts its timers under that.
- **A late change to state that has gone:** `update` and `set` on a signal whose component has been removed write a warning with the part `state`, naming the file and line of the call, and do nothing. `try_update` still returns `StateError::Disposed` and logs nothing. Reads (`map`, `get`) still panic, as they have no value to give. `StateError::InUse` still panics, as it is a mistake in the code that would otherwise lose a change.

## Consequences

- An application's timers and tasks are safe by default. Code copied from the guide cannot panic as its window closes.
- Closing a window or a panel cancels the work it started. Work that must go on, such as saving, is started with no owner, or by an object that keeps its creator's owner. The documentation of `Task::after` and `spawn_task` says so, with an example.
- A docked panel's content is built again when the panel moves. If that removes its components, the timers and tasks they started end too. M36's audit checks this.
- Every `Callback` holds one more word, and calling one sets and restores a thread-local. Both cost little.
- A change that goes nowhere is no longer a crash. It shows in the log, and in `TestUi::logged`, so tests can still find it.
- D0010's rule on handles that have gone is narrowed for `update` and `set`. D0010 stays Accepted: this decision adds to it.

## Alternatives considered

- **Leave it to each application with `try_update`:** what the guide does now. Every application must remember it, and nothing tells it when it forgets.
- **A `use_timer` and `use_task` that own their callbacks:** clear, but only for code that builds. Most timers and tasks start in event handlers, which would need a handle kept in state, and the plain `Task::after` would stay unsafe.
- **Owner from the element an event went to:** the tree knows which component made the element. But a timer's callback, or a task's end, that starts more work would have no owner, so the rule would hold only one step deep.
- **Skip a whole callback whose owner has gone:** stronger, as it would cover menus and tray icons too. But a callback passed down as a property belongs to the parent, and callbacks are called in many places the framework does not see. It is left as a follow-up once owners exist.
- **Keep the panic for a late `update`, with a better message:** honest, but it ends the application, and since M29 it loses the run, for a change nobody could see. The warning keeps the bug visible without the crash.
