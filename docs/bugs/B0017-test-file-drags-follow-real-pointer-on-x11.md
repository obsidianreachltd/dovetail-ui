# B0017 — Files dragged over a window in a test follow the real pointer on X11

| Field | Value |
|---|---|
| ID | B0017 |
| Status | Fixed |
| Severity | Medium |
| Milestone | M21 |
| Found on | 2026-12-02 |
| Platform | Linux |

## Summary

On X11, files dragged over a window with `TestWindows::drag_files_over` moved to wherever the real pointer was, about 16 milliseconds later. The page they were dragged over lost them, and with them its description for assistive tools. The files self-test timed out in CI on Linux.

## Steps to reproduce

1. On Linux with X11, run `cargo run -p example-files -- --self-test`, with the pointer outside the window (as under `xvfb-run`).

## Expected

The page says the files are over it until they are dropped or leave, and the self-test goes on.

## Actual

```text
thread 'main' panicked at examples/files/src/self_test.rs:31:5:
timed out after 10s waiting for assistive tools are told the files are over the page.
The windows have received:
  "Untitled - Files": 2 redraw requests, 2 frames shown, 0 skipped, hidden Some(false), focused Some(false), at Some((0.0, 0.0)), size Some((640.0, 480.0)), Some(Normal)
```

## Notes

- X11 does not say where files dragged from another program are, so while files are over a window the desktop reads the pointer every 16 milliseconds (`poll_files_pointer`, D0032). It did this for files dragged in a test too, which come through the window, not the system.
- Windows and macOS say where the files are, so they do not read the pointer, and tests there did not find it. M21's checks by hand used real drags, where reading the pointer is right.
- This was the first CI run of the files self-test on Linux. The same run found that the self-test named its folder `/var/...` on macOS while the second copy named it `/private/var/...`. That was a fault in the test only, fixed in the self-test.

## Fix

`poll_files_pointer` in `dovetail-desktop/src/app/system_drop.rs` does nothing in tests, which take no drops from the system. The files self-test covers it in CI on Linux, where it passed with the change on commit `da79344` (2026-12-02).
