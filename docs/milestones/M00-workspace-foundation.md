# M00 — Workspace foundation

| Field | Value |
|---|---|
| ID | M00 |
| Status | Done |
| Depends on | — |
| Last updated | 2026-12-09 |

## Summary

Turns the repository into a Cargo workspace with the first crates, CI on Windows, Linux and macOS, and a chosen licence. Every later milestone adds code to these crates and relies on CI to prove it works on all three systems.

## Scope

- **In:** a virtual workspace with shared version, edition, licence, lints and dependencies.
- **In:** the first crates (see [crates](../architecture/crates.md)).
- **In:** shared format and lint settings.
- **In:** CI that formats, lints, builds and tests on all three systems.
- **In:** the licence, and a check of the foundation libraries' licences.
- **In:** checking that the `dovetail-*` crate names and `dovetailui.dev` are free.
- **Out:** any window, rendering or UI code ([M01](M01-window-and-gpu.md) onwards).
- **Out:** publishing crates (R01).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | The root `Cargo.toml` is a virtual workspace and all crates build with `cargo build --workspace`. | Met | CI Build step on all three systems |
| 2 | `cargo test --workspace` and `cargo clippy --workspace -- -D warnings` pass. | Met | CI `check` job, Test and Lint steps |
| 3 | CI runs build, test and lint on Windows, Linux and macOS for every pull request, and all three pass. | Met | `.github/workflows/ci.yml`, passing since 2026-11-25 |
| 4 | D0005 is Accepted, the licence files are in the root, and every crate states its licence. | Met | `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`; `license.workspace = true` |
| 5 | The licences of winit, wgpu and AccessKit are recorded in D0005. | Met | D0005 below |
| 6 | The results of the crate name and domain checks are recorded. | Met | Notes below |

## Decisions

### D0001 — The framework is the product (Accepted, 2026-11-20)

- **Decision:** Dovetail UI is a framework for other developers. The PCB-like editor only proves that it works.
- **Why:** the project began with a PCB tool in mind, and the real goal had to be fixed.
- **Consequences:** the public API, its docs and stability matter from the start; built-in and third-party components use the same contracts; the editor stays small and is not released.
- **Rejected:** the PCB tool as the product, or both with equal weight.

### D0002 — Build our own stack on a few foundations (Accepted, 2026-11-20)

- **Decision:** the only foundation libraries are winit (windows, event loop, input), wgpu (GPU) and AccessKit (accessibility, [D0003](M07-accessibility.md)). Layout, text, 2D painting, the component model and the macros are Dovetail's own code.
- **Why:** full control over design, behaviour and public API.
- **Consequences:** text, input methods, layout and painting are large pieces of work and the biggest schedule risk.
- **Consequences:** any other foundation library needs a new decision.
- **Rejected:** reusing Taffy, Parley, cosmic-text or Vello (less control), or building on Dioxus or Xilem.

### D0004 — One repository as a Cargo workspace (Accepted, 2026-11-20)

- **Decision:** all crates live in one repository, as one Cargo workspace (layout in [overview](../architecture/overview.md#repository-layout)).
- **Why:** changes across crates are made and tested together, and versions are kept in one place.
- **Consequences:** each crate must still build and publish on its own; all share one version while the API changes.
- **Rejected:** one repository per crate: cross-crate changes are slow and versions drift.

### D0005 — Use a permissive licence (Accepted, 2026-11-20)

- **Decision:** Dovetail is **MIT OR Apache-2.0**. Texts are in `LICENSE-MIT` and `LICENSE-APACHE`.
- **Decision:** the workspace sets `license = "MIT OR Apache-2.0"` and `authors = ["Obsidian Reach Ltd"]`; every crate inherits both.
- **Decision:** the copyright, "Obsidian Reach Ltd and the Dovetail UI contributors", appears only in `LICENSE-MIT` and `NOTICE`, not in source files.
- **Decision:** contributors keep their copyright and license under the same terms ([CONTRIBUTING.md](../../CONTRIBUTING.md#licence)).
- **Why:** anyone must be free to use it, including in closed-source commercial applications.
- **Consequences:** every new dependency must have a compatible licence. Repeat the licence check whenever one is added.
- **Consequences:** foundation licences, checked 2026-11-20: winit Apache-2.0; wgpu 30.0.2 MIT OR Apache-2.0; accesskit 0.25.2 MIT OR Apache-2.0; accesskit_winit 0.34.2 Apache-2.0.
- **Consequences:** all 254 external crates in the tree (checked with `cargo metadata` for every platform when winit 0.30.13 and wgpu were added) are MIT, Apache-2.0, BSD, ISC, Zlib, Unlicense or Unicode-3.0. The one that offers LGPL also offers MIT or Apache-2.0.
- **Rejected:** GPL (no closed-source use), Apache-2.0 only (some projects cannot use it), MIT only (no patent grant).

### D0006 — Name of the facade crate (Accepted, 2026-11-20)

- **Decision:** the facade package is `dovetail-ui`, in `crates/dovetail-ui`, with `[lib] name = "dovetail"`. Applications write `dovetail-ui = "0.1"` and `use dovetail::prelude::*;`.
- **Why:** `dovetail` on crates.io is taken by an unrelated crate (2.0.1).
- **Consequences:** `use dovetail::...` and the `dovetail` command are unchanged. The getting-started text must explain the package/library name difference.
- **Consequences:** other crates keep the `dovetail-` prefix. Do not rename the facade back.
- **Rejected:** asking for `dovetail` to be transferred, or renaming the whole prefix.

### D0013 — `unsafe` only in marked platform modules (Accepted, 2026-11-20)

- **Decision:** the workspace lint stays `unsafe_code = "deny"`. `unsafe` is allowed only in modules under `crates/dovetail-desktop/src/platform/`, and only for platform features winit, wgpu and AccessKit do not give (the clipboard was the first).
- **Decision:** each such module starts with `#![allow(unsafe_code)]` and a comment saying what it wraps, has a `// SAFETY:` comment on every `unsafe` block, and offers only a safe interface to the rest of the crate.
- **Why:** the system clipboard needs Win32, AppKit, X11 and Wayland calls, and a clipboard library would break D0002.
- **Consequences:** no extra dependencies, but more code per system, and macOS, X11 and Wayland can only be tested on those systems.
- **Consequences:** reviewers find all `unsafe` with `git grep unsafe -- crates/dovetail-desktop/src/platform`.
- **Consequences:** new platform features go in the same modules. A new place for `unsafe` needs a new decision.
- **Rejected:** a clipboard library such as arboard (against D0002), or `unsafe` anywhere (hard to review).

## Built

- `Cargo.toml`: virtual workspace, `resolver = "3"`, members `crates/*`, `examples/*`, `prototypes/*`, `tools/*`; shared `[workspace.package]` (version 0.1.0, edition 2024, `rust-version = "1.89"`, licence, `publish = false` until R01).
- `Cargo.toml` `[workspace.dependencies]`: every framework crate, plus winit, wgpu, accesskit and accesskit_winit pinned with `=`.
- `Cargo.toml` `[workspace.lints]`: `missing_docs`, `missing_debug_implementations` warn; `unsafe_code` deny; clippy `all` and `missing_errors_doc` warn.
- `rust-toolchain.toml`: pins Rust 1.100.0 with clippy and rustfmt; CI uses the same version.
- `rustfmt.toml`, `.gitignore`, and `.gitattributes` (Unix line endings everywhere; image test data binary).
- `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`.
- `crates/`: 21 crates now, starting from `dovetail-ui` (facade), `dovetail-core`, `dovetail-macros`, `dovetail-layout`, `dovetail-render`, `dovetail-desktop`, `dovetail-controls` and `dovetail-cli` (binary `dovetail`).
- `crates/dovetail-desktop/src/platform/`: the only place `unsafe` is allowed (D0013).
- `.github/workflows/ci.yml`: the `check` job (format, clippy, build, test, `dovetail new` project) and `window-self-test` job (self-tests and GPU tests; Linux under Xvfb with software Vulkan) on all three systems, and the `macro-errors` job. Later milestones added `package` and release-archive jobs.

## Left to do

Nothing.

## Notes

- Crate names, checked 2026-11-20: `dovetail` is taken; `dovetail-core`, `-macros`, `-layout`, `-render`, `-desktop`, `-controls` and `-cli` were free. Names were not reserved by publishing empty versions.
- `dovetailui.dev` was not registered on 2026-11-20 (RDAP "not found"). Whether it can be bought is not confirmed.
- On Windows, rustup's default host must be MSVC for the toolchain pin to work.
- winit loads the X11 and keyboard libraries at start, so Linux CI must install them.
- macOS runners have no `timeout` command; CI steps use `timeout-minutes`.
- On Linux, the Vulkan loader can crash when wgpu names an object (`VK_EXT_debug_utils`) on one thread while another thread lists adapters, which loads and unloads drivers. Headless GPUs, which tests make on many threads at once, leave wgpu's debug names off; `WGPU_DEBUG=1` turns them on.
- Tests must not depend on font hinting: the sharpness test sees 57 solid pixels at 100% on Windows and Linux but only 18 on macOS.

## Follow-up

- Upgrade the pinned Rust version only as a planned step ([CONTRIBUTING.md](../../CONTRIBUTING.md#setup)).
