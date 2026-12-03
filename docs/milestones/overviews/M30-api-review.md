# M30 — API review

| Field | Value |
|---|---|
| ID | M30 |
| Status | In progress |
| Depends on | M28 |
| Plan | [M30 plan](../plans/M30-api-review.md) |
| Report | [M30 report](../reports/M30-api-review.md) |

## Summary

Bring the public API of every framework crate in line with the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) before the crates are first published. Breaking changes are cheap now and costly after [R01](R01-first-release.md).

## Why it matters

- **Publishing fixes the API:** after R01, every rename, new error type or private field is a breaking release. Before it, only the examples and the guide change.
- **Every name reaches every application:** the facade re-exports `dovetail-core` with `pub use dovetail_core::*`, so whatever sits at core's root is part of every application's namespace.
- **A review on 2026-12-02 found the work:** it checked all 20 crates against the guidelines' checklist. The changes that break nothing were made then: `Debug` on every public type, `# Errors` and `# Panics` sections, `source()` on errors that wrap others, conversion traits, and the Cargo metadata. What is left breaks the API, and is listed below.
- **Later milestones need the rules:** M22, M23 and M29 will add API. A short checklist keeps it in line without another review.

## What it includes

- **Core's root holds only what applications use:**
  - the functions that only the desktop crate and tests call, such as `take_started_drag`, `start_frame`, `deliver_shell_events`, `set_monitors` and the `set_*_waker` functions, move to a `host` module;
  - the host traits (`WindowHost`, `SystemShell`, `NativeMenus`, `FileDialogs`, `Clipboard`) move there too.
- **Errors are types, not text or `bool`:**
  - error types in documents (saving, opening, recovering, and the kind's `from_bytes`), package, print (`PrintOutcome::Failed`), testing (`Picture::from_png`) and desktop's `install` module, in place of `String`;
  - results in place of `bool` for the clipboard, notifications, file dialogs, `single_instance` and the install functions;
  - `image::Error::Io` keeps the `io::Error`;
  - `desktop::Error` stops showing winit's types, and `Ended(-1)` gets its own variant;
  - error enums are marked `#[non_exhaustive]`;
  - `keep_in_file` for saved windows and docking layouts reports read errors other than a missing file, and no longer writes to `stderr`.
- **Rules that hold are kept by the types:**
  - private fields, with constructors that check them, for `RichDocument`'s paragraphs, docking's `Tabs` and `Node::Split`, `image::Rgba`, `testing::Picture` and `AccessTree`;
  - a component view type, so `Tree::mount`, `Session::new` and `open_ui_window` cannot be given a view that is not a component;
  - `TextLines` keeps its own text, so a caller cannot pass back a different one.
- **Types that grow are ready to grow:** `#[non_exhaustive]` on the event types (`PointerEvent`, `WheelEvent`, `KeyEvent`, `DropEvent`, `ShellEvent`, `AccessAction`, `NamedKey`, `ImeEvent`, `ClipFormat`, `Role`), on `Element`, `AccessNode`, `AccessKind` and session's `Settings`, with constructors for tests.
- **Enums in place of `bool` parameters:** text editing and rich-text editing (direction, step, extend), orientation in the controls, `Session::wheel`, `WindowOptions::with_owner`, `SystemIcon::new`, `package_macos`, and `TaskbarTask`'s paused and failed.
- **One word for one idea:**
  - one `CheckState` (off, on, mixed) for check boxes, toggle buttons, commands and rich text;
  - the same property names in every control (`value`, `selected`, `on_change`), and `Size` for widths;
  - names that do not clash: `Key` (a list key), `Tabs`, `Column`, `Toggle`, `Icon`, `Picture` and `ReadError`;
  - the same names for the same operations in `TestUi` and `TestWindows`.
- **Geometry types:** one point, size and rectangle type in core, in place of `(f32, f32)` tuples, four rectangle shapes and three shapes of RGBA image.
- **Handles that cannot be forged:** private fields for `NotificationHandle`, `HostWindow` and `AccessId`, and newtypes for floating stacks, panel ids and the GPU's generation.
- **What is not lasting goes:** desktop's `prototype_*` modules become private, with what the Windows printer uses moved out of them; package's helper modules become private; test-only methods on desktop's `Context` move behind a feature that `dovetail-testing` turns on.
- **A decision record** saying wgpu is a public dependency of `dovetail-render`, so upgrading it is a breaking release.
- **The examples and the guide** follow every change, and the guide's samples are copied again.
- **A checklist** in [CONTRIBUTING.md](../../../CONTRIBUTING.md) for new public API: errors, `Debug`, `# Errors` and `# Panics`, `#[non_exhaustive]`, no `bool` parameters, and no new names at core's root.

## What it leaves out

- Documentation examples for every crate: R01's "API documentation for every published crate".
- Making `text::Fonts` usable on other threads, and fixing [B0018](../../bugs/B0018-large-images-print-from-a-smaller-copy.md): they change behaviour, not only the API, and belong to follow-ups of [M06](M06-text-and-input.md) and [M24](M24-printing.md).
- Low-severity renames that the plan judges not worth the churn.
- The compatibility policy and the order of publishing: [R01](R01-first-release.md).

## Done when

1. Core's root, and so the facade's, holds no function or trait that only the desktop crate or tests use.
2. No public function in the framework crates reports failure as `String` or `bool`, and every error enum is `#[non_exhaustive]`.
3. No public field holds a rule whose breaking makes the framework panic, and the event types, `Element` and `AccessNode` are `#[non_exhaustive]`.
4. The breaking findings of the 2026-12-02 review are each fixed, or recorded in the plan with the reason they were left.
5. The examples, their self-tests and the guide's samples pass on Windows, Linux and macOS.
6. CONTRIBUTING.md has the checklist for new public API.
