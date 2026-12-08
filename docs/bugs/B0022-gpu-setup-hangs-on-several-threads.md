# B0022 — Setting up the GPU on several threads at once can hang with NVIDIA's Vulkan driver

| Field | Value |
|---|---|
| ID | B0022 |
| Status | Fixed |
| Severity | Medium |
| Milestone | M35 |
| Found on | 2026-12-07 |
| Platform | Windows |

## Summary

When several threads each make a `Gpu` and a `Painter` at the same time, the process sometimes stops: no thread finishes, and one CPU core stays busy. It was found running the painter's GPU tests, which run on several threads.

## Steps to reproduce

1. On Windows, with an NVIDIA GPU on Vulkan (wgpu's first choice there).
2. Make a `Gpu::headless()` and a `Painter::new` on each of 14 threads at once, as a test did, and join them.
3. Repeat 20 times.

## Expected

Every run finishes in about a second.

## Actual

Some runs never finish. Measured on 2026-12-07, on an NVIDIA TITAN RTX with driver 616.56:

| What each thread made | Code | Runs that hung |
|---|---|---|
| A `Gpu` only | M35 step 3 | 3 of 20 |
| A `Gpu` and a `Painter` | the last commit, `7600a33` | 5 of 20 |
| A `Gpu` and a `Painter` | M35 step 3, with the larger shader | 8 of 20 |

The painter's 13 GPU tests, run on several threads, hung in about 1 run in 5 with M35's shader, and 0 in 30 with the last commit's. On one thread they always passed. With `WGPU_BACKEND=dx12` they passed 15 of 15.

## Notes

- Making a device alone can hang, so the cause is in the driver or the Vulkan loader, not in Dovetail's shader. A larger shader takes longer to compile, so threads overlap for longer and it hangs more often.
- Applications make one `Gpu` on one thread, so they are not expected to meet it. Tests that run on several threads are.
- CI runs these tests on several threads on Windows and macOS, and on one thread on Linux.

## Fix

Fixed on 2026-12-07, in M35 step 3, not yet committed. `dovetail-render` holds one lock while it makes a GPU instance and device (`Gpu::with_window`, `Gpu::headless`, `Gpu::recover`), and while a `Painter` makes its pipelines, so only one thread does it at a time. Applications make one GPU, so they do not wait. `tests/gpu_setup.rs` makes a GPU and a painter on 14 threads at once. With the lock, it passed 25 runs of 25, and so did the painter's GPU tests.
