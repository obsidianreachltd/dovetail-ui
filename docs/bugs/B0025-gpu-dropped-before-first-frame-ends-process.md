# B0025 — Dropping a window's GPU before its first frame can end the process on Windows

| Field | Value |
|---|---|
| ID | B0025 |
| Status | Open |
| Severity | Low |
| Milestone | M29 |
| Found on | 2026-12-09 |
| Platform | Windows |

## Summary

When winit's event loop has ended and a window's surface was never drawn, dropping the `Gpu` and its `WindowSurface` ends the process at once, with exit code 2173 (`0x87D`). Nothing is printed, and no code after the drop runs.

## Steps to reproduce

1. On Windows, with an NVIDIA TITAN RTX and wgpu's default backends, run `cargo run -p prototype-panic-out-of-winit -- --case quiet --drop`. It opens a window, ends the loop before the window is drawn, and drops the GPU, then the window.
2. It prints `dropping: the GPU` and nothing after it, and ends with exit code 2173.

## Expected

The GPU and the window are dropped, the program prints `dropped: all`, and ends with exit code 0.

## Actual

The process ends during the drop with exit code 2173. It happened in every run.

## Notes

- It does not need a panic: `quiet` ends its loop normally. With a panic in `resumed`, before the first frame, it is the same.
- Once the window has been drawn, the drop is fine.
- With `WGPU_BACKEND` set to `dx12`, `vulkan`, `gl` or `dx12,gl`, the drop is fine. With `vulkan,dx12`, the two backends the default picks, it fails. So it may be in the driver or the Vulkan loader, like the hang NVIDIA's Vulkan driver had when several threads set up the GPU at once (now avoided with a lock).
- Dovetail's desktop draws a window as soon as it opens, so applications are unlikely to meet it. A program that ends before its first frame could.
- D0045's desktop ends the program with `process::exit` after a panic, without dropping the GPU, so it does not meet this either.
