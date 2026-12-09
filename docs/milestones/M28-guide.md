# M28 — Guide

| Field | Value |
|---|---|
| ID | M28 |
| Status | In progress |
| Depends on | M05, M11, M15, M20 |
| Last updated | 2026-12-09 |

## Summary

A guide in `docs/guide/` that takes a developer new to Dovetail from `dovetail new` to a working application, built around a worked example whose every sample is built and tested in CI. API documentation explains each item alone; the guide shows how components, state, commands and documents fit together, and teaches rules that are not obvious from the API. Writing it also tests the design before the first release.

## Scope

- **In:** eleven chapters: getting started; components and state; layout, text and theming; controls and data views; commands and undo; documents; windows; a canvas; accessibility and localisation; testing; packaging.
- **In:** a worked example, Garden Planner, with a program and a `--self-test` for the end of each chapter.
- **In:** samples copied from built source files and checked by a test.
- **In:** links from the project `dovetail new` makes, including an `AGENTS.md` for coding agents.
- **Out:** API documentation for each crate: [R01](R01-first-release.md).
- **Out:** a website for the guide.
- **Out:** translations of the guide.
- **Out:** how the framework works inside, which stays in `docs/architecture/`.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | The guide covers every chapter listed above. | Met | `docs/guide/01-getting-started.md` to `11-packaging.md`, and `README.md`. |
| 2 | A developer new to Dovetail can follow the getting-started chapter on each system, from installing to a running application, checked by hand. | Partly met | Followed on clean macOS and Linux machines (2026-12-08). Windows still to do. |
| 3 | Every code sample in the guide builds in CI. | Met | `examples/guide/tests/samples.rs` in `cargo test --workspace`. |
| 4 | The worked example's code at the end of each chapter runs its `--self-test` in CI. | Met | The "Guide self-tests (M28)" step in `.github/workflows/ci.yml`. |
| 5 | The application that `dovetail new` makes links to the guide. | Met | Tests in `crates/dovetail-cli/src/new.rs` and `crates/dovetail-cli/tests/new_project.rs`. |

## Decisions

None. Settled in the plan, with no decision record (no dependency added, no decision changed):

- **Samples are copied from built sources,** not tested by rustdoc, which needs hidden `#` lines that GitHub shows. The Markdown stays clean and every sample is part of a program that runs.
- **The worked example is a garden planner:** a list, a table, a document, panels, and a plan drawn in a canvas, clear of R01's PCB editor.
- **Chapter 8 has a wgpu pipeline of its own** (a shader drawing circles and boxes with smooth edges), explained as what any canvas needs, since no simpler way exists yet.
- **New projects get files for coding agents:** `AGENTS.md`, `CLAUDE.md` (a file that imports it with `@AGENTS.md`, not a symlink, which is unreliable on Windows), `rust-toolchain.toml` pinned to the repository's channel, and a `--self-test` in `src/main.rs` using `TestWindows`, so `dovetail-testing` (with its `windows` feature) is in `[dependencies]`. Left out: `rustfmt.toml` and clippy settings, a README, and a flag to skip `AGENTS.md`.

## Built

- `docs/guide/README.md` and chapters `01-getting-started.md` to `11-packaging.md`.
- Sample rule: a code block follows `<!-- sample: <path from examples/guide>#<region> -->`, such as `src/bin/chapter-05.rs#commands`, `Cargo.toml#identity` or `messages/en.ftl#kinds`. In the source, a region is `// guide: <name>` to `// guide: end`; regions may stop and start again and nest. Marker lines are left out and the region is moved left. Every Rust and TOML block needs a source; shell and text blocks are not checked.
- `examples/guide/tests/samples.rs`: fails on a missing or differing source and prints what should be there. `GUIDE_SAMPLES=write cargo test -p example-guide --test samples` fills the blocks from their sources.
- `examples/guide` (`example-guide`, Garden Planner): `src/bin/chapter-01.rs` to `chapter-10.rs`, each whole, each with a `--self-test` using `TestWindows`. `default-run` is `chapter-10`. Chapter 11 packages chapter 10; the identity and `icon.svg` are in the package. One bed of 600 by 400 cm, `.garden` files, `messages/` in English, German and Arabic, `assets/seedling.png`. Chapter 10 adds five tests without a window.
- `chapter-01.rs` is the same as the program `dovetail new garden` makes; a test in `new.rs` keeps them the same, so CI's chapter run also runs a new project's self-test.
- `Document::edit_joined` in `crates/dovetail-documents/src/document.rs`: joins edits with the same key into one undo step, as `History::apply_joined` does. Used for fields, drags and runs of arrow keys.
- `crates/dovetail-cli/src/new.rs`: a new project's `src/main.rs` starts with a comment naming the guide; `AGENTS.md`, `CLAUDE.md` and `rust-toolchain.toml` are written. The guide is named by path for a command built from a copy of the repository, and online at the release's tag otherwise. Tests check placeholders, rules, commands, the toolchain channel and that the guide exists.
- CI: "Guide self-tests (M28)" builds every chapter and runs each self-test, under `xvfb-run` with Openbox on Linux (chapter 7's settings window is modal), and reports every chapter that failed.
- `AGENTS.md` (testing section) and CONTRIBUTING: the samples test and the chapters' self-tests. The README, `docs/README.md`, CONTRIBUTING and `examples/README.md` link to the guide.

## Left to do

- [ ] Follow the getting-started chapter on a clean Windows machine, from installing Rust (with Visual Studio's C++ tools) to a running application.
- [ ] Read every chapter through once on GitHub.
- [ ] Then mark the milestone Done, listing the parts that were hard to explain.

## Notes

- Prose can go stale even when samples match. After an API change, update `examples/guide`, run `GUIDE_SAMPLES=write`, and read the text around each changed sample.
- Each chapter's program is the previous one plus the chapter's changes. A change early on must be carried through every later copy.
- Chapter 10 explains `advance` in words only: Garden Planner has no timing a test can see without pixels.
- Chapter 8's drag step is sometimes flaky on Windows ([#35](https://github.com/obsidianreachltd/dovetail-ui/issues/35)).

## Follow-up

- When R01 publishes the crates, chapter 1 installs the command with `cargo install dovetail-cli` instead of from a copy, and a new project's comment links to the published guide.
- A painter for simple filled and stroked shapes in a canvas, so chapter 8 can show drawing without a pipeline of its own: a milestone of its own or [M09](M09-custom-gpu-canvas.md)'s follow-ups.
- `dovetail build --package` packages the last program cargo reports in a package with several. It needs `--bin`, or to use `default-run`. Until then the guide's package is not packaged in CI.
