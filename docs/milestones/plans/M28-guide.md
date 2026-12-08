# M28 plan — Guide

| Field | Value |
|---|---|
| ID | M28 |
| Status | In progress |
| Overview | [M28 overview](../overviews/M28-guide.md) |
| Last updated | 2026-12-08 |

## Goal

Write a guide that takes a developer who is new to Dovetail from `dovetail new` to a working application. Every code sample in it is built and tested in CI.

## Starting point

- **The command** (M05, M27): `dovetail new`, `dovetail dev` and `dovetail build [--release] [--package]`. A new project has a window, a test, and an identity for packaging. It depends on `dovetail-ui` by path until R01 publishes the crates.
- **The framework:** most milestones that the chapters need are built, and some are waiting only on their checks by hand. These are:
  - M02 to M04 (components, `ui!`, layout);
  - M06 and M13 (text);
  - M07 (accessibility);
  - M08 (commands);
  - M09 (canvases);
  - M10 (docking);
  - M11 and M21 (documents and files from the system);
  - M14 (theming);
  - M15 and M16 (controls and data views);
  - M19 (windows);
  - M20 (testing);
  - M27 (packaging).
- **Localisation** (M22) is not started. Right-to-left text and complex scripts (M13) work, but there is no way to translate an application's text yet.
- **What developers can read today:** the examples, each with a `--self-test`; `docs/architecture/`, which explains how the framework works inside; and the rules in `AGENTS.md`. None of these teaches the framework from the start.
- **CI** runs `cargo test --workspace` and every example's self-test on Windows, Linux and macOS.

## Steps

1. [x] **How samples stay correct.** Every Rust sample in the guide is copied from a source file that CI builds:
   - In a chapter, a sample's code block follows a comment naming where it comes from, such as `<!-- sample: chapter-05.rs#commands -->`.
   - In the source, the region is marked with `// guide: commands` and `// guide: end`.
   - A test in the worked example's package reads `docs/guide/`. It fails when a Rust block has no source, when its source is missing, or when the two differ, and it prints the text that should be there.
   - So the Markdown reads well on GitHub, with no hidden lines. A sample can be a whole program or a few lines of one.
   - Shell and TOML blocks are not Rust, and are not checked this way. A TOML sample is copied from the example's `Cargo.toml` in the same way.
   - Built on 2026-12-02 as `examples/guide/tests/samples.rs`. A sample names its file from the example's folder, such as `<!-- sample: src/bin/chapter-05.rs#commands -->` or `Cargo.toml#identity`. Regions may stop and start again, with the lines between left out, and may be inside one another. Marker lines are left out, and the region is moved left. `GUIDE_SAMPLES=write` fills the blocks from their sources, which is how the chapters were written. Every Rust and TOML block must have a source; shell and text blocks are not checked.
2. [x] **The worked example:** `examples/guide`, a small garden planner, called Garden Planner. It has beds and the plants in them, a table of plants, a plan of the garden drawn in a canvas, and gardens saved as `.garden` files.
   - It is one package, `example-guide`, with one program for the end of each chapter: `chapter-01` to `chapter-11`.
   - Each program is whole, so a reader can copy any one of them. Each has a `--self-test`, using `TestWindows`.
   - Built on 2026-12-02 as `chapter-01` to `chapter-10`. Chapter 11 packages chapter 10's program, so it has no program of its own; its identity is in the package's `Cargo.toml`, with `icon.svg`. `default-run` is `chapter-10`, so `cargo run -p example-guide` runs the finished program. Every self-test passed on Windows. The example has beds as one bed of 600 by 400 cm, which kept the plan simple.
   - Chapter 10 adds five tests without a window, of the file format and of the user interface, run by `cargo test --workspace`.
   - Writing chapter 5 showed that typing in a field made an undo step for each letter. `Document::edit_joined`, which joins edits with the same key into one step as `History::apply_joined` does, was added to `dovetail-documents`, with a test. Chapters 6 to 10 use it for the editor's fields, a drag on the plan, and a run of arrow keys.
3. [x] **The chapters**, in `docs/guide/`, each in plain British English and ending with the worked example's state and what to read next:
   1. **Getting started:** installing Rust and the command; `dovetail new garden`; `dev`, with its rebuild on save; `build`; and the project's files.
   2. **Components and state:** `#[component]`, properties, `ui!`, `use_state`, signals, events, and when a component builds again. Also covers the rules: state is made while building, and kept in signals, not views.
   3. **Layout, text and theming:** rows, columns, sizes and spacing; text and fonts; the theme, light and dark, and colours that come only from it.
   4. **Controls and data views:** buttons, fields, toggles and pickers; lists, tables and the property grid; selection.
   5. **Commands, menus, shortcuts and undo:** `Commands`, menus and the toolbar, shortcuts, command search, and edits through `History`.
   6. **Documents:** `Document` and `edit`, saving and opening, unsaved changes, recovery after a crash, recent files, and files from the system (M21).
   7. **Windows:** `Window` components, `SavedWindows`, a settings dialog, and docking panels.
   8. **A canvas:** drawing the garden's plan with Dovetail's wgpu, with zooming and clicking to select.
   9. **Accessibility and localisation:** roles and labels, the canvas's own items for assistive tools, keyboard use, less motion, and right-to-left text. This chapter says what M22 will add.
   10. **Testing:** `TestUi` without a window, finding elements by role and label, `advance` for time, pictures, and `TestWindows` for self-tests. This explains the self-tests the earlier chapters already have.
   11. **Packaging:** `[package.metadata.dovetail]`, the icon, the `.garden` file type, and `dovetail build --package` on each system, with links to M27's notes on signing.
   - Add `docs/guide/README.md`, with the contents and who the guide is for.
   - Written on 2026-12-02, with every sample filled from its source. Chapter 9 makes the plan usable from the keyboard, with a label that says which plant is chosen and where, and a ring that eases in unless less motion is set; it says what M22 will add. Chapter 10 explains `advance` in words only: Garden Planner has nothing whose timing a test can see without pixels.
4. [x] **Links into the guide:**
   - The application that `dovetail new` makes points to the guide in its comments. Until R01 publishes the crates, the link is the path of the guide in the Dovetail folder that the new project depends on, as `dovetail-ui` is.
   - The README, `docs/README.md`, CONTRIBUTING and the examples' README also link to the guide.
   - Done on 2026-12-02. A new project's `src/main.rs` starts with a comment giving the guide's path, `docs/guide/README.md` two folders above `dovetail-ui`. A test in `new.rs` checks the comment, and that the guide is there.
5. [x] **CI:** one step runs every chapter's `--self-test`, with `xvfb-run` on Linux. The samples test runs with `cargo test --workspace`.
   - Added on 2026-12-02: the "Guide self-tests (M28)" step builds every chapter and runs each one's self-test, under `xvfb-run` with Openbox on Linux, since chapter 7's settings window is modal. It reports every chapter that failed, not only the first. Not yet run in CI.
6. [x] **Writing it down:**
   - a rule in `AGENTS.md` that a change to the framework's API updates the guide's samples, which the test enforces;
   - CONTRIBUTING's commands;
   - `crates.md`, the README tables and the glossary, where they need it;
   - the follow-ups for M22 and R01.
   - Done on 2026-12-02: the rule is in `AGENTS.md`'s testing section, and CONTRIBUTING's other tests list the samples test and the chapters' self-tests. `crates.md` and the glossary needed nothing: the guide adds no package, and its words are in the glossary already.
   - **Follow-ups:**
     - **M22:** chapter 9's localisation section says what M22 will add. When M22 is built, Garden Planner's text moves into message files, and the section shows how.
     - **R01:** when the crates are published, chapter 1 installs the command with `cargo install dovetail-cli`, and a new project's comment links to the published guide instead of a path.
     - **Simple shapes in a canvas:** chapter 8's pipeline for circles and boxes is about 150 lines of wgpu and a shader. A painter for simple shapes, filled and stroked, would let a canvas draw without a pipeline of its own; the chapter would then show both. This needs its own milestone or a step in M09's follow-ups.
     - **Packaging a package with several programs:** `dovetail build --package` builds every program in the package and packages the last one cargo reports. It needs a `--bin` option, or to use `default-run`. Until then the guide's package is not packaged in CI.
7. [ ] **Checks by hand:** following the getting-started chapter on a clean machine of each system, from installing Rust to a running application. Then reading every chapter through once on GitHub, and then the report.
   - 2026-12-08: the getting-started chapter was followed by hand on a clean machine of macOS and of Linux, and passed.
   - Still to do: the same check on Windows, reading every chapter through once on GitHub, and then the report. Criterion 2 waits for the Windows check.
8. [x] **Help for coding agents in new projects.** Developers often work with coding agents, such as Claude Code, Codex and Cursor. An agent needs the framework's rules that are not obvious from its API, and the commands to run, in a file it reads.
   - `dovetail new` writes an `AGENTS.md`. It lists the project's files, points to the guide and the API documentation, and gives the rules from Dovetail's own `AGENTS.md` that apply to applications: state, windows, `History`, the theme, messages, accessibility, motion, canvases and the clock. It then gives the testing rules and the commands to run.
   - It points to the guide in the same way as `src/main.rs`: by path for a command built from a copy of the repository, and online at the release's tag otherwise.
   - Done on 2026-12-08. A test in `new.rs` checks that every placeholder is filled and that each rule and command is there. `new_project.rs` checks that the guide it names exists. Chapter 1's table of the project's files lists it.
   - Three more files were agreed with the user the same day, so agents can check their work as the framework does:
     - **`CLAUDE.md`**, which imports `AGENTS.md` with `@AGENTS.md`. Claude Code reads `CLAUDE.md`, not `AGENTS.md`. A file is used rather than a symlink, because symlinks are unreliable on Windows.
     - **`rust-toolchain.toml`**, pinned to the Rust version Dovetail is tested with, so the agent, the developer and their CI build with the same Rust. A test checks that its channel is the same as the repository's.
     - **A `--self-test`** in `src/main.rs`, which clicks the button in a real window with `TestWindows`, for agents to extend. So `dovetail-testing` moves from `[dev-dependencies]` to `[dependencies]`, with its `windows` feature.
   - `examples/guide`'s `chapter-01.rs` is now the same as the program `dovetail new garden` makes, self-test included, and chapter 1 shows all of it. A test in `new.rs` checks that the two stay the same, so CI's run of every chapter's self-test also runs the new project's. Chapter 1 explains the new files and the self-test, and chapter 10 says that new projects have one.
   - Left out, after weighing them: `rustfmt.toml` and clippy settings, since agents expect the defaults; a README, which people rewrite anyway; and a flag to leave `AGENTS.md` out, since it is easy to delete.

## Prototypes and open decisions

- **How samples are checked.** Rustdoc can test the code blocks of a Markdown file. But a sample that is part of a larger program then needs hidden `#` lines, which GitHub shows. Copying samples from built source files keeps the Markdown clean, and every sample is part of a program that runs. No decision record is needed, since this adds no dependency and changes no decision.
- **The worked example's subject.** A garden planner has a list, a table, a document, panels, and a plan that is naturally drawn in a canvas. It also stays clear of the PCB editor, which is R01's validation application.
- **A canvas without a pipeline of one's own.** Chapter 8 should not need a page of wgpu setup. If drawing simple shapes in a canvas takes too much code today, a follow-up is recorded, and the chapter uses the smallest pipeline that works.
  - It does take too much: chapter 8 has a pipeline of its own, with a shader that draws circles and boxes with smooth edges. The chapter explains it as what any canvas needs, and the follow-up is in step 6.

## Risks

- **The API changes before R01**, so the guide goes out of date. The samples test fails the build when a sample no longer matches its source, and the source fails to compile when the API changes. Prose can still go stale, so the report lists the parts that were hard to explain.
- **Eleven copies of a growing program** are a lot of code to keep in step. Each copy is the previous one with the chapter's changes. The samples test catches a sample that no longer matches its copy.
- **Getting started depends on each system's tools,** such as Visual Studio's C++ tools on Windows, Xcode's command-line tools on macOS, and a system's libraries on Linux. These are written down from the checks by hand, not from memory.

## Testing

- **The samples test,** in `cargo test --workspace`: every Rust and TOML block in `docs/guide/` matches its source.
- **The worked example:** each chapter's program builds with the workspace, and its `--self-test` runs in CI on Windows, Linux and macOS.
- **`dovetail new`'s test** checks that the new project's comments name the guide, and that the path exists.
- **Checks by hand:** the getting-started chapter followed on each system, and every chapter read on GitHub.

## Done when

Copied from the overview.

1. The guide covers every chapter listed above.
2. A developer new to Dovetail can follow the getting-started chapter on each system, from installing to a running application, checked by hand.
3. Every code sample in the guide builds in CI.
4. The worked example's code at the end of each chapter runs its `--self-test` in CI.
5. The application that `dovetail new` makes links to the guide.
