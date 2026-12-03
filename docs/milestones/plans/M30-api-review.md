# M30 plan — API review

| Field | Value |
|---|---|
| ID | M30 |
| Status | In progress |
| Overview | [M30 overview](../overviews/M30-api-review.md) |
| Last updated | 2026-12-02 |

## Goal

Bring the public API of every framework crate in line with the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) before the crates are first published.

## Starting point

- **The review of 2026-12-02** checked all 20 crates against the guidelines' [checklist](https://rust-lang.github.io/api-guidelines/checklist.html). It ran `cargo clippy` with extra lints (`missing_debug_implementations`, `missing_errors_doc`, `missing_panics_doc`, `exhaustive_enums`, `fn_params_excessive_bools` and others), and four reviews read the public API crate by crate.
- **What it fixed at once**, because nothing breaks:
  - `Debug` on all 45 public types that lacked it;
  - `# Errors` sections on 47 functions, and `# Panics` on two;
  - `Display` and `Error` for `image::path::PathError`, and `source()` for `GpuError` and `desktop::Error`;
  - `Element::value_in` no longer panics on a backwards or NaN range;
  - `FromStr` for `Date` and `Time`, `BitOr` for `Invalidation`, `Default` for `View`, `Display` for `Paper`, `Display` and `FromStr` for `DockLayout`, and `From` for colour models, `Language` and richtext's `Look`;
  - links that led nowhere, `IMAGE_BUDGET` re-exported, and image docs that left out GIF;
  - an overflow when unpacking a damaged package archive;
  - `repository`, `readme`, `keywords` and `categories` for every crate;
  - [B0018](../../bugs/B0018-large-images-print-from-a-smaller-copy.md), recorded: large images print from the halved GPU copy.
- **What it left** breaks the API. Each finding has an ID, used in the steps below:

  | ID | Finding | Crates |
  |---|---|---|
  | H1 | About 40 functions that only the desktop crate and tests call sit at core's root, and reach every application through `pub use dovetail_core::*`. | core, ui |
  | H2 | `Result<_, String>` in documents (`save_to`, `open_from`, `recover`, `DocumentKind`'s `from_bytes`, `Question::Failed`), package (every public function), print (`PrintOutcome::Failed`), testing (`Picture::from_png`) and desktop (`install`, `print_without_dialog`). | documents, package, print, testing, desktop |
  | H3 | Failure as `bool`: `Clipboard::set_text`, `SystemShell::notify` (a handle even when refused), `FileDialogs::show`, desktop's `install` functions, `single_instance`. | core, desktop |
  | H4 | `desktop::Error` shows winit's error types; `Ended(-1)` is a magic value. `image::Error::Io(String)` drops the `io::Error`. No error enum is `#[non_exhaustive]`. | desktop, image, text |
  | H5 | Public fields with rules that panic when broken: `RichDocument.paragraphs`, docking's `Tabs.panels` and `Node::Split.parts`, `image::Rgba`, `testing::Picture`, `AccessTree.nodes`. | richtext, docking, image, testing, session |
  | H6 | Desktop's `prototype_*` modules are public (only hidden), and `platform/windows_print.rs` uses types from `prototype_print`. | desktop |
  | H7 | Package makes every helper module public. | package |
  | M1 | Types that grow every milestone are not `#[non_exhaustive]`: `PointerEvent`, `WheelEvent`, `KeyEvent`, `DropEvent`, `ShellEvent`, `AccessAction`, `NamedKey`, `ImeEvent`, `ClipFormat`, `Role`, `Element`, `AccessNode`, `AccessKind`, session's `Settings`. | core, session |
  | M2 | `bool` parameters: `TextBuffer` (`new`, `move_left`, `home` and others), richtext's editor (`move_by`, `indent`, `backspace`), `Session::wheel`, `WindowOptions::with_owner`, `SystemIcon::new`, `package_macos`, orientation in four controls, `TaskbarTask`'s `paused` and `failed`. | text, richtext, session, desktop, core, package, controls, commands, documents |
  | M3 | On, off and mixed are spelled four ways (`CheckBox`, `ToggleButton`, `CommandInfo`, richtext's `State`). Controls' properties drift: `on_toggle` and `on_change`, `chosen` and `selected`, `width` as `f32` and as `Size`. | controls, commands, richtext |
  | M4 | Names that clash: `Key` (a list key) next to `KeyCode`; `Tabs`, `Column`, `Toggle`, `Icon` and `Picture` in two or three crates; two `ReadError`s with different fields; three meanings of "fit" at core's root. | core, controls, docking, data, richtext, testing, package |
  | M5 | No point, size or rectangle type: `(f32, f32)` tuples, `LogicalSize` in `f64`, four rectangle shapes, three shapes of RGBA image, `Measure` returning tuples, theme's `*_look()` returning tuples. | core, layout, desktop, render, testing, print, controls, theme |
  | M6 | Handles that can be forged or are raw numbers: `NotificationHandle(pub u64)`, `HostWindow(pub u64)`, `AccessId(pub u64)`, floating stacks as `u64`, panel ids as `String`, the GPU's generation as `u64`. | core, session, docking, render |
  | M7 | About 15 test-only methods on desktop's `Context`, one of which shows `dovetail-session`. `TestUi` and `TestWindows` name the same operations differently. | desktop, testing |
  | M8 | `keep_in_file` for saved windows and docking layouts ignores every read error, and writes failures to `stderr`. | core, docking |
  | M9 | `spawn_task`'s work returns `Option<T>` for "cancelled", and `TaskEnd::Failed(String)`; richtext's `Styles` uses `(Block, bool)`. | core, richtext |
  | M10 | `text::Fonts` hands out `Rc<Font>`, which reaches print. | text, print |
  | M11 | `TextLines` needs the caller to pass back its text; `Tree::mount`, `Session::new` and `open_ui_window` panic unless given a component view; `Commands::define*` panic on a bad shortcut. | layout, session, core, desktop, commands |
  | M12 | `print::write_pdf_with` returns `Option<Vec<u8>>`, and cannot write to an `io::Write`. | print |
  | L | Low-severity renames, listed in step 11. | several |

  The reviews' notes, with file and line for every finding, were kept outside the repository. The table is the record this milestone works from.
- **Who uses the API:** the 20 examples, `examples/guide` and its samples in `docs/guide/` ([M28](M28-guide.md)), `dovetail new`'s template, and the framework's own tests. Nothing outside the repository: the crates are not published (`publish = false`).
- **Milestones still adding API:** M22 and M29 are not started, M23 is in progress, and several others wait only on checks by hand. Their new API follows the checklist from step 1.

## Steps

1. [x] **The checklist first,** in [CONTRIBUTING.md](../../../CONTRIBUTING.md), so that work done during this milestone and in M22, M23 and M29 follows it:
   - errors are types that implement `Error`, never `String` or `bool`, and error enums are `#[non_exhaustive]`;
   - every public type implements `Debug`; every function that returns `Result` has `# Errors`, and every one that can panic on its arguments has `# Panics`;
   - no `bool` parameter where an enum reads better at the call;
   - no public field that holds a rule; types that will grow are `#[non_exhaustive]`;
   - no new names at core's root unless applications use them;
   - one name for one idea, checked against the glossary.
   - Add `missing_debug_implementations` to `[workspace.lints.rust]`, and `clippy::missing_errors_doc` to `[workspace.lints.clippy]`, so CI keeps what the review fixed. `missing_panics_doc` stays off: it reports `expect`s on internal rules that callers cannot break.
   - Done on 2026-12-02. The prototypes allow the two lints, since they are kept only for their reports.
2. [x] **Core's root holds only what applications use (H1):**
   - a `dovetail_core::host` module for the functions that only the desktop crate, session and testing call, and for the host traits (`WindowHost`, `SystemShell`, `NativeMenus`, `FileDialogs`, `Clipboard`);
   - the desktop, session and testing crates import from `host`; the facade does not re-export it at its root;
   - one pattern for installing a host: `set_x(Option<Rc<dyn X>>)`, or `Arc` where another thread wakes the UI thread; `on_open_files` takes `None` to stop, in place of `clear_open_files_handler`; `open_files` becomes `queue_open_files`;
   - the host traits give every method added later a default, and their docs say they change more often than the rest.
   - This goes first because it touches every crate's imports, and the later steps then work against the final paths.
   - Done on 2026-12-02, with one change: `clear_open_files_handler` moved to `host` instead of `on_open_files` taking `None`, since `on_open_files` takes a closure and an `Option` of one reads badly at every call.
3. [x] **Errors (H2, H3, H4, M8, M9, M12),** crate by crate:
   - `DocumentError` (`Io { path, source }` and `Format { path, source }`), and `DocumentKind`'s `from_bytes` returns `Result<T, Box<dyn Error + Send + Sync>>`; `Question::Failed` holds the error;
   - `PackageError`, `PrintError`, and a typed error for `testing::Picture::from_png`;
   - `Result`s in place of `bool` for the clipboard, notifications (`notify` returns `Result<NotificationHandle, ShellError>`), file dialogs, `single_instance` (an enum: first copy, or handed to the running copy) and desktop's `install` functions;
   - `desktop::Error` keeps winit's errors inside it, shown only as `source()`, and gains a variant for work a pumped loop did not do;
   - `image::Error::Io` holds the `io::Error`; `deflate::decompress` gets an error of its own;
   - `keep_in_file` for saved windows and docking layouts reports any read error but a missing file, and reports write failures through the error, not `stderr`;
   - `spawn_task`'s work returns `Result<T, E>`, with cancelling seen through the task's context; `TaskEnd` carries the error;
   - `write_pdf_to(&mut impl Write)` returns `Result<(), PdfError>`, with cancelling as one of its errors; `write_pdf` stays as the short form;
   - every error enum is `#[non_exhaustive]`.
   - Done on 2026-12-02. What was built differs in its names:
     - `DocumentError` has `Save`, `Open` and `Format` variants, so the message says which. `from_bytes` may return any error, or a `String`.
     - The clipboard gives `ClipboardError`, file dialogs `NoDialog`, and notifications `NotifyError`, each with no fields: the systems say nothing more.
     - `single_instance` returns `Instance::First` or `Instance::HandedOver`.
     - Desktop's `install` functions give `InstallError`, and `update_resources` takes `Resource`s in place of tuples.
     - `PackageError` is a kind (`PackageErrorKind`) and a message, as `io::Error` is: the steps are many and their messages are for people. Package's helper modules became private here, not in step 10, and `windows::read_installer` names what the installer needs from them.
     - `keep_in_file` gives `KeepFileError<E>`, shared by saved windows and docking; write failures are kept for `write_error()`, since writing happens long after the call.
     - `TaskEnd<T, E>` has `Done`, `Failed(E)`, `Cancelled` and `Panicked(String)`. Work stops when cancelled with `cx.check()?` or `cx.sleep(..)?`, whose error is `Cancelled`.
     - `print_without_dialog` and testing's `Picture::from_png` give `PrintError` and `dovetail_image::Error`.
   - Left as `bool`, since they say whether something shows, not why it failed: `set_tray`, `open_url` and the printer's `Printer` answers.
4. [x] **Rules kept by the types (H5, M11):**
   - private fields and checking constructors for `RichDocument`'s paragraphs, docking's `Tabs` and `Node::Split`, `image::Rgba` (`Rgba::new` returns a `Result`), `testing::Picture` (whose `at` returns `Option`) and `AccessTree`;
   - a type for a component view, so `Tree::mount`, `Session::new` and `open_ui_window` cannot be given another view; `Session::new` takes its options in a struct;
   - `TextLines` keeps the text it was laid out from, as an `Rc<str>`, and its line methods return `Option`;
   - `Commands::define*` take a `Shortcut`; `full_screen_shortcut()` returns one.
   - Done on 2026-12-02:
     - `Rgba::new` checks that the pixels fit the size (`PixelCountError`); `Rgba::clear` makes a clear one. The fields are read with `width()`, `height()`, `pixels()` and `pixels_mut()`.
     - Docking's `Node::Split` holds a `Split`, made only by `Node::split`, which refuses fewer than two parts and scales the shares to add up to 1. `Tabs::of` refuses no panels.
     - `RichDocument::from_paragraphs` refuses none; `paragraphs_mut` gives a slice, so their number cannot change.
     - testing's `Picture` and `AccessTree` are read through methods; `Picture::at` returns `Option`.
     - `Session::new(root, measure, SessionOptions { title, context, settings })`.
     - `TextLines` keeps its text, and `caret_x`, `selection` and `byte_in_line` take no text and return `Option`.
   - Left, with the reason:
     - A type for a component view: every root is written `ui! { App {} }`, which gives a `View`. A type of its own would make each root `ComponentView::of::<App>(..)`. The check stays at run time, under `# Panics`.
     - `Commands::define*` keep the shortcut as text: there are 110 calls, and `Some("Mod+S")` reads better than a built `Shortcut`. A wrong one panics on the first run, when it is defined.
5. [x] **Types that grow (M1):** `#[non_exhaustive]` on the event types, `Element`, `AccessNode`, `AccessKind` and session's `Settings`, with constructors for what tests build. `Style` and the `*Props` structs stay open, since applications fill them with `..Default::default()`, which `#[non_exhaustive]` forbids.
   - Done on 2026-12-02. The macros build `Element` and props with methods, so they needed no change. New constructors: `KeyEvent::new` and `with_modifiers`, `PointerEvent::new`, `WheelEvent::new` and `DropEvent::new`; other fields are set after. `ImeEvent` and `ShellEvent` became `#[non_exhaustive]` as well.
6. [x] **Geometry types (M5):**
   - `Point`, `Extent` (a size) and `Rect` in core, in logical pixels, as `f32`. Core's `Size` is the layout rule (fixed, fill, fit), so the new size type cannot take that name; see the open decisions.
   - They replace the `(f32, f32)` tuples and the four rectangle shapes in core, layout, session, desktop, render, testing, print and controls. Desktop's `LogicalSize` becomes `Extent`.
   - One image type for read-back pixels: `Painter::read_pixels`, `Context::ui_pixels` and testing's `Picture` return `dovetail_image::Rgba`, or a type built on it.
   - `Measure` returns named structs; theme's `*_look()` return named structs, as `RowLook` already does.
   - This is the largest step. It is done crate by crate, from core outwards, with every example built after each crate.
   - Done on 2026-12-02:
     - The layout rule is now `Length` (`Fit`, `Fixed`, `Fill`), so the new size type is `Size`, not `Extent`. Core has `Point`, `Size` and `Rect`, with `From` to and from `(f32, f32)`. `Rect` moved to core from layout, which re-exports it, and gained `from_corners`, `right`, `bottom`, `centre` and `touches`. The prelude has all three.
     - Public fields and returns are `Point` or `Size`: window places and limits, `Style::offset`, `on_size` and `on_context_menu`, scroll offsets, `Session::cursor`, `Found::centre`, the print canvas, page and setup, and the canvas `Camera` and `SelectionBox`. `Camera::fit` and `SelectionBox::touches` take a `Rect`.
     - Methods that take a place take `impl Into<Point>` or `impl Into<Size>`, so tuples still work: `WindowOptions::with_size` and `with_position`, the test input methods on `Context`, `TestUi` and `TestWindows`, and the print canvas's drawing.
     - Desktop's `LogicalSize` is gone; windows use `Size`, which desktop re-exports. `WindowInfo::to_physical` replaces `LogicalSize::to_physical`.
     - `Painter::read_pixels` and `Context::ui_pixels` return `Rgba`, which gained `colours()` and `at()`. testing's own `Picture` type is gone: its pictures are `Rgba`, re-exported with the `pictures` feature. That also settles the clash with core's `Picture`, so step 8's rename of it to `Screenshot` is not needed.
     - `Measure::text` returns `Size` and `Measure::metrics` a `LineMetrics`. The theme's eleven tuple looks are structs: `ButtonLook`, `DisabledLook`, `ToggleLook`, `TextFieldLook`, `MenuLook`, `TabLook`, `CheckLook`, `SliderLook`, `TooltipLook`, `ColourPickerLook` and `DialogLook`.
   - Left, with the reason:
     - `ScreenRect` stays apart: it is in physical pixels on the whole desktop, not logical pixels in a window.
     - Pairs that are not a place or a size stay tuples: wheel and pan deltas (step 7 looks at the wheel), `Camera::ZOOM_RANGE`, and `Measure::selection`'s left and right edges.
7. [x] **Enums in place of `bool` (M2):** an `Axis` (horizontal, vertical) shared with docking for the controls' orientation; `Direction`, `Step` and `Extend` for text and rich-text editing; a wheel delta in pixels or notches; `WindowOptions::modal()` apart from `with_owner`; a template flag on `SystemIcon` as a method; macOS signing as an enum; one state for `TaskbarTask` (normal, paused, failed); `(Block, bool)` in richtext's `Styles` becomes `Option<Block>`.
   - Done on 2026-12-02:
     - Core's `Axis` (`Horizontal`, `Vertical`) replaces docking's (`Row`, `Column`), which re-exports it. `ButtonGroup`, `CommandGroup` and `Separator` take `axis` in place of `vertical`, and layout's `Scrollbar` has an `axis`.
     - `dovetail-text` has `Direction` (backward, forward in text order), `Step` (character, word), `Extend` (move, select) and `Visual` (left, right on the screen). `TextBuffer::move_by` replaces `move_left` and `move_right`; `set_caret`, `move_visually`, `home`, `end`, `backspace` and `delete` take them, and so do the rich-text editor's `move_by`, `backspace` and `delete_forward`. `Extend::with_shift` and `Step::word_if` turn a key's modifiers into them.
     - `WheelEvent::source` is a `WheelSource` (`Smooth`, `Notches`) in place of `steps`, and `Session::wheel` takes one.
     - `WindowOptions::modal()` is apart from `with_owner`.
     - `SystemIcon::new` takes only the drawing; `template()` makes it a template and `is_template()` reads it.
     - `package_macos` takes a `Signing` (`Sign`, `Unsigned`).
     - `TaskbarTask` takes a `TaskState` (`Normal`, `Paused`, `Failed`).
     - Richtext's `Styles::block` and `Styles::align` are `Option`s, `Some` when every paragraph is the same.
   - Left, with the reason: `TextBuffer::new`'s `multiline` and `home` and `end`'s `whole` stay `bool`s. They are not in the findings, and each reads plainly at its few calls.
8. [x] **One word for one idea (M3, M4):**
   - `CheckState` (off, on, mixed) in core, used by `CheckBox`, `ToggleButton`, `GroupButton`, `CommandInfo` and rich text;
   - the controls' properties agree: `value` and `on_change` for what a control holds, `selected` for a choice, and `Size` for widths;
   - renames: `Key` to `ViewKey`; docking's `Tabs` to `TabStack`; data's `Column` to `TableColumn`; richtext's `Toggle` to `StyleToggle`; testing's `Picture` to `Screenshot`; package's `icons::Picture` to `IconSource`; the two `ReadError`s to `LayoutReadError` and `RichTextReadError`, with the same fields; "fit" as methods on `SavedWindow` and `Fit`;
   - `TestUi` and `TestWindows` use the same names for the same operations; `TestUi::with` becomes `with_options`.
   - Each rename is added to the glossary where the word is new.
   - Done on 2026-12-02:
     - Core has `CheckState` (`Off`, `On`, `Mixed`), with `From<bool>` and `with` to combine parts. `CheckBox` and `ToggleButton` take `value`, a `CheckState` or a `bool`, in place of `checked` or `on` and `mixed`. `CommandInfo::state` is an `Option<CheckState>` in place of `on` and `mixed`. Richtext's `Styles` use it, and its `State` is gone.
     - `Toggle` takes `value` in place of `on`; `ButtonGroup` takes `selected` in place of `chosen`; `Collapsible` calls `on_change` in place of `on_toggle`.
     - `Length` takes an `f32` through `From`, as a fixed length. `TextField`'s `width` is a `Length`, and so the data views' and `Image`'s widths and heights take a plain number too.
     - Renamed: `Key` to `ViewKey`; docking's `Tabs` to `TabStack` (the `Node::Tabs` and `Place::Tabs` variants keep their names); data's `Column` to `TableColumn`; richtext's `Toggle` to `StyleToggle`; docking's `ReadError` to `LayoutReadError` and richtext's to `RichTextReadError`.
     - `fit` is `SavedWindow::fit`, and `fit_rect` is `Fit::place`, which takes a `Size` and a `Rect`.
     - `TestUi` uses `TestWindows`' names: `with_options`, `set_size` (taking a `Size`), `close`, `set_state`, `window_titled`, `pointer_down` and `pointer_up`. `move_window` is `set_place`. `TestWindows::move_to` is `set_position`, as `TestUi::move_to` moves the pointer.
     - Testing's `Picture` and package's `icons::Picture` were already gone in step 5, so `Screenshot` and `IconSource` were not needed.
   - Left, with the reason:
     - `GroupButton` keeps its `mixed` flag. Whether a button is on comes from the group's `selected`, so a `CheckState` there would say it twice.
     - `Slider`, `NumberField`, `Select`, `ProgressBar` and `PropertyGrid` keep `f32` widths. They work out where things go from the width in pixels, which a `Length::Fill` does not give them. A plain number reads the same at every call.
9. [x] **Handles (M6):** private fields for `NotificationHandle`, `HostWindow` and `AccessId`, used everywhere in place of raw `u64`s; `FloatingId`, `PanelId` (checked when made, in place of `valid_panel_id`) and `GpuGeneration`.
   - Done on 2026-12-02:
     - `NotificationHandle`, `HostWindow` and `AccessId` have private fields, and `number()` reads each. A host makes a window's name with `HostWindow::unique()`, and a clicked notification's handle with `NotificationHandle::from_number`. `SystemShell`, `ShellEvent`, `MemoryShell` and `notifications_waiting` use `NotificationHandle` in place of `u64`.
     - Docking has `FloatingId`, which only the layout makes, for floating stacks.
     - Docking's `PanelId` is checked when made: `PanelId::new` returns a `PanelIdError` for text that cannot be one. `PanelInfo::id` is a `PanelId`, and `PanelInfo::new` panics on a bad id, as ids there are written in the program. `valid_panel_id` is no longer public.
     - Render's `GpuGeneration` names a GPU device: `Gpu::generation`, `Gpu::replacing` and `CanvasFrame::generation` use it, and `replacements()` gives the count. The desktop's `gpu_generation` is `None` before a window opens.
   - Left, with the reason: tab stacks and `DraggedPanel` keep panel ids as `String`s. They come from the saved layout, which is checked when it is read, and only name panels that the dock looks up.
10. [x] **What is not lasting (H6, H7, M7, M10):**
    - the types `windows_print` uses move out of `prototype_print` into the platform code, and the `prototype_*` modules and the `prototype_package` alias become private;
    - package's helper modules become `pub(crate)`, and what the `dovetail` command needs is named on purpose;
    - desktop's test-only `Context` methods move behind a `testing` feature that `dovetail-testing`'s `windows` feature turns on;
    - `Fonts` hands out `Font`, which is cheap to clone, in place of `Rc<Font>`. Making `Fonts` itself usable on other threads is left out (see the overview).
    - Done on 2026-12-02:
      - Desktop's `prototype_*` modules and the `prototype_package` alias are there only with a new `prototypes` feature, which only the prototypes turn on. The Windows printer's page types moved into `platform/print_items.rs`. Platform code that only the prototypes use is behind the feature too, so it is not built for applications.
      - Package's `identity`, `tools` and `windows` modules are private. `Identity::read`, `run_tool`, `run_hdiutil` and `has_tool` are what the `dovetail` command and the package check use, and `package::installer` holds what the Windows installer program runs. `check_linux_install`, a copy of the prototype's that nothing used, is gone.
      - Desktop's `Context` methods that act as the user would (`click`, `key`, `pointer`, `pointer_button`, `pointer_leave`, `wheel`, `wheel_steps`, `ime`, `ime_allowed`, `caret_blink`, `focused_element`, `scrollbars`, `ui_pixels` and `window_origin`) are there only with its `testing` feature. `dovetail-testing`'s `windows` feature turns it on, and the facade has a `testing` feature for the examples whose self-tests call them directly.
      - `Font` keeps what it read behind an `Arc`, so cloning it is cheap, and `Fonts` hands out `Font` in place of `Rc<Font>`. `Font::same_as` and `WeakFont` let printing keep one print font for each font without keeping it alive.
11. [x] **The low-severity findings (L).** Taken, since each is a small rename or a trait:
    - `Weekday::from_monday` becomes `days_from_monday`; `Time::hour12` returns a `Meridiem`; `days_in_month` returns `Option`;
    - `TestUi::session` becomes `session_mut`, with a `session` that borrows; testing's `command()` becomes a `Modifiers` constant;
    - `Selection::key` becomes `handle_key`; richtext's `set_block` becomes `toggle_block`; `Choose::None` becomes `Plain`;
    - `GroupButton`'s `Default` is enabled; `CloseGuard` loses `Default`; `Shortcut::label` goes, since `Display` does the same;
    - text's `Lb` becomes `LineBreakClass`; image's `path::P` and `Seg` become `Point` and `Segment`;
    - richtext's converters become methods on `RichDocument`; `recent_files_menu` becomes `RecentFiles::menu`;
    - `encode_gif` returns a `Result`; `From<F>` for core's `KeyHandler`, `PointerHandler` and `DropHandler`.
    - Done on 2026-12-02, with these details:
      - `Time::hour12` returns the hour and a `Meridiem`, `Am` or `Pm`, whose `label` gives the text. `days_in_month` is `None` for a month that is not 1 to 12.
      - The constant is `Modifiers::COMMAND`: Ctrl, or Cmd on macOS. The copies of `command()` in tests and examples use it too.
      - `CloseGuard::new` says why there is no `Default`: each call makes a different guard.
      - The generated line-break tables still name the class `Lb`. `line.rs` aliases `LineBreakClass` to it, so the tables are not edited by hand (D0014).
      - Printing has its own `Point` and `Segment`, so it imports the path's as `PathPoint` and `PathSegment`.
      - The converters are `RichDocument::to_html`, `from_html`, `to_markdown`, `from_markdown`, `to_native`, `from_native`, `to_rtf` and `from_rtf`.
      - `encode_gif` returns `TooManyColours`, with the frame's place, when a frame has more than 255 colours.

    Left, with the reason:
    - `dovetail::core`, next to std's `core`: generated code and applications already use the path, and the glob makes it rarely needed;
    - `Element`'s builder methods next to its fields: `#[non_exhaustive]` (step 5) stops the fields being used to build one, so only the methods remain for that.
12. [x] **A decision record** saying that wgpu is a public dependency of `dovetail-render` and the facade, so upgrading it is a breaking release. Types from wgpu stay only where canvases need them; `Gpu::recover` and `WindowSurface::raw` take or give Dovetail's own types.
    - Done on 2026-12-02: [D0036](../../decisions/D0036-wgpu-public-dependency.md), accepted on 2026-12-03. `Gpu::recover` takes a `WindowSurface`, and `WindowSurface::raw`, which nothing used, is gone.
13. [x] **Examples, guide and template,** after each step, not at the end: the 20 examples, `examples/guide`, then `GUIDE_SAMPLES=write cargo test -p example-guide --test samples` and a read of the text around each changed sample, and `dovetail new`'s template.
    - Done on 2026-12-02. The examples and guide chapters were changed with each step, and the samples copied again after it. Every example's and chapter's `--self-test` passes on Windows. `dovetail new`'s template used none of the changed names; the new-project test builds and tests a project made from it.
14. [x] **Writing it down:** `crates.md` for the `host` module and the `testing` feature, the glossary, `AGENTS.md` if a rule holds across milestones, and the report.
    - Done on 2026-12-02: `crates.md` has the `host` module, the `testing` and `prototypes` features and D0036; the glossary has `Axis`, `Length`, `Point`, `Rect` and `Size`; and the [report](../reports/M30-api-review.md) is written. `AGENTS.md` needed nothing: the checklist is in CONTRIBUTING.md.
    - **Follow-ups:**
      - Run CI on Windows, Linux and macOS, then mark the fifth criterion met and M30 done.

## Prototypes and open decisions

- **The size type's name.** Core's `Size` is the layout rule (fit, fixed, fill), used 344 times in 65 files. Either the new type takes another name (`Extent`), or the rule is renamed and the new type is `Size`.
  - Decided on 2026-12-02: the rule becomes `Length` and the new type is `Size`, as in iced, so the names are familiar to Rust developers. Step 6 uses these names where it says `Extent`.
- **`#[non_exhaustive]` and the `ui!` macro.** `ui!` and `#[component]` generate code in the application's crate. If that code builds any of the types in step 5 with a struct literal, it stops compiling. Check what the macros generate before step 5; give them constructors if needed.
- **Where `CheckState` lives.** Core, so that controls, commands and rich text share it without depending on one another. No decision record: it adds no dependency.
- **A decision record for the error types?** No: errors use only the standard library. The wgpu record (step 12) is the only one this milestone needs.
- **Deprecation.** None: nothing is published, so old names are removed, not kept with `#[deprecated]`.
- **The renames in step 8** were agreed on 2026-12-02 as listed, with `CheckState` in core and the controls' properties as `value`, `selected` and `on_change`.
- **Pace.** Agreed on 2026-12-02: the steps are done one after another without stopping, and committed together at the end. No other work was in flight, so steps 2 and 6 are done in their turn.

## Risks

- **Churn across every example and the guide.** Each step changes many files. Steps are done crate by crate, with the workspace, the self-tests and the samples test passing after each, and committed apart, so CI finds a broken system early.
- **Other milestones in progress.** M23 is in progress, and M22 and M29 will start. Their branches will conflict with steps 2 and 6. Steps 2 and 6 are done when no other milestone has unmerged work, and the checklist (step 1) goes first so new code needs no second pass.
- **The guide's text going stale.** The samples test catches code; the words around a changed sample are read again by hand at each step.
- **The milestone growing.** The table above is the scope. A finding made while working goes to the follow-ups in step 14, not into the work, unless it blocks a step.

## Testing

- **After every step:** `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and every example's `--self-test`; after a change to platform code, `cargo clippy -p dovetail-desktop` for macOS and Linux as well.
- **The new lints** (step 1) keep `Debug` and `# Errors` from coming back.
- **Tests for the new behaviour:** each new error type has a test that its message names the cause and that `source()` gives the error inside; each checking constructor has a test that it refuses bad input; `TextLines` and `Rgba` have tests that they cannot be given mismatched data.
- **CI** on Windows, Linux and macOS for each commit.
- **No checks by hand** are needed beyond running the examples once on each system at the end: the milestone changes names and types, not what applications do.

## Done when

Copied from the overview.

1. Core's root, and so the facade's, holds no function or trait that only the desktop crate or tests use.
2. No public function in the framework crates reports failure as `String` or `bool`, and every error enum is `#[non_exhaustive]`.
3. No public field holds a rule whose breaking makes the framework panic, and the event types, `Element` and `AccessNode` are `#[non_exhaustive]`.
4. The breaking findings of the 2026-12-02 review are each fixed, or recorded in the plan with the reason they were left.
5. The examples, their self-tests and the guide's samples pass on Windows, Linux and macOS.
6. CONTRIBUTING.md has the checklist for new public API.
