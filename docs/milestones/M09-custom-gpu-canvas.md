# M09 — Custom GPU canvas

| Field | Value |
|---|---|
| ID | M09 |
| Status | In progress |
| Depends on | M06 |
| Last updated | 2026-12-30 |

## Summary

Gives applications a canvas element that takes part in layout, clipping, focus and input like any other, and draws its own content with its own wgpu render pass. A PCB view and similar specialised views need this; it is a key extension point of the framework.

## Scope

- **In:** a canvas that records its own wgpu render pass into the frame.
- **In:** layout, clipping, focus and input for the canvas, including the wheel and middle and right buttons.
- **In:** pan and zoom, with zoom centred on the pointer.
- **In:** selecting shapes with a click or a dragged box.
- **In:** `examples/gpu-canvas`, a small PCB-like scene.
- **Out:** real PCB design features ([D0001](M00-workspace-foundation.md)).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | The canvas takes part in layout, clipping, focus and input like any other component. | Met | `crates/dovetail-layout/tests/scroll.rs` (wheel target); `example-gpu-canvas --self-test` |
| 2 | The canvas draws with its own wgpu render pass inside the normal frame. | Met | `crates/dovetail-render/tests/canvas.rs` |
| 3 | Pan and zoom are smooth, and zoom is centred on the mouse pointer. | Met | Self-test (point stays under pointer); smooth by hand on Linux (X11, Wayland) and macOS 2026-12-08; Windows by hand still open |
| 4 | Shapes can be selected with a click or a dragged box, and the selection is shown. | Met | Self-test; screenshots |
| 5 | The frame time for a scene with 10,000 shapes is measured and recorded. | Met | `--bench` figures in Notes |

## Decisions

### D0054 — Moves with no button held go to a handler of their own (Accepted, 2026-12-23)

- **Decision:** `Element::on_pointer_move` is told where the pointer is over the element while no button is held. `on_pointer` stays as it was.
- **Decision:** only the nearest element under the pointer with such a handler is told, as with `on_pointer`.
- **Decision:** each move is passed on as it comes, not joined with others. State set in between is built once, at the next frame.
- **Decision:** it is told again when layout or scrolling puts another element, or another place in it, under a still pointer, and when a button is let go somewhere new. Hover is checked at the same times.
- **Decision:** nothing is told while a button is held or something is dragged. `on_hover` says when the pointer leaves.
- **Why:** an editor needs the pointer's place for previews, snapping and its status bar before anything is pressed.
- **Consequences:** a handler that sets state builds again on every move, so what follows the pointer belongs in a small component.
- **Fits with [D0040](M32-pointer-cursors-and-polish.md):** cursors are still chosen with `cursor` and `cursor_at`. That decision rejected moves without a button as a way to choose cursors, since they would come to every element. Here only elements that ask get them.
- **Rejected:** moves with no button sent to `on_pointer`: handlers there may take any move for a drag.
- **Rejected:** a place given to `on_hover`: it is told once, when the pointer comes, and changing it breaks every use.

### D0065 — A pinch on macOS comes as the wheel with Ctrl (Proposed, 2026-12-30)

- **Decision:** a trackpad pinch on macOS goes to `on_wheel` as a smooth wheel movement with Ctrl, as Windows sends one. Any other modifier keys held are kept.
- **Decision:** its distance is the one `Camera::wheel_factor` turns back into the pinch's own scale, so the content follows the fingers.
- **Decision:** only an element that takes the wheel gets it. A pinch never scrolls.
- **Decision:** a focused `NumberField` ignores the wheel with Ctrl, so a pinch over it does not step its number.
- **Why:** an application that zooms on Ctrl and the wheel already handles a pinch on Windows. It now does on macOS with no change.
- **Consequences:** an application cannot tell a pinch from two fingers moved with Ctrl held.
- **Rejected:** a handler of its own for a pinch: Windows does not tell a pinch from the wheel, so every application that zooms would need both.

### Settled in the plan (2026-11-22)


- `dovetail-render` re-exports wgpu, and applications use it as `dovetail::render::wgpu`, so they get exactly the pinned version.
- The drawing hook lives in `dovetail-render`; the camera and selection helpers in `dovetail-controls`. No new crate.
- `dovetail-core` cannot name wgpu types, so a canvas's drawing is an opaque `CanvasSource` that only `dovetail-render` opens.
- Pan and zoom input: the wheel zooms about the pointer; a trackpad's two-finger move pans, and with Ctrl zooms (how Windows sends a pinch); middle or right button drags to pan.

## Built

- `crates/dovetail-render/src/paint.rs`: `CanvasPainter` trait, `CanvasFrame` (device, queue, encoder, target, format, viewport, scissor, scale, GPU generation), `CanvasFrame::begin` (a pass that keeps what is there, with viewport and scissor set), and `canvas()` to make a source.
- The painter ends its render pass at a canvas, records the canvas's pass, then starts again, so later boxes draw over it. A new source repaints the canvas.
- `dovetail-core`: `CanvasSource` and `Element::canvas`; `Element::on_wheel` with `WheelEvent` (says whether movement came in notches); `PointerEvent::button` (middle and right buttons reach elements without clicking or moving focus); `Role::Canvas` (UI Automation reports an image named by the label).
- `dovetail-layout`: `Layout::wheel_target_at`; an element taking the wheel gets it before any scrolling element.
- `Element::on_pointer_move` (D0054): `Session::follow_pointer` tells the element that `Layout::pointer_move_target_at` finds. Tests in `crates/dovetail-session/tests/pointer_move.rs` and `crates/dovetail-testing/tests/pointer_move.rs`.
- `Session::pinch` (D0065): turns a macOS pinch into the wheel with Ctrl. `TestUi::pinch` sends one in tests. Tests in `crates/dovetail-controls/tests/pinch.rs`.
- `Context::pointer_button` and `Context::wheel_steps`, for self-tests.
- `crates/dovetail-controls/src/canvas.rs`: `Camera` (`to_world`, `to_screen`, `zoom_at`, `pan`, `fit`, `wheel_factor`) and `SelectionBox` (`rect`, `is_click`, `touches`), with tests.
- `dovetail-ui`: exports `dovetail::render` and `dovetail::render::wgpu`.
- `crates/dovetail-render/tests/canvas.rs`: a canvas pass draws only inside its 50 × 50 clip, under a box drawn after it; a new painter repaints it and the rest stays.
- `examples/gpu-canvas`: a 66-shape board or a 10,000-shape one; own pipeline (`shapes.wgsl`, instanced distance-shaded quads with a ring when selected). Shape buffer rebuilt only when the scene or selection changes; pan and zoom only rewrite the camera. Click, Shift+click and box select; arrows pan; + and - zoom; 0 fits; Ctrl+A selects all; Escape clears.
- `examples/gpu-canvas/src/self_test.rs`: box select, click select, click after zooming at a pad, click after a middle-button pan, Shift+click, Ctrl+A.
- `examples/gpu-canvas/src/bench.rs`: `cargo run --release -p example-gpu-canvas -- --bench`, headless.

## Left to do

- [ ] Check by hand on Windows that pan and zoom with a mouse and a trackpad feel smooth.
- [ ] Check by hand on macOS that a pinch zooms `examples/gpu-canvas` about the pointer and follows the fingers (D0065). When both checks pass, set the milestone Done.

## Notes

- Frame times, Windows, NVIDIA TITAN RTX on Vulkan, 1600 × 1000, 10,000 shapes, median of 15 (build, layout, paint and GPU wait): first frame 19.29 ms; one wheel notch 0.29 ms; select all or none 1.26 ms; nothing changed 0.01 ms.
- Each canvas splits the render pass, which costs a little. A frame usually has one or two.
- After device loss the canvas's pipelines belong to the old device. It must compare `CanvasFrame`'s GPU generation and make them again ([D0009](M01-window-and-gpu.md)).
- When only part of a canvas is damaged, it is still asked to draw everything; the scissor keeps the rest as it was ([D0025](M04-layout-and-painting.md)).

## Follow-up

- None.
