# Crates

## Candidate package map

This is a list of possible packages, not a commitment. The first release uses the smallest subset that works.

| Package | Responsibility |
|---|---|
| `dovetail-ui` (library `dovetail`) | Small facade and common re-exports ([D0006](../decisions/D0006-facade-crate-name.md)) |
| `dovetail-core` | Component contracts, identity, events, reactive state |
| `dovetail-macros` | Declarative syntax and component expansion |
| `dovetail-layout` | Sizing, alignment, layout primitives, scrolling and scrollbars |
| `dovetail-session` | One window's component tree, layout, focus and input, with no window ([D0027](../decisions/D0027-testing-foundations.md)) |
| `dovetail-testing` | Tests for applications: find elements, send input through the window, and move time, with no window or GPU ([D0027](../decisions/D0027-testing-foundations.md)) |
| `dovetail-render` | Rendering interfaces and GPU integration |
| `dovetail-desktop` | Windows, event loop, input, platform integration |
| `dovetail-controls` | Buttons, toggles, check boxes, radio buttons, drop-downs, number fields, sliders, tooltips, tabs, indicators |
| `dovetail-text` | Text, selection, editing |
| `dovetail-data` | Lists, trees and tables that make only the rows in sight, selection, and a property grid |
| `dovetail-image` | PNG, JPEG and GIF decoding, GIF and APNG animation, icons from SVG outlines, and Dovetail's icon set |
| `dovetail-docking` | Dockable panels, tabs, split views |
| `dovetail-commands` | Commands, shortcuts, menus, context menus, command search, the tray icon |
| `dovetail-documents` | Document lifecycle, saving, recovery, a task's progress and a count on the taskbar |
| `dovetail-richtext` | Rich text: a model of styled paragraphs, a view, an editor, a formatting toolbar, and Markdown, HTML and RTF ([D0031](../decisions/D0031-rich-text.md)) |
| `dovetail-theme` | Styling contracts and theme support |
| `dovetail-locale` | Localisation: messages in Fluent's format with plurals and placeholders, numbers and dates in the user's format, and the locale in the tree, from the Unicode CLDR's data ([D0037](../decisions/D0037-localisation.md)) |
| `dovetail-print` | Printing: pages as drawing commands, PDF output, the printer host, a print preview, and Print, Page Setup and Save as PDF ([D0034](../decisions/D0034-printing.md)) |
| `dovetail-package` | Packaging: an application's identity, icons, Windows resources and installer, macOS bundles and Linux archives ([D0035](../decisions/D0035-packaging.md)) |
| `dovetail-cli` | Project creation, development, build orchestration and packaging (installs the `dovetail` command and the Windows installer program) |

## First subset

[M00](../milestones/overviews/M00-workspace-foundation.md) creates only the crates in the [repository layout](overview.md#repository-layout): `dovetail-ui`, `dovetail-core`, `dovetail-macros`, `dovetail-layout`, `dovetail-render`, `dovetail-desktop`, `dovetail-controls` and `dovetail-cli`.

The other packages are added in the milestone that first needs them. Each addition is recorded in that milestone's report.

## Dependency graph

An arrow means "depends on".

```text
dovetail-ui (facade) ──► dovetail-controls ──► dovetail-core
        ├──► dovetail-desktop ──► dovetail-render ──► dovetail-layout ──► dovetail-core
        │            └──► dovetail-session ──► dovetail-layout
        ├──► dovetail-macros  (procedural macros, no runtime dependencies)
        └──► dovetail-core

dovetail-cli ──► dovetail-package ──► dovetail-desktop, dovetail-image
        └──► dovetail-ui  (the installer program's window)
```

External foundations:

- `dovetail-desktop` uses winit and AccessKit (`accesskit_winit`, [D0015](../decisions/D0015-accesskit-winit-adapter.md)). `dovetail-core` describes roles, names and states in its own types, so it keeps no dependencies.
- `dovetail-render` uses wgpu, and re-exports it (`dovetail::render::wgpu`) so canvases draw with exactly the version Dovetail pins (M09).
- From M04, `dovetail-render` also depends on `dovetail-layout`, because it paints the boxes that layout places.
- `dovetail-controls` does not depend on `dovetail-layout`: controls make elements, and layout places them. Only its tests use layout. Rust 1.100's check for unused dependencies found this, and that docking no longer used controls, on 2026-11-25.
- From M06, `dovetail-text` (fonts, rasterising, fallback and shaping) depends on nothing, and `dovetail-render` uses it to draw and measure text.
- From M06, `dovetail-controls` also depends on `dovetail-text`, for `TextField`'s text model (`TextBuffer`) and for moving the caret between lines.
- From M14, `dovetail-theme` depends on `dovetail-core` and `dovetail-macros`, and the facade re-exports it as `dovetail::theme`. `dovetail-controls`, `dovetail-commands`, `dovetail-docking` and `dovetail-documents` depend on it. The theme reaches the desktop and the painter through `Element::window_style`, so it does not depend on them.
- From M11, `dovetail-documents` depends on `dovetail-core`, `dovetail-controls`, `dovetail-commands` and `dovetail-macros`, and the facade re-exports it as `dovetail::documents`. File dialogs come through `dovetail-core`'s `FileDialogs` host, and window titles and close requests through elements, so the documents crate does not depend on the desktop crate either.
- From M10, `dovetail-docking` depends on `dovetail-core`, `dovetail-macros` and, from M14, `dovetail-theme`, and the facade re-exports it as `dovetail::docking`. Floating windows are opened through `dovetail-core`'s window host, which `dovetail-desktop` installs, so the docking crate does not depend on the desktop crate either.
- From M16, `dovetail-data` depends on `dovetail-core`, `dovetail-controls`, `dovetail-commands` (for `History`, D0022), `dovetail-macros` and `dovetail-theme`, and the facade re-exports it as `dovetail::data`. It learns where its views are scrolled to through `Element::on_scroll`, so it does not depend on the layout or desktop crates either.
- From M17, `dovetail-image` (decoders, animation, icons, the icon set: D0024) depends only on `dovetail-core`, for `Picture` and `View`. The facade re-exports it as `dovetail::image`. `dovetail-render` uses it to draw pictures, and `dovetail-controls`, `dovetail-commands` and `dovetail-data` use it for icons. Core knows a picture only by its size, fit, colour and label; what it draws is a value only the renderer opens.
- From M20, `dovetail-session` depends on `dovetail-core` and `dovetail-layout` only, with no winit, wgpu or AccessKit ([D0027](../decisions/D0027-testing-foundations.md)). It holds what `dovetail-desktop` used to keep for each window: the component tree, layout, focus, hover, presses, scroll bars, the caret blink, and size and scroll reports. `dovetail-desktop` depends on it and gives each window a `Session`. The facade does not re-export it: tests reach it through `dovetail-testing`.
- From M20, `dovetail-testing` depends on `dovetail-core`, `dovetail-layout` and `dovetail-session`. Applications add it as a dev-dependency; the facade does not re-export it, so test code stays out of applications ([D0027](../decisions/D0027-testing-foundations.md)). Its `pictures` feature adds `dovetail-render` and `dovetail-image`, to compare pictures, and its `windows` feature adds `dovetail-desktop`, for real-window tests (D0026). `dovetail-controls` and, from M32, `dovetail-docking` and `dovetail-data` use it in their tests, and the counter and form examples in their self-tests. No framework package depends on it outside its tests.
- From M19, `dovetail-core` holds top-level windows as components (`Window`), their states and size limits, the list of open windows, the monitors with their work areas, saved places and states as text (`SavedWindows`), and the function that fits a saved window onto the monitors there are, with only the standard library ([D0029](../decisions/D0029-window-management.md)). `dovetail-desktop` opens the windows with winit, reads each monitor's work area and makes modal windows belong to their owners in its platform code, blocks a modal window's owner, and runs applications from a root tree with `run_windows`. `dovetail-testing`'s `TestUi` has a window host of its own, so headless tests open, look inside and close windows. `dovetail-docking` shows its floating windows as `Window`s, and `dovetail-commands` has the full-screen command.
- From M26, `dovetail-layout` depends on `dovetail-text` too, to break lines where Unicode allows and to put each line's pieces in visual order ([D0031](../decisions/D0031-rich-text.md)). Layout keeps each text box's lines, and painting, the caret, hit tests and the AccessKit tree read them. `dovetail-core` holds the spans and paragraph styles an element gives its text (`RichText`), the clipboard's HTML and RTF formats, and a hook that opens web addresses, which `dovetail-desktop` installs.
- From M26, `dovetail-richtext` depends on `dovetail-core`, `dovetail-commands` (for `History` and the formatting commands), `dovetail-controls`, `dovetail-image`, `dovetail-macros`, `dovetail-text` and `dovetail-theme`, and the facade re-exports it as `dovetail::richtext`. A whole document is one text box, so it needs neither layout nor the desktop crate.
- From M18, `dovetail-core` holds the system's settings (`SystemSettings`), frame requests and animated values (`use_animated`, `Transition`, `Animate`), with only the standard library ([D0028](../decisions/D0028-system-settings-and-animation.md)). `dovetail-desktop` reads the settings on each system and passes the session its share. `dovetail-layout` works out `Style::offset` and `Style::opacity`, and `dovetail-render` multiplies alpha by each box's opacity. `dovetail-theme` scales its text by the text scale, fades its colours, and has a `motion` group for the controls' transitions.
- From M24, `dovetail-print` depends on `dovetail-core`, `dovetail-layout` (to lay views out on pages), `dovetail-text`, `dovetail-image` (paths, the rasteriser and deflate), `dovetail-controls`, `dovetail-commands`, `dovetail-macros` and `dovetail-theme`, and the facade re-exports it as `dovetail::print` ([D0034](../decisions/D0034-printing.md)). It holds the `Printer` host, installed for each thread. `dovetail-desktop` depends on it, to install the system's printer: GDI on Windows, PDFKit on macOS and the printing portal elsewhere. It does not depend on `dovetail-render`: pages are drawn as vectors, and the preview on the CPU.
- From M27, `dovetail-package` depends on `dovetail-image` (icons, PNG and deflate) and `dovetail-desktop` (the registry, shortcuts and resources on Windows, in its `install` module), and the facade re-exports it as `dovetail::package` ([D0035](../decisions/D0035-packaging.md)). `dovetail-cli` depends on it and on `dovetail-ui`, for the installer program's window, so the command is no longer stand-alone: it links the framework. `dovetail-core` holds the run-time `Identity` and the `identity!` macro, with only the standard library.
- From M22, `dovetail-locale` depends on `dovetail-core` and `dovetail-macros` only, and the facade re-exports it as `dovetail::locale` ([D0037](../decisions/D0037-localisation.md)). Its plural rules, number and date formats and directions are tables generated from the Unicode CLDR by `tools/cldr-gen`. The macros crate reads message files at build time, for `messages!` and `tr!`'s checks. `dovetail-core` holds `Locale`, `LayoutDirection` and the system's two locales in `SystemSettings`, with only the standard library, so layout and the desktop can read the direction without depending on the new package. Core has no data to say which languages run right to left: `dovetail-session` asks `dovetail-locale` for the window's direction and gives it to layout, and `Localised` provides one for what is inside it. The packages that show words (controls, commands, data, docking, documents, print, rich text and the session) depend on it for their messages, and the installer in `dovetail-cli` reaches it through the facade.
- From M21, `dovetail-core` holds files dragged from the system (`DroppedFiles`), the command line (`args`), the queue of files the system asks an application to open (`on_open_files`), `settings_dir`, and a hook for the system's recent list, with only the standard library ([D0032](../decisions/D0032-files-from-the-system.md)). `dovetail-desktop` turns system drops into drags, keeps one running copy (`single_instance`), and installs the recent-list hook. `dovetail-documents` holds `RecentFiles`, and `dovetail-commands` menu items that are not commands, so neither depends on the desktop crate.
- From M23, `dovetail-core` holds notifications (`notify`), the tray icon's state, the taskbar's progress, count and attention, and icons the system draws at its own sizes (`SystemIcon`), behind a `SystemShell` interface with a `MemoryShell` that records what was asked, with only the standard library ([D0033](../decisions/D0033-notifications-and-tray.md)). `dovetail-desktop` installs the system's shell: toasts, the tray and `ITaskbarList3` on Windows, `UNUserNotificationCenter`, `NSStatusItem` and the dock tile on macOS, and its own D-Bus client on Linux. `dovetail-commands` holds the `TrayIcon` component, `dovetail-documents` `TaskbarTask` and `Badge`, and `dovetail-image` makes a `SystemIcon` from an icon or bitmap, so none of them depends on the desktop crate. `dovetail-package` asks `dovetail-desktop` for the toast activator's class, so the installer's shortcut and the running application agree.
- From M08, `dovetail-commands` depends on `dovetail-core`, `dovetail-controls` and `dovetail-macros`, and the facade re-exports it as `dovetail::commands`. The system menu bar is reached through `dovetail-core`'s `NativeMenus` host, which `dovetail-desktop` installs, so the commands crate does not depend on the desktop crate.
- From M30, `dovetail-core` keeps what only hosts call in its `host` module: the host traits (`WindowHost`, `SystemShell`, `NativeMenus`, `FileDialogs`, `Clipboard` and the others), the functions that install them, and the frame, task and event calls that drive a window. `dovetail-desktop`, `dovetail-session` and `dovetail-testing` import from it, and the facade does not re-export it at its root. Its traits give every method added later a default, so a host outside the workspace keeps building.
- From M30, `dovetail-desktop`'s `Context` methods that act as the user would (`click`, `key`, `pointer` and the others) are there only with its `testing` feature. `dovetail-testing`'s `windows` feature turns it on, and the facade has a `testing` feature for self-tests that call them directly. Its `prototypes` feature holds the code that only the prototypes use, and only they turn it on.
- From M30, wgpu is a public dependency of `dovetail-render` and the facade, so a wgpu upgrade is a breaking release of both ([D0036](../decisions/D0036-wgpu-public-dependency.md)).
- From M34, `dovetail-core` keeps the user's settings (`Settings` and `Setting`, in `kept.rs`) as named values in a text file, with only the standard library ([D0041](../decisions/D0041-settings-store.md)). Its `write_whole` writes a fresh file and renames it over the old one. `SavedWindows`, `Dock`, `RecentFiles`, `Document` and `Recovery` all write through it, so no kept file is left half written. `dovetail-theme` writes `ThemeMode` and `Density` as names, so they can be kept.
- From M29, `dovetail-core` has the log ([D0045](../decisions/D0045-log-and-panic-reports.md)): the `error!`, `warning!`, `info!` and `detail!` macros, the `DOVETAIL_LOG` filter, the file for each run (`log_file.rs`), and what a test captures. It has the panic hook, the rescues registered with `on_panic`, and `crash_reports` for the next start, all with only the standard library. `dovetail-desktop` installs the hook, catches a panic in each of winit's calls into it (`app/caught.rs`), writes the report and ends the process with `platform::end_now`. `dovetail-text` reports font problems through a hook that the desktop logs, so it does not depend on the log's sinks. `dovetail-controls` has `CrashReportDialog`, which opens a folder through core's `open_folder` hook. No framework crate prints: a test scans for `println!` and `eprintln!`.

## Rules

- `dovetail-core` depends on no other Dovetail crate.
- `dovetail-macros` creates code that calls `dovetail-core`, but does not link against it at run time.
- Concrete widgets live outside `dovetail-core`.
- A new package needs a reason in a milestone plan.
