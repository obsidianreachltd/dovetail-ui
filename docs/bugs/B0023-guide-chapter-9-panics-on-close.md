# B0023 — The guide's chapter 9 self-test can panic as its windows close

| Field | Value |
|---|---|
| ID | B0023 |
| Status | Open |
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

## Fix

Empty until fixed.
