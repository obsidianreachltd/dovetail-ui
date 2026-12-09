# R01 — First release

| Field | Value |
|---|---|
| ID | R01 |
| Status | Not started |
| Depends on | M05, M07, M09, M10, M11, M13, M14, M15, M16, M17, M18, M19, M20, M21, M22, M23, M24, M27, M28, M29, M30, M31, M32, M33, M34, M35, M36 |
| Plan | — |
| Report | — |

## Summary

Finish the validation editor in `examples/document-editor`, package it for all three operating systems, and publish the first version of the crates.

## Why it matters

This proves the framework works as a whole before the widget catalogue grows ([D0001](../../decisions/D0001-framework-is-the-product.md)).

## What it includes

The validation editor shows all ten acceptance points:

1. Creating the project through the CLI.
2. A window with a declarative component tree.
3. Reactive state and typed events.
4. A custom GPU canvas.
5. A dockable inspector.
6. One undoable document edit.
7. Saving and reopening.
8. Keyboard shortcuts and focus behaviour.
9. A usable development rebuild loop.
10. Builds on Windows, Linux and macOS.

The PCB-like scene supports selecting shapes, zooming, and editing the properties of a selected shape in the inspector.

The editor also uses the two milestones added to the release on 2026-11-30:

- it prints its board and saves it as PDF ([M24](M24-printing.md));
- a long task, such as saving a large board, shows its progress on the taskbar or dock icon, and a notification when it ends while the window is hidden ([M23](M23-notifications-and-tray.md)).

Three milestones added on 2026-11-30 serve the release itself:

- [M27](M27-packaging.md) packages the editor for each operating system;
- [M28](M28-guide.md) writes a guide for developers new to Dovetail;
- [M29](M29-diagnostics.md) gives the editor a log, and a report when it panics.

[M30](M30-api-review.md), added on 2026-12-02, brings the crates' API in line with the Rust API Guidelines before they are published.

[M31](M31-cli-releases.md), added on 2026-12-03, publishes the `dovetail` command as a download when `main` is tagged, with a one-line install and `dovetail update`. R01's tag is the first one it publishes, and new projects then depend on the published crates.

[M32](M32-pointer-cursors-and-polish.md), added on 2026-12-04, gives the editor the pointer cursors users expect, such as a double arrow over the splitters between its docked panels, and fixes small gaps in hover looks, splitters and tooltips.

[M33](M33-guide-gaps.md), added on 2026-12-06, fills the gaps a review of the guide found, so the first release's users can build a real application from it. [M34](M34-settings.md), added the same day from M33's first step, lets applications keep the user's settings between runs. [M35](M35-modern-look.md), added on 2026-12-07, gives the controls a modern look before their types are fixed by the release.

[M36](M36-callbacks-end-with-component.md), added on 2026-12-09, stops a component's timers and tasks when it is removed, so a late callback cannot panic an application.

Beyond the editor:

- API documentation for every published crate.
- The order of publishing and the compatibility policy.
- Removing the guard that stops the crates being published by mistake: `publish = false` in the root `Cargo.toml`'s `[workspace.package]`, which every framework crate takes with `publish.workspace = true`. Examples, prototypes and tools keep `publish = false` of their own.
- **Publishing only from a tag.** The crates are published by M31's release workflow when `main` is tagged `v{x}.{y}.{z}`, never from a developer's machine. A decision record settles the details first. The proposal:
  - a `publish-crates` job in `.github/workflows/release.yml` runs `cargo publish --workspace`, which publishes the crates in dependency order and waits for each to appear;
  - it runs only after the tag checks and tests pass, and before the `try` job, which needs the crates once `DOVETAIL_RELEASE_SOURCE` is `crates-io` ([D0039](../../decisions/D0039-cli-releases.md));
  - it runs in a GitHub environment, such as `crates-io`, that accepts only `v*` tags and needs a maintainer's approval;
  - the first publish of each crate uses a crates.io token kept in that environment. Afterwards each crate uses crates.io's trusted publishing, through `rust-lang/crates-io-auth-action`, and the token is deleted;
  - a repository ruleset on `v*` tags limits who may push them, and stops them being moved or deleted;
  - CI runs `cargo publish --workspace --dry-run` on every pull request, so problems are found before a tag.
  - Publishing cannot be undone: a bad version can only be yanked, and its number cannot be used again.

## What it leaves out

- Everything listed as "later" in [goals](../../vision/goals.md#first-release-and-later).

## Done when

1. The validation editor meets all ten acceptance points above.
2. CI builds and packages the editor for Windows, Linux and macOS.
3. The packages install and run on a clean machine with each operating system.
4. Every published crate has API documentation.
5. The crates are published in the documented order, with one shared version, by the release workflow when `main` is tagged.
6. Performance results for the editor are recorded.
7. The editor prints its board and saves it as PDF, and shows a long task's progress on the taskbar or dock icon, on Windows, Linux and macOS.
