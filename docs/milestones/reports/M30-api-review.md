# M30 report — API review

| Field | Value |
|---|---|
| ID | M30 |
| Finished on | 2026-12-02 |
| Commit or tag | Not yet committed |
| Plan | [M30 plan](../plans/M30-api-review.md) |

## Summary

The public API of every framework crate now follows the Rust API Guidelines, before the crates are first published. What only hosts call left core's root, failures are error types, rules are kept by private fields, types that grow are `#[non_exhaustive]`, and one idea has one name.

Five of the six criteria are met. The fifth needs CI on Linux and macOS: the tests, self-tests and guide samples passed on Windows, and clippy passed for the Linux and macOS targets.

## What was delivered

- **The checklist** for new public API in [CONTRIBUTING.md](../../../CONTRIBUTING.md), with `missing_debug_implementations` and `clippy::missing_errors_doc` turned on for the workspace.
- **Core's `host` module:** the host traits and the functions that only the desktop crate, the session and testing call. The facade does not re-export it at its root.
- **Error types:**
  - `DocumentError`, `PackageError`, `PrintError`, `PdfError`, `InstallError`, `ClipboardError`, `NotifyError`, `NoDialog`, `KeepFileError`, `PixelCountError`, `PanelIdError` and `TooManyColours`;
  - `Instance` for `single_instance`, and `TaskEnd` with `Failed(E)` and `Cancelled`;
  - `desktop::Error` keeps winit's errors behind `source()`, and `image::Error::Io` keeps the `io::Error`;
  - every error enum is `#[non_exhaustive]`.
- **Rules kept by the types:** private fields and checking constructors for `Rgba`, docking's `Split` and `TabStack`, `RichDocument`, testing's `AccessTree`, `TextLines`, `PanelId`, `NotificationHandle`, `HostWindow`, `AccessId` and `GpuGeneration`.
- **Types that grow:** `#[non_exhaustive]` on the event types, `Element`, `AccessNode`, `AccessKind` and session's `Settings`, with constructors for tests.
- **Geometry:** `Point`, `Size` and `Rect` in core. The layout rule is now `Length`.
- **Enums in place of `bool`:** `Axis`, `Direction`, `Step`, `Extend`, `Visual`, `WheelSource`, `Signing`, `TaskState`, `Meridiem` and `CheckState`.
- **One word for one idea:** `ViewKey`, `TabStack`, `TableColumn`, `StyleToggle`, `LayoutReadError`, `RichTextReadError`, `LineBreakClass`; the controls' `value`, `selected` and `on_change`; the same names in `TestUi` and `TestWindows`.
- **What is not lasting:** desktop's prototype code behind a `prototypes` feature; package's helper modules private; desktop's test-only `Context` methods behind a `testing` feature.
- **[D0036](../../decisions/D0036-wgpu-public-dependency.md):** wgpu is a public dependency of `dovetail-render` and the facade. Accepted on 2026-12-03.
- **The examples, the guide and its samples, and `dovetail new`'s template** follow every change.

## Results

| # | Criterion | Result | Evidence |
|---|---|---|---|
| 1 | Core's root holds nothing that only hosts or tests use | Met | Step 2: the `host` module. `crates.md` records it. |
| 2 | No failure as `String` or `bool`; error enums are `#[non_exhaustive]` | Met | Step 3. `set_tray`, `open_url` and the printer's answers stay `bool`, as they say whether something shows, not why it failed. |
| 3 | No public field holds a rule; events, `Element` and `AccessNode` are `#[non_exhaustive]` | Met | Steps 4, 5 and 9. |
| 4 | Each breaking finding fixed, or left with its reason | Met | Steps 2 to 11 in the plan, each with "Left, with the reason". |
| 5 | Examples, self-tests and guide samples pass on all three systems | Not met yet | Windows: `cargo test --workspace` (153 test groups), every example's and guide chapter's `--self-test`, the guide samples, and the new-project test. Linux and macOS: clippy for the desktop crate passes. CI on all three is still to run. |
| 6 | CONTRIBUTING.md has the checklist | Met | Step 1. |

## Changes from the plan

- **Step 2:** `clear_open_files_handler` moved to `host`, in place of `on_open_files` taking `None`.
- **Step 4:** no type for a component view, and `Commands::define*` keep their shortcuts as text. The plan gives the reasons.
- **Step 6:** the layout rule became `Length`, so the new size type is `Size`, not `Extent`. testing's `Picture` is gone, so the `Screenshot` rename in step 8 was not needed.
- **Step 8:** `GroupButton` keeps its `mixed` flag, and five controls keep `f32` widths, as the plan says.
- **Step 9:** tab stacks and `DraggedPanel` keep panel ids as `String`s.
- **Step 10:** the prototype modules are behind a `prototypes` feature, not only private, so applications do not build them.
- **Step 11:** `CloseGuard::new` allows clippy's `new_without_default`, since each call makes a different guard.
- **Step 12:** `WindowSurface::raw` was removed, not changed: nothing used it.

## Known issues

- [B0018](../../bugs/B0018-large-images-print-from-a-smaller-copy.md): large images print from the halved GPU copy. Found by the review, left to M24's follow-ups.

## Measurements

| What | Platform | Result |
|---|---|---|
| Test groups passing in `cargo test --workspace` | Windows | 153 of 153 |

## Follow-up

- Run CI on Windows, Linux and macOS, then mark criterion 5 met and M30 done.
- Making `text::Fonts` usable on other threads: a follow-up of [M06](../overviews/M06-text-and-input.md).
- Documentation examples for every crate: [R01](../overviews/R01-first-release.md).
