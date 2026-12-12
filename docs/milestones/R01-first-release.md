# R01 — First release

| Field | Value |
|---|---|
| ID | R01 |
| Status | Planned |
| Depends on | M05, M07, M09, M10, M11, M13, M14, M15, M16, M17, M18, M19, M20, M21, M22, M23, M24, M27, M28, M29, M30, M31, M32, M33, M34, M35, M36 |
| Last updated | 2026-12-12 |

## Summary

Finish a validation editor, package it for all three systems, and publish the first version of the crates. It proves the framework works as a whole before the widget catalogue grows ([D0001](M00-workspace-foundation.md)).

## Scope

- **In:** a PCB-like validation editor in `examples/document-editor` (not yet started) that shows all ten acceptance points:
  1. creating the project through the CLI;
  2. a window with a declarative component tree;
  3. reactive state and typed events;
  4. a custom GPU canvas;
  5. a dockable inspector;
  6. one undoable document edit;
  7. saving and reopening;
  8. keyboard shortcuts and focus behaviour;
  9. a usable development rebuild loop;
  10. builds on Windows, Linux and macOS.
- **In:** the scene supports selecting shapes, zooming, and editing a selected shape's properties in the inspector.
- **In:** the editor prints its board and saves it as PDF ([M24](M24-printing.md)), shows a long task's progress on the taskbar or dock icon, and a notification when it ends while hidden ([M23](M23-notifications-and-tray.md)).
- **In:** the editor is packaged by [M27](M27-packaging.md), logs and reports panics through [M29](M29-diagnostics.md), and uses [M32](M32-pointer-cursors-and-polish.md)'s pointer cursors, [M34](M34-settings.md)'s settings, [M35](M35-modern-look.md)'s look, and [M36](M36-callbacks-end-with-component.md)'s callback ownership.
- **In:** API documentation, with examples, for every published crate (left here by [M30](M30-api-review.md)).
- **In:** the order of publishing and the compatibility policy. After this release every rename, new error type or private field is a breaking release; [M30](M30-api-review.md) removed old names without `#[deprecated]` only because nothing was published.
- **In:** removing the publish guard: `publish = false` in the root `Cargo.toml`'s `[workspace.package]`, which framework crates take with `publish.workspace = true`. Examples, prototypes and tools keep their own `publish = false`.
- **In:** publishing only from a tag, by [M31](M31-cli-releases.md)'s release workflow. A decision record settles the details first (see Notes).
- **Out:** everything listed as "later" in [goals](../vision/goals.md#first-release-and-later).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | The validation editor meets all ten acceptance points above. | Not met | — |
| 2 | CI builds and packages the editor for Windows, Linux and macOS. | Not met | — |
| 3 | The packages install and run on a clean machine with each operating system. | Not met | — |
| 4 | Every published crate has API documentation. | Not met | — |
| 5 | The crates are published in the documented order, with one shared version, by the release workflow when `main` is tagged. | Not met | — |
| 6 | Performance results for the editor are recorded. | Not met | — |
| 7 | The editor prints its board and saves it as PDF, and shows a long task's progress on the taskbar or dock icon, on Windows, Linux and macOS. | Not met | — |

## Decisions

None yet. Publishing from a tag needs a decision record before work starts. [D0039](M31-cli-releases.md) already fixes how R01's tag is released.

## Built

Nothing yet. What exists towards it:

- the publish guard, `publish = false`, in the root `Cargo.toml`;
- [M31](M31-cli-releases.md)'s `.github/workflows/release.yml`, which will publish `v0.1.0` as the first release.

## Left to do

Steps in order. Publishing cannot be undone, so the decision and the policy come before the guard is removed.

- [ ] A decision record for publishing the crates from a tag, from the proposal under Notes, accepted before the workflow changes ([#71](https://github.com/obsidianreachltd/dovetail-ui/issues/71)).
- [ ] Build the validation editor in `examples/document-editor` ([#72](https://github.com/obsidianreachltd/dovetail-ui/issues/72)):
  - [ ] create it with `dovetail new`, and add it to the workspace (point 1);
  - [ ] a board on a GPU canvas, with shapes that can be selected and zoomed (points 2 to 4);
  - [ ] a docked inspector that edits the selected shape's properties, each change one undoable edit through `History` (points 5 and 6);
  - [ ] saving and reopening the board as a `Document` (point 7);
  - [ ] commands with keyboard shortcuts, and focus that moves as users expect between the canvas and the inspector (point 8);
  - [ ] printing the board and saving it as PDF, a long task with its progress on the taskbar or dock icon, and a notification when it ends while hidden (criterion 7);
  - [ ] settings, logs and panic reports, pointer cursors and the modern look, as Scope says;
  - [ ] a `--self-test` that covers each of the above, run in CI on all three systems;
  - [ ] a note in Notes on how quickly `dovetail dev` rebuilds it (point 9).
- [ ] Package the editor in CI on all three systems, as `package` does for `examples/documents` ([#73](https://github.com/obsidianreachltd/dovetail-ui/issues/73)).
- [ ] API documentation with examples for every published crate, built in CI with warnings as errors ([#74](https://github.com/obsidianreachltd/dovetail-ui/issues/74)).
- [ ] Write the publishing order and compatibility policy, and run `cargo publish --workspace --dry-run` in CI ([#75](https://github.com/obsidianreachltd/dovetail-ui/issues/75)).
- [ ] Measure the editor's start time, frame time and memory with a large board on each system, and record them in Notes ([#76](https://github.com/obsidianreachltd/dovetail-ui/issues/76)).
- [ ] Checks by hand on a clean machine of each system: install the editor's package, run it, print, and save as PDF (criteria 3 and 7).
- [ ] Set `DOVETAIL_RELEASE_SOURCE` to `crates-io`, remove the publish guard, and tag `v0.1.0`.
- [ ] Update this file and the matrix as each criterion is met.

## Notes

- **From [D0039](M31-cli-releases.md), R01 must:**
  - set the repository variable `DOVETAIL_RELEASE_SOURCE` to `crates-io` before it tags, so released commands make projects that depend on crates.io, not the git tag. No command code changes;
  - publish the crates before the workflow tries its archives, or the new-project check (`try.sh --full`) fails;
  - expect `cargo install dovetail-cli` to work afterwards. It builds from source, so it has `dovetail-installer` only if both programs are installed.
- **Proposal for publishing from a tag:**
  - a `publish-crates` job in `release.yml` runs `cargo publish --workspace`, which publishes in dependency order and waits for each crate;
  - it runs after the tag checks and tests pass, and before the `build` jobs' `try.sh --full`, which needs the crates;
  - it runs in a GitHub environment, such as `crates-io`, that accepts only `v*` tags and needs a maintainer's approval;
  - the first publish of each crate uses a crates.io token kept in that environment. After that, trusted publishing through `rust-lang/crates-io-auth-action`, and the token is deleted;
  - a repository ruleset on `v*` tags limits who may push them, and stops them being moved or deleted;
  - CI runs `cargo publish --workspace --dry-run` on every pull request.
- **Publishing cannot be undone.** A bad version can only be yanked, and its number cannot be used again.
- **wgpu is a public dependency** ([D0036](M30-api-review.md)): each wgpu upgrade after R01 is a breaking release of `dovetail-render` and `dovetail-ui`.

## Follow-up

- None yet.
