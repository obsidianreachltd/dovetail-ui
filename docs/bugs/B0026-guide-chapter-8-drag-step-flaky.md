# B0026 — The guide's chapter 8 self-test sometimes times out waiting for a dragged plant to move

| Field | Value |
|---|---|
| ID | B0026 |
| Status | Open |
| Severity | Low |
| Milestone | M36 |
| Found on | 2026-12-09 |
| Platform | Windows |

## Summary

Chapter 8's self-test drags Basil across the plan, then waits for the plant's place to read 300 by 200. Once in 40 runs it timed out, as if the drag had not moved the plant.

## Steps to reproduce

1. On Windows, build with `cargo build -p example-guide --bins`.
2. Run `target/debug/chapter-08.exe --self-test` 20 times in a row.

## Expected

Every run passes.

## Actual

One run in 40 failed:

```text
thread 'main' panicked at examples\guide\src\bin\chapter-08.rs:1686:11:
timed out after 10s waiting for Basil has moved.
The windows have received:
  "Untitled* - Garden Planner": 33 redraw requests, 33 frames shown, 0 skipped, hidden None, focused Some(false), at Some(Point { x: 234.0, y: 234.0 }), size Some(Size { width: 1100.0, height: 600.0 }), Some(Normal)
```

## Notes

- Found while running step 7 of [M36](../milestones/plans/M36-callbacks-end-with-component.md): chapter 8 failed 1 of 20 runs, then passed 20 of 20. Chapters 9 and 10, which have the same step, passed 20 of 20.
- `TestWindows::drag` sends the press, four moves and the release in one turn of the loop, through the window. No timer or task is involved, so M36's change, which ends a component's timers and tasks when it goes, should not reach it.
- The window was not focused when it failed. Something else on the machine may have taken the front, or the real pointer may have moved over the window, as in [B0017](B0017-test-file-drags-follow-real-pointer-on-x11.md) on X11. This is not known yet.
- The steps before it, clicking a plant and clicking the bed, passed in that run.

## Fix
