# M01 — Window and GPU

| Field | Value |
|---|---|
| ID | M01 |
| Status | In progress |
| Depends on | M00 |
| Last updated | 2026-12-09 |

## Summary

Opens windows with winit and draws into them with wgpu on Windows, Linux and macOS. Everything drawn later goes through this layer, so problems with display scale, resizing or the GPU are cheapest to find here.

## Scope

- **In:** an event loop and window wrapper in `dovetail-desktop`.
- **In:** a GPU device, queue and window surfaces in `dovetail-render`, and who owns them.
- **In:** resize, minimise, display scale changes and GPU device loss.
- **In:** drawing only when needed.
- **In:** more than one window.
- **In:** `examples/window`.
- **Out:** layout and painting of components ([M04](M04-layout-and-painting.md)).
- **Out:** text ([M06](M06-text-and-input.md)).
- **Out:** custom render passes ([M09](M09-custom-gpu-canvas.md)).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | `examples/window` opens a window and clears it to a colour with wgpu on Windows, Linux and macOS. | Met | `example-window --self-test` in CI on all three systems |
| 2 | Resizing the window redraws it at the new size with no stretching or crash. | Met | Self-test in CI |
| 3 | Moving the window between displays with different scales gives the correct size in physical pixels. | Partly met | Checked by hand on Linux (X11, Wayland) and macOS, 2026-12-08; Windows not yet |
| 4 | Minimising and restoring the window works without errors. | Met | Self-test in CI |
| 5 | After a simulated GPU device loss, the device and surfaces are recreated and drawing continues. | Met | Self-test in CI; `gpu.rs` ignored test with `device-loss-testing` |
| 6 | Two windows can be open at once, each with its own surface, sharing one GPU device. | Met | Self-test in CI |

## Decisions

### D0008 — Draw only when needed (Accepted, 2026-11-20)

- **Decision:** windows are drawn only on request. The event loop waits (winit `ControlFlow::Wait`).
- **Decision:** a frame is drawn when a window opens, is resized, changes scale, after GPU recovery, and when the application calls `Context::request_redraw`.
- **Decision:** frames use `PresentMode::AutoVsync`. A minimised window (zero size) is not drawn.
- **Why:** desktop applications are idle most of the time.
- **Consequences:** an idle application uses almost no CPU or GPU.
- **Consequences:** every state change must ask for a redraw. Reactive state does this itself ([M02](M02-component-and-state-core.md)).
- **Rejected:** a constant loop: wastes power when nothing changes.

### D0009 — One shared GPU device, with surfaces replaced on device loss (Accepted, 2026-11-20)

- **Decision:** the application has one `Gpu` in `dovetail-render`, shared by every window. Each window has its own `WindowSurface`. The first window chooses the adapter.
- **Decision:** on device loss, replace everything in this order: drop every window surface while the lost GPU still exists; drop the lost GPU; make a new GPU, with a new instance, for the first window, and new surfaces for the others; carry the generation number forward with `Gpu::replacing`.
- **Decision:** surfaces are always dropped before the `Gpu`, in recovery and at shutdown.
- **Why:** resources such as textures and fonts can be shared between windows, and recovery happens in one place.
- **Consequences:** every GPU resource (textures, buffers, pipelines) must be rebuilt when the generation changes, not only the surfaces.
- **Consequences:** a window whose new surface cannot be made is closed.
- **Consequences:** a lost device affects every window at once.
- **Rejected:** reconfiguring old surfaces with the new device (the replaced D0007): on Vulkan the old swapchain stays and closing hangs; on DX12 the first frame panics.
- **Rejected:** leaking old surfaces: a window can have only one swapchain.
- **Rejected:** one device per window: no shared resources and more memory.

### D0053 — On Windows, ask wgpu for Direct3D 12 alone first (Accepted, 2026-12-14)

- **Decision:** on Windows, `Gpu::with_window` and `Gpu::headless` make a wgpu instance with only Direct3D 12. If no adapter or device comes from it, they make one with every backend, as before, and log why. `WGPU_BACKEND`, when set, chooses as it did. Other systems keep wgpu's default.
- **Why:** a wgpu instance starts every backend it has, and on Windows that is both Vulkan and Direct3D 12. On the NVIDIA desktop in [R01](R01-first-release.md)'s Notes, a bare window took 1059 ms to its first frame with every backend. It takes 565 ms with Direct3D 12 alone, and 810 ms with Vulkan alone ([#88](https://github.com/obsidianreachltd/dovetail-ui/issues/88)). Frame times are the same on both.
- **Consequences:**
  - Windows draws with Direct3D 12 where it used to choose Vulkan, as CI's Windows runner already did. Every example's self-test, and the GPU image tests, pass on both;
  - a machine whose Direct3D 12 cannot be used still starts, on whatever wgpu finds, after the time the first try took;
  - the first try has no display connection, which only OpenGL needs, so the fallback keeps it.
- **Rejected:**
  - Vulkan alone on Windows: 250 ms slower than Direct3D 12 to start, because making a Vulkan instance loads the driver's layers;
  - one backend alone on every system: macOS has only Metal anyway, and on Linux, Vulkan alone would leave the machines that have only OpenGL to the fallback, for a start that is already about 150 ms in CI;
  - making the GPU on another thread while the window opens: the window is made in 30 to 50 ms, so it would hide little, and the GPU must be made with the window's surface.

## Built

- `Cargo.toml`: winit `=0.30.13` and wgpu `=30.0.2`, used only by `dovetail-desktop` and `dovetail-render` (and by applications through `dovetail::render::wgpu`).
- `crates/dovetail-desktop/src/app.rs`: `run`, the `Application` trait, `Context` (with `request_redraw`), `Frame`, `WindowId`, `WindowOptions`, `Key`, `LogicalSize`, `WindowInfo`, wrapping winit.
- `crates/dovetail-render/src/gpu.rs`: `Gpu` (instance, adapter, device, queue, generation), `Gpu::replacing`, and an ignored device-loss test.
- `crates/dovetail-render/src/surface.rs`: `WindowSurface`, one per window.
- `crates/dovetail-render/src/block_on.rs`: a small `block_on`, instead of an async runtime.
- `dovetail-render` feature `device-loss-testing`: simulates loss with `device.destroy()`.
- `crates/dovetail-render/tests/gpu_setup.rs`: headless GPU setup tests.
- `examples/window`: clears a window to a colour. Keys: `N` new window, `C` colour, `L` simulate device loss, `Esc` close.
- `examples/window/src/self_test.rs`: `--self-test` runs checklist items 1, 2 and 4–7 below.
- CI `window-self-test` job: runs the window self-test and `cargo test -p dovetail-render --features device-loss-testing -- --ignored` on all three systems.
- `Gpu::with_window` and `Gpu::headless` try Direct3D 12 alone first on Windows, then every backend ([D0053](#d0053--on-windows-ask-wgpu-for-direct3d-12-alone-first)).

## Left to do

- [ ] Run checklist item 3 by hand on Windows: move the window to a display with a different scale.

Checklist, for `cargo run -p example-window`:

1. A window opens and fills with blue. The GPU name and backend are printed.
2. Dragging the edges redraws at the new size, with no stretching, flicker or crash. The printed physical size changes.
3. Moving to a display with a different scale prints the new scale, and the physical size changes to match.
4. Minimising and restoring prints no errors, and the window is blue again.
5. `L` prints "GPU device lost" then "GPU device recreated (generation 1)". Drawing continues and `C` still works.
6. `N` opens a second window with a different colour. Both resize and change colour on their own.
7. `Esc` closes only that window. Closing the last window ends the program.

## Notes

- wgpu chooses its default backend, except that Windows tries Direct3D 12 alone first ([D0053](#d0053--on-windows-ask-wgpu-for-direct3d-12-alone-first)); `WGPU_BACKEND` overrides both. Seen before D0053: Vulkan on Windows (NVIDIA), Metal on the macOS runner (Apple Paravirtual device), software Vulkan (lavapipe) on the Linux runner.
- The self-test passes on both Vulkan and DX12 on Windows.
- A real driver reset has not been tested, only the simulated loss.
- macOS trap: a frame asked for straight after restoring a window is skipped, because the window still counts as hidden. Windows now draw again when they become visible, and the self-test asks for a frame every half second after restoring.
- winit 0.31 was still in beta when pinned. Upgrade winit, wgpu and AccessKit together, as a planned step.

## Follow-up

- None.
