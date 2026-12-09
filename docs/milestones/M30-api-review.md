# M30 — API review

| Field | Value |
|---|---|
| ID | M30 |
| Status | Done |
| Depends on | M28 |
| Last updated | 2026-12-09 |

## Summary

Brought the public API of every framework crate in line with the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) before the crates are first published. Breaking changes are cheap before [R01](R01-first-release.md) and costly after it. The lasting rules for new public API are in [CONTRIBUTING.md](../../CONTRIBUTING.md#new-public-api).

## Scope

- **In:** a `host` module, so core's root (and the facade's, through `pub use dovetail_core::*`) holds only what applications use.
- **In:** error types in place of `String` and `bool`; `#[non_exhaustive]` error enums.
- **In:** private fields with checking constructors where a field holds a rule.
- **In:** `#[non_exhaustive]` on types that grow, with constructors for tests.
- **In:** enums in place of `bool` parameters; one name for one idea; geometry types; handles that cannot be forged.
- **In:** prototype and test-only API behind features; package helpers private.
- **In:** a decision that wgpu is a public dependency; the checklist in CONTRIBUTING.md.
- **Out:** documentation examples for every crate: [R01](R01-first-release.md).
- **Out:** making `text::Fonts` usable on other threads: a follow-up of [M06](M06-text-and-input.md).
- **Out:** large images printing from a smaller copy ([#33](https://github.com/obsidianreachltd/dovetail-ui/issues/33)): [M24](M24-printing.md).
- **Out:** the compatibility policy and the order of publishing: [R01](R01-first-release.md).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Core's root, and so the facade's, holds no function or trait that only the desktop crate or tests use. | Met | `dovetail_core::host`; recorded in `crates.md` |
| 2 | No public function in the framework crates reports failure as `String` or `bool`, and every error enum is `#[non_exhaustive]`. | Met | Error types listed under Built; exceptions under Notes |
| 3 | No public field holds a rule whose breaking makes the framework panic, and the event types, `Element` and `AccessNode` are `#[non_exhaustive]`. | Met | Checking constructors and their tests |
| 4 | The breaking findings of the 2026-12-02 review are each fixed, or recorded in the plan with the reason they were left. | Met | Fixed; those left are under Notes |
| 5 | The examples, their self-tests and the guide's samples pass on Windows, Linux and macOS. | Met | CI on all three systems, commit `3a2f045`; every self-test on Windows |
| 6 | CONTRIBUTING.md has the checklist for new public API. | Met | [CONTRIBUTING.md](../../CONTRIBUTING.md#new-public-api) |

## Decisions

### D0036 — wgpu is a public dependency of dovetail-render and the facade (Accepted, 2026-12-03)

- **Decision:** wgpu is a public dependency of `dovetail-render` and `dovetail-ui`, on purpose. Upgrading wgpu is a breaking release of both.
- **Why:** canvases draw with wgpu's device, queue and frame, so wgpu's types are in Dovetail's API whatever we do.
- **Consequences:**
  - wgpu's types appear only where a canvas needs them: the device, the queue, the adapter's facts, `CanvasFrame`, and the texture format;
  - they are re-exported, so an application uses `dovetail::render::wgpu` and never names a wgpu version of its own;
  - everywhere else Dovetail's own types are used. `Gpu::recover` takes a `WindowSurface`; `WindowSurface::raw` is gone;
  - new public functions in the render crate take and give Dovetail's types unless a canvas needs wgpu's;
  - each wgpu upgrade's release notes say it breaks; wgpu is still upgraded only as a planned step with winit and AccessKit.
- **Rejected:** hiding wgpu behind Dovetail's own drawing API (canvases would lose wgpu's power, and Dovetail would wrap most of it). Letting applications bring their own wgpu (two versions cannot share a device).

Settled while working, without IDs:

- **Size type's name:** core's layout rule is `Length` (`Fit`, `Fixed`, `Fill`), and the new size type is `Size`, as in iced.
- **`CheckState` lives in core,** so controls, commands and rich text share it without depending on one another.
- **No deprecation:** nothing was published, so old names were removed, not kept with `#[deprecated]`. After R01 this no longer holds.

## Built

- **Lints:** `missing_debug_implementations` in `[workspace.lints.rust]` and `clippy::missing_errors_doc` in `[workspace.lints.clippy]` (root `Cargo.toml`). Prototypes allow both. `missing_panics_doc` stays off: it reports `expect`s on internal rules callers cannot break.
- **`dovetail_core::host`:** host traits (`WindowHost`, `SystemShell`, `NativeMenus`, `FileDialogs`, `Clipboard`) and functions only the desktop, session and testing call. Not re-exported at the facade's root. Hosts install with `set_x(Option<Rc<dyn X>>)`, or `Arc` where another thread wakes the UI thread. Host trait methods added later get a default.
- **Error types:** `DocumentError` (`Save`, `Open`, `Format`), `PackageError` (with `PackageErrorKind`), `PrintError`, `PdfError`, `InstallError`, `ClipboardError`, `NotifyError`, `NoDialog`, `KeepFileError<E>` (write failures through `write_error()`), `PixelCountError`, `PanelIdError`, `TooManyColours`. `desktop::Error` keeps winit's errors behind `source()`; `image::Error::Io` keeps the `io::Error`.
- **Results in place of flags:** `single_instance` returns `Instance::First` or `Instance::HandedOver`. `TaskEnd<T, E>` has `Done`, `Failed(E)`, `Cancelled`, `Panicked(String)`; work stops with `cx.check()?` or `cx.sleep(..)?`. `write_pdf_to(&mut impl Write)` returns `Result<(), PdfError>`. `DocumentKind::from_bytes` may return any error.
- **Checking constructors:** `Rgba::new` (returns `Result`), `Rgba::clear`, `width()`/`height()`/`pixels()`/`pixels_mut()`. Docking's `Node::split` (two or more parts, shares scaled to 1) and `Tabs::of` (refuses none). `RichDocument::from_paragraphs`. testing's `AccessTree` read through methods. `TextLines` keeps its text as `Rc<str>`; `caret_x`, `selection`, `byte_in_line` take no text and return `Option`. `Session::new(root, measure, SessionOptions { .. })`.
- **`#[non_exhaustive]`:** event types (`PointerEvent`, `WheelEvent`, `KeyEvent`, `DropEvent`, `ShellEvent`, `AccessAction`, `NamedKey`, `ImeEvent`, `ClipFormat`, `Role`), `Element`, `AccessNode`, `AccessKind`, session's `Settings`. Constructors: `KeyEvent::new`, `with_modifiers`, `PointerEvent::new`, `WheelEvent::new`, `DropEvent::new`.
- **Geometry in core:** `Point`, `Size`, `Rect` (logical pixels, `f32`, `From` tuples; `from_corners`, `right`, `bottom`, `centre`, `touches`), in the prelude. Methods take `impl Into<Point>`/`impl Into<Size>`. `Painter::read_pixels` and `Context::ui_pixels` return `Rgba` (with `colours()`, `at()`). `Measure::text` returns `Size`, `Measure::metrics` a `LineMetrics`. Theme looks are structs (`ButtonLook`, `ToggleLook`, `TextFieldLook` and eight more). `WindowInfo::to_physical`.
- **Enums for `bool`:** core's `Axis` (docking re-exports it; `ButtonGroup`, `CommandGroup`, `Separator`, `Scrollbar` take `axis`). Text's `Direction`, `Step`, `Extend`, `Visual`, with `Extend::with_shift` and `Step::word_if`; `TextBuffer::move_by`. `WheelSource` (`Smooth`, `Notches`). `WindowOptions::modal()`. `SystemIcon::template()`. `Signing` (`Sign`, `Unsigned`) for `package_macos`. `TaskState` (`Normal`, `Paused`, `Failed`). `Meridiem` for `Time::hour12`.
- **One name:** `CheckState` (`Off`, `On`, `Mixed`, `From<bool>`) for `CheckBox`, `ToggleButton`, `CommandInfo::state`, rich text. Controls use `value`, `selected`, `on_change`. Renames: `ViewKey`, `TabStack`, `TableColumn`, `StyleToggle`, `LayoutReadError`, `RichTextReadError`, `LineBreakClass` (an alias of the generated `Lb`), `SavedWindow::fit`, `Fit::place`, `Modifiers::COMMAND`, `RecentFiles::menu`, `RichDocument::to_html`/`from_html` and the other converters. `TestUi` and `TestWindows` share names (`with_options`, `set_size`, `close`, `set_state`, `window_titled`, `pointer_down`, `pointer_up`, `set_place`, `set_position`).
- **Handles:** private fields with `number()` for `NotificationHandle` (`from_number`), `HostWindow` (`unique()`), `AccessId`. Docking's `FloatingId` and `PanelId::new`. Render's `GpuGeneration` (`Gpu::generation`, `CanvasFrame::generation`, `replacements()`).
- **Features:** desktop's `prototypes` feature holds the `prototype_*` modules (Windows printer types moved to `platform/print_items.rs`). Desktop's `testing` feature holds `Context`'s input methods (`click`, `key`, `pointer`, `wheel`, `ime`, `ui_pixels` and others); `dovetail-testing`'s `windows` feature and the facade's `testing` feature turn it on. Package's `identity`, `tools`, `windows` modules are private; `package::installer` holds what the Windows installer runs.
- **Text:** `Font` keeps its data behind an `Arc`; `Fonts` hands out `Font`. `Font::same_as` and `WeakFont` for printing.
- **Docs:** `crates.md` (the `host` module, `testing` and `prototypes` features, D0036); glossary entries `Axis`, `Length`, `Point`, `Rect`, `Size`.

## Left to do

Nothing.

## Notes

- **Kept as `bool`, on purpose:** `set_tray`, `open_url` and the printer's `Printer` answers say whether something shows, not why it failed. `TextBuffer::new`'s `multiline`, `home` and `end`'s `whole` read plainly at their few calls.
- **Left open, on purpose:** `Style` and the `*Props` structs are not `#[non_exhaustive]`, since applications fill them with `..Default::default()`. `Element`'s fields stay public to read; `#[non_exhaustive]` means only its builder methods make one.
- **Left, with the reason:**
  - no type for a component view: every root is `ui! { App {} }`, a `View`. `Tree::mount`, `Session::new` and `open_ui_window` check at run time, under `# Panics`;
  - `Commands::define*` keep shortcuts as text (`Some("Mod+S")`, 110 calls); a wrong one panics when defined;
  - `ScreenRect` stays apart: physical pixels on the whole desktop;
  - pairs that are not a place or size stay tuples: wheel and pan deltas, `Camera::ZOOM_RANGE`, `Measure::selection`'s edges;
  - `GroupButton` keeps its `mixed` flag, since the group's `selected` says whether it is on;
  - `Slider`, `NumberField`, `Select`, `ProgressBar` and `PropertyGrid` keep `f32` widths: they need pixels, which `Length::Fill` does not give;
  - tab stacks and `DraggedPanel` keep panel ids as `String`s, checked when the saved layout is read;
  - `PanelInfo::new` panics on a bad id, since ids there are written in the program;
  - `dovetail::core` sits next to std's `core`: generated code already uses the path;
  - `CloseGuard` has no `Default` (clippy's `new_without_default` is allowed): each call makes a different guard.

## Follow-up

- Making `text::Fonts` usable on other threads: [M06](M06-text-and-input.md).
- Documentation examples for every published crate: [R01](R01-first-release.md).
