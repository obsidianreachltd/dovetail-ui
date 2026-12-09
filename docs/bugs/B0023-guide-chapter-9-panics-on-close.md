# B0023 — The guide's chapter 9 self-test can panic as its windows close

| Field | Value |
|---|---|
| ID | B0023 |
| Status | Fixed |
| Severity | Medium |
| Milestone | M35 |
| Found on | 2026-12-08 |
| Platform | Windows |

## Summary

Once, the guide's chapter 9 self-test panicked after its last check passed, while it closed its windows. A signal was changed after the component that owned it had been removed.

## Steps to reproduce

1. On Windows, build the examples with `cargo build --workspace --bins`.
2. Run `chapter-09 --self-test` while the machine is busy. When it was seen, a second build and test run was going at the same time.
3. Repeat. It happened in 1 run of 9.

## Expected

The self-test closes its windows and ends with exit code 0, as it did in the other 8 runs.

## Actual

Every check passed, then:

```text
PASS  the planner's words come from its messages, in German

thread 'main' panicked at crates\dovetail-core\src\reactive.rs:443:27:
this state belonged to a component that has been removed
```

The exit code was 101.

## Notes

- The panic comes from `Signal::update`, which panics when its state's component has gone. The last lines of the test click OK on the spacing check's answer, then close the German window and the main one.
- Suspected cause: something that finishes later, such as a background task, a timer or a delayed save, changes a signal of a component in a window that has just closed. A busy machine makes it finish later, so it happens more often then.
- If so, an application can meet it too, so it is more than a test problem. A change made after the component has gone could be dropped, or use `Signal::try_update`.
- Not caused by M35's changes, as far as is known: those change only looks. It was found while running step 9's checks.
- **Cause found on 2026-12-09** (M29 step 7), with a backtrace from chapter 10's self-test, which failed the same way in 2 of 8 runs. Chapter 9 also failed once in 10 runs during step 5. The spacing check, `check_spacing`, starts a `Task::after` timer of 300 ms that calls `p.check.update(..)` to show the progress box. When the self-test closes the window before the timer fires, the timer finds the state gone and `update` panics. The backtrace runs from `run_task_messages` in the desktop's `new_events` to the callback at `chapter-10.rs:733`.
- Chapter 9 failed the same way in M29's step 8, in 1 of 4 runs, and its backtrace showed the same timer in `chapter_09::check_spacing`.
- The same code is in chapter 9, and the guide teaches it in [chapter 8](../guide/08-canvas.md), so applications that copy it can panic too.
- Two ways to fix it, to be chosen: the sample uses `try_update` and drops a change whose component has gone; or the framework ends a component's timers when it is removed, such as with a `use_timer`, so callbacks never outlive their state.
- **The framework fix, [M36](../milestones/overviews/M36-callbacks-end-with-component.md), 2026-12-09:** a component's timers and task callbacks now end when it is removed ([D0046](../decisions/D0046-callbacks-belong-to-a-component.md)), and a late `update` logs a warning rather than panicking. The guide's `check_spacing` uses `update` again in chapters 8 to 10.

## Fix

The guide's spacing check no longer changes its state with `update` from a callback that can come after the window has closed. In chapters 8, 9 and 10, `check_spacing` uses `try_update` in all three of its later callbacks: the timer that shows the progress box, the task's progress, and the task's end. A change whose state has gone is dropped. The task's two callbacks could fail the same way if the window closed while the check ran.

Chapter 8 of the guide now says why, under its list of what the check does, so applications that copy it do not meet the panic. The samples were copied again.

Checked on 2026-12-09 on Windows: chapters 8, 9 and 10's self-tests each passed 12 runs in a row. Before the fix, chapter 10 failed 2 of 8 runs and chapter 9 1 of 5. The commit is not made yet.

The framework could also end a component's timers and task callbacks when the component is removed, so no application meets this. That is a larger change, now [M36](../milestones/overviews/M36-callbacks-end-with-component.md).
