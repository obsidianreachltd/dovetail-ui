# D0036 — wgpu is a public dependency of dovetail-render and the facade

| Field | Value |
|---|---|
| ID | D0036 |
| Status | Accepted |
| Date | 2026-12-03 |

## Context

The API review (M30) found that wgpu's types appear in Dovetail's public API. `dovetail-render` re-exports `wgpu` itself, so that canvases draw with the same version (M09), and the facade shows it as `dovetail::render::wgpu`. `Gpu::device`, `Gpu::queue`, `CanvasFrame` and `WindowSurface::format` give wgpu's types.

A crate whose public API uses another crate's types makes that crate a public dependency. When wgpu changes in a way that breaks code, so does Dovetail, whatever Dovetail itself changed. The pinned version in the root `Cargo.toml` ([D0002](D0002-build-own-stack.md)) says which wgpu we build with, but not what an upgrade means for applications.

Two functions used wgpu's types where Dovetail has its own: `Gpu::recover` took a `wgpu::Surface`, and `WindowSurface::raw` gave one.

## Decision

wgpu is a public dependency of `dovetail-render` and of the facade, on purpose. Upgrading wgpu is a breaking release of both.

- wgpu's types appear only where a canvas needs them to draw: the device, the queue, the adapter's facts, the frame a canvas draws into, and the texture format. They are re-exported, so an application never names a wgpu version of its own.
- Everywhere else, Dovetail's own types are used. `Gpu::recover` takes a `WindowSurface`, and `WindowSurface::raw` is gone.
- wgpu is still upgraded only as a planned step, together with winit and AccessKit, as `AGENTS.md` says.

## Consequences

- An application that draws with wgpu uses `dovetail::render::wgpu`, and is sure to have the version Dovetail draws with.
- Each wgpu upgrade is a breaking release of `dovetail-render` and `dovetail-ui`, and its release notes say so.
- New public functions in the render crate take and give Dovetail's types, unless a canvas needs wgpu's.
- An application that does not draw with wgpu is not touched by wgpu's changes, except through Dovetail's own.

## Alternatives considered

- **Hide wgpu behind Dovetail's own drawing API.** Canvases would lose wgpu's full power, and Dovetail would have to wrap most of it. Not chosen: canvases are meant for applications that need the GPU directly, such as the PCB editor.
- **Let applications bring their own wgpu.** Two versions of wgpu cannot share a device, so a canvas would fail to build or draw. Not chosen.
- **Keep `Gpu::recover` and `WindowSurface::raw` as they were.** They showed wgpu where no canvas needs it, which makes more of the API break on an upgrade. Not chosen.
