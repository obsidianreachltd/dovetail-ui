# M36 — Callbacks that end with their component

| Field | Value |
|---|---|
| ID | M36 |
| Status | In progress |
| Depends on | M29 |
| Plan | [M36 plan](../plans/M36-callbacks-end-with-component.md) |
| Report | [M36 report](../reports/M36-callbacks-end-with-component.md) |

## Summary

A timer from `Task::after`, and a task's progress and end from `spawn_task`, stop when the component that started them is removed. A late callback can no longer change state that has gone, so an application cannot panic this way.

## Why it matters

- **A panic for every application:** a callback can run after its component has gone, for example when a window closes while a timer waits. If it changes that component's state with `update` or `set`, the application panics, and [M29](M29-diagnostics.md) then ends it. [B0023](../../bugs/B0023-guide-chapter-9-panics-on-close.md) was this bug in the guide's chapters 8 to 10, where the spacing check's timer failed about one run in four.
- **The fix is left to each application:** the guide now uses `try_update` in each late callback, and explains why. Every application must remember to do the same, and nothing tells it when it forgets.
- **The first release:** applications that copy the guide, or write timers of their own, should be safe by default.

## What it includes

- **Callbacks owned by a component:** a timer or a task started while a component builds, or from its event handlers, belongs to that component. When the component is removed, its timers are cancelled and its tasks' callbacks are dropped. A task's work on another thread is cancelled too, so `cx.check()` stops it.
- **Callbacks with no component,** such as those started at the top level, keep working as they do today.
- **A clear message** for a change to state that has gone, from code the framework cannot tie to a component: a logged warning with the part `state`, or a panic whose message names the cause, as the plan decides.
- **The guide:** chapters 8 to 10 go back to `update`, and chapter 8's note on `try_update` says when it is still needed.
- **Tests:** a timer and a task whose component is removed before they finish, with `TestUi`'s clock, and a self-test that closes a window while a timer waits.
- **Documentation:** `Task::after` and `spawn_task` say who owns their callbacks, with examples.

## What it leaves out

- Async functions or a runtime of their own: tasks stay as they are.
- Timers that are meant to outlive their component, beyond starting them outside any component.
- Other kinds of callbacks held by the system, such as a tray icon's or a menu's, unless the plan finds the same bug in them.

## Done when

1. A `Task::after` timer started by a component never runs after the component is removed.
2. A task's progress and end callbacks never run after their component is removed, and its work is cancelled.
3. Timers and tasks started outside any component still run as before.
4. The guide's chapters 8 to 10 use `update` again, and their self-tests pass 20 runs in a row on each system.
5. Tests cover each case with `TestUi` and `TestWindows`.
