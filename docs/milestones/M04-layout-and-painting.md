# M04 — Layout and painting

| Field | Value |
|---|---|
| ID | M04 |
| Status | Done |
| Depends on | M01, M03 |
| Last updated | 2026-12-09 |

## Summary

Builds Dovetail's own layout engine and GPU 2D painting, plus Button, Toggle and Text controls, so the Counter example runs in a real window. It is the first time components appear on screen, and it proves that only the parts that change are laid out and painted again.

## Scope

- **In:** layout in `dovetail-layout`: rows, columns, stacks, padding, alignment, minimum and maximum sizes.
- **In:** painting in `dovetail-render`: rectangles, borders, rounded corners and clipping.
- **In:** simple single-line labels, with no editing.
- **In:** laying out and painting only what changed.
- **In:** `Button`, `Toggle` and `Text` in `dovetail-controls`.
- **In:** `examples/counter`.
- **Out:** text editing, complex scripts and input methods ([M06](M06-text-and-input.md), [M13](M13-complex-scripts.md)).
- **Out:** themes ([M14](M14-theming.md)).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Rows, columns and stacks with padding, alignment, and minimum and maximum sizes lay out as shown in layout tests. | Met | `crates/dovetail-layout/tests/layout.rs` |
| 2 | Rectangles, borders, rounded corners and clipping are drawn correctly, as checked by image tests. | Met | `crates/dovetail-render/tests/paint.rs`, in CI on all three systems |
| 3 | A measurement shows that only changed regions are laid out and painted again. | Met | One text change in 100 items lays out 3 of 201 boxes; colour change repaints only its box (image test) |
| 4 | Button, Toggle and Text work in `dovetail-controls`. | Met | `crates/dovetail-controls/tests/controls.rs` |
| 5 | `examples/counter` runs on Windows, Linux and macOS, and clicking the button updates the count. | Met | `example-counter --self-test` in CI on all three systems |
| 6 | The frame time for a 1,000-element test scene is measured and recorded. | Met | `scene_1000` figures in Notes |

## Decisions

### D0012 — How M04 draws text (Accepted, 2026-11-20)

- **Decision:** M04 drew labels with a small built-in vector stroke font for printable ASCII (95 glyphs, plus a box for missing characters), Dovetail's own code.
- **Decision:** glyphs go into a glyph atlas texture at the window's scale and are painted as textured rectangles. Measurement is fixed-pitch: 0.6 em advance, 1.25 em line (`FixedPitch`).
- **Decision:** font, atlas and measuring sit behind one interface, so [M06](M06-text-and-input.md) replaced the font and measuring but kept the atlas and painting.
- **Why:** [D0002](M00-workspace-foundation.md) allows no font library, and the controls needed visible labels.
- **Consequences:** real fonts came in M06. The stroke font remains in `crates/dovetail-render/src/font.rs` as the fallback when no font files are loaded, and `FixedPitch` is the measure used by layout tests.
- **Rejected:** parsing TrueType now: pulls M06 into M04.
- **Rejected:** a font crate such as `fontdue` or `ab_glyph`: against D0002.
- **Rejected:** no text: the controls and counter need labels.

### D0025 — Windows paint into a texture kept between frames (Accepted, 2026-11-25)

- **Decision:** each window paints into its own `Canvas` texture that keeps its pixels. A frame repaints only the damaged region, then copies the whole canvas to the swapchain image.
- **Decision:** the damaged region is the union of the old and new rectangles of changed boxes. Painting is scissored to it, and it is filled with the background first.
- **Decision:** the copy is one full-window triangle (`Painter::present`), not a texture copy, so the canvas keeps one format whatever the surface offers.
- **Decision:** the canvas format is `Rgba8UnormSrgb`, so blending is linear. A surface with no sRGB format gets colours encoded in the copy (`blit_encode_fs`).
- **Decision:** a new canvas, painted in full, is made on resize and after GPU device loss.
- **Decision:** custom canvases ([M09](M09-custom-gpu-canvas.md)) draw into the same texture and must draw everything inside the region each time.
- **Why:** swapchain images do not keep their contents, and wgpu does not report buffer age.
- **Consequences:** every frame costs one full-window copy.
- **Consequences:** each window uses 4 bytes a pixel extra: 6.4 MB at 1600 × 1000, about 33 MB at 3840 × 2160.
- **Consequences:** damage must be right, or old pixels stay on screen. `a_moved_box_leaves_nothing_behind` and the colour-change test check this.
- **Consequences:** `Painter::read_pixels` reads a canvas back without a window; GPU image tests use it.
- **Rejected:** paint the whole window each frame: fails criterion 3.
- **Rejected:** paint into the swapchain image keeping old pixels: contents are undefined.
- **Rejected:** per-image damage using buffer age: wgpu does not offer it, and it would need platform graphics code.

## Built

- `crates/dovetail-core/src/element.rs`: `View::Element` with kinds `Row`, `Column`, `Stack`, `Box`, and a plain-data `Style` (padding, gap, alignment, min/max size, background, border, corner radius, clipping). `Color` lives in `dovetail-core`.
- `crates/dovetail-core/src/tree.rs`: `Invalidation` split so a colour change is paint only, and size, text or structure is layout and paint.
- `crates/dovetail-core/src/reactive.rs`: `set_on_change`, the hook that turns state changes into a redraw request.
- `crates/dovetail-layout/src/lib.rs`: `Layout::update`, `Layout::hit_test`, the `Measure` trait, `FixedPitch`. Each box's result is cached; a change marks the box and its ancestors. Boxes match between updates by owning component and position in its view.
- `crates/dovetail-render/src/paint.rs` and `shaders.wgsl`: `Painter`, `Canvas`, `PaintStats`, `Painter::present`, `Painter::read_pixels`; instanced rectangles with signed-distance corners and borders; scissor-stack clipping; per-component paint commands kept between frames.
- `crates/dovetail-render/src/font.rs`: the stroke font (fallback).
- `crates/dovetail-desktop/src/app.rs`: pointer input (`CursorMoved`, `CursorLeft`, buttons), hit testing to the deepest box with a press handler, `Context::open_ui_window`, `Context::click` for self-tests. GPU resources are rebuilt after device loss.
- `crates/dovetail-ui/src/lib.rs`: `dovetail::run(title, root)`.
- `dovetail-controls`: `Button` (`on_click`), `Toggle` (`on`, `on_change`), `Text`, `Column`, `Row`, `Stack`; also in `dovetail::prelude`.
- `examples/counter`: the syntax document's Counter; `--self-test` clicks through the window and checks the count. Run in CI.
- `crates/dovetail-layout/tests/layout.rs`: layout cases, and incremental layout compared with a full layout.
- `Tree::revision`, which changes whenever a component is made, built again or removed. `Layout::update` does nothing when the tree's revision, the window's size and its direction are as at the last update and nothing has scrolled since, so an idle frame costs the same however many boxes there are (`crates/dovetail-layout/tests/unchanged.rs`).
- `crates/dovetail-render/tests/paint.rs`: GPU image tests (ignored without a GPU; `cargo test -p dovetail-render -- --ignored`).
- `crates/dovetail-render/examples/scene_1000.rs`: frame times (`cargo run --release -p dovetail-render --example scene_1000`).
- `crates/dovetail-render/examples/snapshot.rs`: saves a PNG of the painter's output.

## Left to do

Nothing.

## Notes

- Frame times, `scene_1000`, Windows, NVIDIA TITAN RTX on Vulkan, 1600 × 1000, median of 15 frames with GPU wait: first frame 2.5 ms; one colour change 1.6 ms (0 boxes laid out, 2,204 pixels painted); one text change 1.6 ms (4 boxes, 975 pixels); nothing changed 1.1 ms.
- Clipping is rectangular only. Rounded clipping (stencil or mask) waits until a milestone needs it.
- Image tests need a GPU adapter. CI uses software Vulkan (lavapipe) on Linux and WARP through DX12 on Windows. GPU tests run in parallel on all three systems.

## Follow-up

- Run the counter under Wayland by hand on Linux (CI runs only X11 under Xvfb).
- Rounded clipping, when a milestone needs it.
- Measure frame times on Linux and macOS on real GPUs.
- A layout update after any change still visits every box, about 2.5 µs a box in release: 50 ms for 20,000 boxes. A long list should be a `DataList`, which makes only the rows in sight. Laying out only the part that changed needs the box tree kept between updates, not built again.
