# R01 — First release

| Field | Value |
|---|---|
| ID | R01 |
| Status | In progress |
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
| 1 | The validation editor meets all ten acceptance points above. | Met | `examples/document-editor` and its `--self-test` in CI on all three systems; point 9 in Notes. |
| 2 | CI builds and packages the editor for Windows, Linux and macOS. | Met | CI's `package` job, on all three systems: `package-check` installs the editor, runs its self-test, opens `sample.dpcb` through the system and uninstalls it. |
| 3 | The packages install and run on a clean machine with each operating system. | Not met | — |
| 4 | Every published crate has API documentation. | Met | `missing_docs` on every crate, a doc-test example for each crate's main types, and CI's `API docs` job with warnings as errors. |
| 5 | The crates are published in the documented order, with one shared version, by the release workflow when `main` is tagged. | Not met | — |
| 6 | Performance results for the editor are recorded. | Met | Notes: Windows on a desktop, and Windows, Linux and macOS in CI, from the editor's `--bench`. |
| 7 | The editor prints its board and saves it as PDF, and shows a long task's progress on the taskbar or dock icon, on Windows, Linux and macOS. | Not met | — |

## Decisions

[D0039](M31-cli-releases.md) already fixes how R01's tag is released.

### D0051 — Publishing the crates: one job in the release workflow, behind an approval, with trusted publishing after the first release (Accepted, 2026-12-12)

- **Decision:** the crates are published only by a `publish-crates` job in `release.yml`, on a version tag, with `cargo publish --workspace`. The job runs in a protected GitHub environment that a maintainer approves. The first release uses a crates.io token; later releases use trusted publishing, and the token is deleted.
- **Why:** publishing cannot be undone, so it must happen once, from the tagged commit, after every check has passed, and only when a person says so. A token kept for good can leak and publish anything.
- **Consequences, the job:**
  - it needs `check-tag` and `test`, and the `build` jobs need it, because their `try.sh --full` makes a project that depends on the crates on crates.io. The GitHub release's `publish` job needs it too;
  - it runs in the environment `crates-io`, which accepts only `v*` tags and needs a maintainer's approval;
  - `cargo publish --workspace` publishes the framework crates in dependency order and waits for each to appear. Examples, prototypes and tools keep `publish = false`, so it skips them;
  - a trial run (`workflow_dispatch`) runs `cargo publish --workspace --dry-run` and publishes nothing;
  - if it stops part-way, the crates already out stay. The rest are published from the same tag once the cause is fixed. A version cannot be used twice, so a broken crate is yanked and a patch version is tagged;
  - if a `build` job fails after the crates are out, there is no GitHub release for that version. The fix is released as the next patch version.
- **Consequences, keys and tags:**
  - the first release uses a crates.io token with only the `publish-new` and `publish-update` scopes, limited to `dovetail-*`, with a short expiry, kept as a secret of the `crates-io` environment only;
  - after it, each crate trusts `release.yml` in the `crates-io` environment on crates.io, the job gets a short-lived token from `rust-lang/crates-io-auth-action`, and the old token is deleted. A crate added later needs a token for its first publish;
  - each crate has a second owner besides the maintainer's own account, so the crates do not depend on one account;
  - a repository ruleset on `v*` tags lets only maintainers create them, and stops them being moved or deleted.
- **Consequences, the manifests:**
  - a dev-dependency on another workspace crate is written with a path and no version, for example `dovetail-testing = { path = "../dovetail-testing" }`. Cargo then leaves it out of the package. With a version it stays, and the loops it makes stop `cargo package` (see Notes);
  - until the publish guard is removed, CI sets `publish = true` in its own checkout and runs `cargo package --workspace` on every pull request. After it is removed, CI runs `cargo publish --workspace --dry-run`. Both build each crate from its package, as crates.io will.
- **Rejected:** publishing by hand from a maintainer's machine (a token on a laptop, and nothing checks the commit is the tag). `release-plz` or `cargo-release` (another tool; the shared version is already set by hand and checked against the tag). Publishing after the GitHub release, or from a workflow that the release starts (the `build` jobs need the crates first). Keeping a token for good (it can leak; trusted publishing tokens last minutes). A hand-kept list of crates in publishing order (`--workspace` orders them, and a list goes out of date). No approval step (a mistaken tag would publish for ever).

### D0052 — One version for every crate, published in dependency order, with Cargo's SemVer rules from the first release (Accepted, 2026-12-14)

- **Decision:** all framework crates share one version and are released together. `cargo publish --workspace` publishes them in the order of their dependencies, written down as tiers in [releases](../architecture/releases.md#the-publishing-order). From `v0.1.0`, versions follow Cargo's SemVer rules, before 1.0 with the minor version as the breaking one. [Releases](../architecture/releases.md#what-a-release-may-change) lists what needs a breaking release.
- **Why:** once a version is published, applications depend on it, and a change that breaks them must show in the version number. One version for all crates means an application never has to find out which `dovetail-*` versions fit together.
- **Consequences:**
  - a breaking change to any crate is a breaking release of all of them, and raises every crate's version;
  - upgrading wgpu to an incompatible version is a breaking release ([D0036](M30-api-review.md)). Upgrading winit or AccessKit is not, unless something public changes;
  - raising `rust-version` is done only in a breaking release;
  - a renamed item keeps its old name, deprecated, until the next breaking release;
  - every release reads the files earlier releases wrote. A format that older releases cannot read gets a new number in its header, and only in a breaking release;
  - pull requests that break the API say so, and the maintainer chooses the version from them before tagging.
- **Rejected:**
  - a version for each crate: fewer releases of crates that did not change, but applications would have to match versions by hand, and the release workflow would have to work out which crates changed;
  - checking breaking changes with `cargo-semver-checks` in CI now: it is a new tool to install in CI, and it needs a published version to compare with. It can be added after R01 (see Follow-up).

## Built

- The publish guard, `publish = false`, in the root `Cargo.toml`.
- [M31](M31-cli-releases.md)'s `.github/workflows/release.yml`, which will publish `v0.1.0` as the first release.
- D0051 in `release.yml`: `check-tag` says whether the crates are published (the guard is gone) and stops if `DOVETAIL_RELEASE_SOURCE` disagrees; `publish-crates` runs `cargo publish --workspace` in the `crates-io` environment, with a token or trusted publishing; `build` and `publish` wait for it.
- CI's `crates package` job, a required check: it turns the guard off in its checkout and runs `cargo publish --workspace --dry-run`.
- Dev-dependencies on workspace crates are path-only, a rule in [crates.md](../architecture/crates.md#rules).
- The `v*` tag ruleset, `.github/rulesets/protect-release-tags.json`.
- The steps for a maintainer, in [CONTRIBUTING.md](../../CONTRIBUTING.md#publishing-the-crates).
- The validation editor, `example-document-editor` in `examples/document-editor`, "Board Designer". It was made with `dovetail new`, then joined to the workspace: its own `[workspace]`, toolchain, format settings and agent instructions were removed (point 1). Its words are in `messages/en.ftl`.
  - `board.rs`: the document, `Board`, with pads, vias and traces in millimetres, its `.dpcb` text file, and finding shapes by point and by box.
  - `canvas.rs` and `render.rs`: the board on a GPU canvas with the canvas example's pipeline. Click or Shift+click to select, drag a box, pan with the middle or right button, zoom with the wheel, move the selection with the arrow keys as one undoable step, and Escape (points 2 to 4).
  - `inspector.rs`: a docked panel that edits the selected shape's name, position and size. Each field's run of changes is one step, through `Document::edit_joined` (points 5 and 6).
  - `main.rs`: the editor's state outside the panels, the commands (Add pad, via and trace; Delete; Select all, Mod+A; Zoom in, Mod+=; Zoom out, Mod+-; Whole board, Mod+0; Check board, Mod+Shift+C; printing's; and the document's own), a menu bar, the dock of Shapes, Board and Inspector, and the document's frame, which saves and opens (points 7 and 8).
  - `print.rs`: the board on one page, fitted, with its name, its pads' names and its size. Print (Mod+P), Page Setup and Save as PDF draw it when they run (criterion 7).
  - `check.rs`: Check board, a task on another thread that looks for copper that overlaps. Its progress shows in a dialog with Cancel and on the taskbar button or dock icon, the pointer is busy while it runs, its result is logged, and a notification gives it when the window is not in front (criterion 7).
  - The window keeps its place in `SavedWindows`, and the panels' layout is kept in `Settings` as `dock.layout`. Unsaved work is kept for recovery in the settings folder; after a panic, the next start shows the report, then offers the work back. Its pointer grabs while panning. It uses the modern look at the compact density.
  - Its `--self-test` runs in three copies of the program, each with a settings folder of the test's own. The first selects by click, box and list, edits in the inspector, undoes and redoes, moves with the arrows, zooms, adds and deletes, saves and opens, prints through a test printer, saves a PDF and reads it back, runs the check to its end, cancels it, and runs it minimised for a notification. Then the layout comes back in a new window. The second edits and panics; the third shows its report and recovers the work. CI runs it on all three systems. Under Xvfb, where a window cannot be minimised, the minimised run is skipped.
- CI's `package` job packages the editor after the documents example, on all three systems. `package-check` installs it, runs the installed copy's self-test, hands it `sample.dpcb` as the system does, and uninstalls it. The packages are kept as the `board-designer-<system>` artifacts. The editor writes the file it opened where `PACKAGE_CHECK_OPENED` says, and a test keeps `sample.dpcb` equal to `Board::sample()`.
- API documentation: every public item of every crate is documented (the `missing_docs` lint), each crate's main types have an example that runs as a doc test, and CI's `API docs` job builds the documentation as docs.rs would, with every warning an error. The `dovetail` command's binary is left out of the documentation, so it does not take the `dovetail` library's place.
- The publishing order and what a release may change, in [releases](../architecture/releases.md) (D0052). CONTRIBUTING.md points to it.
- The editor's `--bench` (`bench.rs`): `cargo run --release -p example-document-editor -- --bench` measures it with a board of 10,000 shapes (`Board::large`). With no window, it times opening and saving, and frames while zooming, panning, selecting and moving every shape. As users run it, it times start-up and reads the memory in use. CI's `package` job runs it on all three systems and puts the table in the job's summary.
- The Shapes panel is a `DataList`, which makes only the rows in sight. As one button per shape, a board of 10,000 shapes took 56 ms to lay out each frame when nothing changed, and 235 MB of memory.

## Left to do

Steps in order. Publishing cannot be undone, so the decision and the policy come before the guard is removed.

- [ ] On GitHub, by a maintainer: import `protect-main.json` again for the `crates package` check, and make the `crates-io` environment and its token, as [CONTRIBUTING.md](../../CONTRIBUTING.md#publishing-the-crates) says. Choose each crate's second owner.
- [ ] Checks by hand on a clean machine of each system: install the editor's package, run it, print, and save as PDF (criteria 3 and 7).
- [ ] Set `DOVETAIL_RELEASE_SOURCE` to `crates-io`, remove the publish guard, and tag `v0.1.0`.
- [ ] After it, set up trusted publishing for each crate, and delete the token.
- [ ] Update this file and the matrix as each criterion is met.

## Notes

- **From [D0039](M31-cli-releases.md), R01 must:**
  - set the repository variable `DOVETAIL_RELEASE_SOURCE` to `crates-io` before it tags, so released commands make projects that depend on crates.io, not the git tag. No command code changes;
  - publish the crates before the workflow tries its archives, or the new-project check (`try.sh --full`) fails;
  - expect `cargo install dovetail-cli` to work afterwards. It builds from source, so it has `dovetail-installer` only if both programs are installed.
- **Dev-dependencies make loops when packaging.** `dovetail-testing` depends on `dovetail-session`, which depends on `dovetail-locale`, and `dovetail-testing` has `dovetail-ui` as a dev-dependency. So a crate that `dovetail-ui` or `dovetail-session` depends on, and that has `dovetail-testing` as a dev-dependency, is in a loop. `cargo package --workspace` then stops with "no matching package named `dovetail-locale` found". So they are path-only (D0051).
- **How quickly `dovetail dev` rebuilds the editor (point 9).** On Windows 11, with a debug build and the first build done, saving a file in `src/` or `messages/` restarted the editor with its window shown in 7 to 9 s: 4.5 to 6.5 s to build and about 2.4 s to start. A start with nothing to build took 2.9 s. That is usable, but the start is slow for a debug build; [#76](https://github.com/obsidianreachltd/dovetail-ui/issues/76) measures start time in release builds.
- **The editor's measurements (criterion 6), on a Windows desktop.** Windows 11 Pro, Intel Core i9-10980XE (18 cores, 36 threads), 128 GB, NVIDIA TITAN RTX on Vulkan; release build, `--bench`, a board of 10,000 shapes (0.3 MB as a file). Frames are 1600 × 1000 with no window, wait for the GPU, and are the median of 15. Start-up is the median of 5.

  | Step | Time |
  |---|---|
  | First frame, with the sample board | 28.4 ms |
  | Open the large board's file | 4.7 ms |
  | First frame of the large board | 4.7 ms |
  | Zoom by one wheel notch | 2.0 ms |
  | Pan with an arrow key | 1.6 ms |
  | Select all or none | 6.1 ms |
  | Move every shape with an arrow key (one undoable step) | 3.9 ms |
  | Nothing changed | 0.2 ms |
  | Save the large board's file | 19.9 ms |
  | Start the program, to its first frame | 1089 ms |
  | Start it with the large board, to the board open and drawn | 1065 ms |
  | Memory in use, with the large board shown | 166 MB |

  Start-up is the framework's, not the editor's: `example-window`, a bare window, takes 1059 ms to its first frame on the same machine.
- **The editor's measurements in CI (criterion 6).** GitHub's hosted runners, from the `package` job's `--bench` on 2026-12-14, with the same board and steps. Their GPUs are software or shared, so frames are slower than on a desktop GPU, but every system is measured the same way.

  | Step | Windows | Linux | macOS |
  |---|---|---|---|
  | Runner | `windows-latest`, x86_64, 4 processors | `ubuntu-latest`, x86_64, 4 processors, under Xvfb | `macos-latest`, Apple silicon, 3 processors |
  | GPU | Microsoft Basic Render Driver (software), Direct3D 12 | llvmpipe (software), Vulkan | Apple Paravirtual device, Metal |
  | First frame, with the sample board | 77.2 ms | 183.6 ms | 202.6 ms |
  | Open the large board's file | 5.0 ms | 3.9 ms | 4.1 ms |
  | First frame of the large board | 45.8 ms | 33.9 ms | 6.4 ms |
  | Zoom by one wheel notch | 41.7 ms | 31.0 ms | 4.9 ms |
  | Pan with an arrow key | 36.1 ms | 28.1 ms | 4.6 ms |
  | Select all or none | 62.7 ms | 40.3 ms | 8.1 ms |
  | Move every shape with an arrow key (one undoable step) | 41.2 ms | 29.1 ms | 5.3 ms |
  | Nothing changed | 0.2 ms | 0.2 ms | 0.2 ms |
  | Save the large board's file | 25.2 ms | 220.3 ms | 12.2 ms |
  | Start the program, to its first frame | 260 ms | 148 ms | 778 ms |
  | Start it with the large board, to the board open and drawn | 259 ms | 151 ms | 703 ms |
  | Memory in use, with the large board shown | 68 MB | 127 MB | 112 MB |

  - Frames on the software GPUs take 28 to 63 ms, because the processor paints the 1600 × 1000 pixels. On the Metal device and the desktop GPU they take under 9 ms.
  - Saving took 220 ms on Linux and 12 to 25 ms elsewhere. The file is written whole and flushed to disk, so the runner's disk is the likely cause; not yet looked into.
  - The Windows runner starts in 260 ms, and the desktop with the NVIDIA GPU in 1089 ms. So most of the desktop's second is the GPU driver's set-up, not the framework's own work.
- **Publishing cannot be undone.** A bad version can only be yanked, and its number cannot be used again.
- **wgpu is a public dependency** ([D0036](M30-api-review.md)): each incompatible wgpu upgrade after R01 is a breaking release, of every crate, since they share one version (D0052, above).

## Follow-up

- A layout update costs time for every box even when nothing changed: about 2.7 µs a box in release, so 55 ms for 20,000 boxes (found with the editor's old Shapes panel). Updates with nothing changed could skip the boxes whose part of the tree did not change ([#87](https://github.com/obsidianreachltd/dovetail-ui/issues/87)).
- A bare window takes about a second to its first frame on the Windows desktop in Notes (`example-window`, 1059 ms), but 260 ms on CI's Windows runner with a software GPU. Find how much of it is creating the NVIDIA Vulkan device, and whether another backend, or creating the device while the window opens, would help ([#88](https://github.com/obsidianreachltd/dovetail-ui/issues/88)).
- Saving the large board took 220 ms on CI's Linux runner and 12 to 25 ms elsewhere. Find whether flushing the file to disk is the cause ([#89](https://github.com/obsidianreachltd/dovetail-ui/issues/89)).
- After R01, run `cargo-semver-checks` in CI against the last published version, so a pull request that breaks the API is found before review (D0052).
- `Cargo.lock` holds yanked versions of `serde` (1.0.229), `pin-project-lite` and `owned_ttf_parser`, which `cargo publish` warns about. Update them before the release, as part of R01.
