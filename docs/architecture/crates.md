# Crates

Every crate is in `crates/`. All share one version and are released together, in the order and by the rules in [releases](releases.md).

## Packages

| Package | Holds | Facade path |
|---|---|---|
| `dovetail-ui` (library `dovetail`) | The facade: re-exports the other packages, and a `prelude` ([D0006](../milestones/M00-workspace-foundation.md)) | `dovetail` |
| `dovetail-core` | Components, identity, events, reactive state, and the host interfaces | `dovetail::core`, and `dovetail::*` |
| `dovetail-macros` | `#[component]` and `ui!` | `dovetail::{component, ui}` |
| `dovetail-text` | Fonts, rasterising, fallback, shaping and editing | `dovetail::text` |
| `dovetail-layout` | Sizing, alignment, line breaking, scrolling and scroll bars | `dovetail::layout` |
| `dovetail-image` | PNG, JPEG and GIF decoding, animation, icons from SVG outlines, and the icon set | `dovetail::image` |
| `dovetail-render` | Painting and GPU integration, through wgpu | `dovetail::render` |
| `dovetail-session` | One window's component tree, layout, focus and input, with no window ([D0027](../milestones/M20-testing-tools.md)) | none |
| `dovetail-desktop` | Windows, the event loop, input, accessibility and platform integration | `dovetail::desktop` |
| `dovetail-theme` | Themes: colour schemes, text styles, shapes, motion | `dovetail::theme` |
| `dovetail-locale` | Messages in Fluent's format, number and date formats, and the locale in the tree, from the Unicode CLDR ([D0037](../milestones/M22-localisation.md)) | `dovetail::locale` |
| `dovetail-controls` | Buttons, toggles, fields, sliders, drop-downs, tooltips, tabs and indicators | `dovetail::controls` |
| `dovetail-commands` | Commands, shortcuts, menus, command search, undo (`History`) and the tray icon | `dovetail::commands` |
| `dovetail-data` | Lists, trees and tables that make only the rows in sight, selection, and a property grid | `dovetail::data` |
| `dovetail-docking` | Dockable panels, tabs, split views and floating windows | `dovetail::docking` |
| `dovetail-documents` | Saving, opening, recovery, recent files, and a task's progress on the taskbar | `dovetail::documents` |
| `dovetail-richtext` | Styled paragraphs: a view, an editor, a toolbar, and Markdown, HTML and RTF ([D0031](../milestones/M26-rich-text.md)) | `dovetail::richtext` |
| `dovetail-print` | Pages as drawing commands, PDF output, the `Printer` host, a preview and the print dialogs ([D0034](../milestones/M24-printing.md)) | `dovetail::print` |
| `dovetail-package` | An application's identity, icons, Windows resources and installer, macOS bundles and Linux archives ([D0035](../milestones/M27-packaging.md)) | `dovetail::package` |
| `dovetail-testing` | Tests for applications: find elements, send input, move time, with no window or GPU ([D0027](../milestones/M20-testing-tools.md)) | none: a dev-dependency |
| `dovetail-cli` | The `dovetail` command and the Windows installer program | none |

## Dependency graph

Each line lists a crate's Dovetail dependencies, taken from its `Cargo.toml`. Dev-dependencies are left out.

```text
dovetail-core       (none)
dovetail-macros     (none)
dovetail-text       (none)
dovetail-image      core
dovetail-layout     core, text
dovetail-theme      core, macros
dovetail-locale     core, macros
dovetail-session    core, layout, locale
dovetail-render     core, image, layout, text
dovetail-controls   core, image, locale, macros, text, theme
dovetail-commands   core, controls, image, locale, macros, theme
dovetail-docking    core, controls, image, locale, macros, theme
dovetail-documents  core, commands, controls, locale, macros, theme
dovetail-data       core, commands, controls, image, locale, macros, theme
dovetail-richtext   core, commands, controls, image, locale, macros, text, theme
dovetail-print      core, commands, controls, image, layout, locale, macros, text, theme
dovetail-desktop    core, image, layout, print, render, session, text
dovetail-package    desktop, image
dovetail-testing    core, layout, session; image and render with `pictures`; desktop with `windows`
dovetail-ui         every package above except session and testing
dovetail-cli        package, ui
```

External dependencies:

- `dovetail-desktop` uses winit, AccessKit and `accesskit_winit` ([D0015](../milestones/M07-accessibility.md)).
- `dovetail-render` uses wgpu and re-exports it as `dovetail::render::wgpu`. wgpu is a public dependency of `dovetail-render` and the facade, so a wgpu upgrade is a breaking release of both ([D0036](../milestones/M30-api-review.md)).
- `dovetail-macros` uses `syn`, `quote` and `proc-macro2` at build time ([D0011](../milestones/M03-declarative-macro.md)).
- Every other crate uses only the standard library and Dovetail crates.

## What the graph does not show

- **Hosts in core.** `dovetail-core`'s `host` module holds the host traits (`WindowHost`, `SystemShell`, `NativeMenus`, `FileDialogs`, `Clipboard` and others), the functions that install them, and the frame, task and event calls that drive a window. `dovetail-desktop`, `dovetail-session` and `dovetail-testing` use it. The facade does not re-export it at its root. Its trait methods all have defaults, so a host outside the workspace keeps building when one is added.
- **No package above the desktop needs it.** Floating windows, the system menu bar, file dialogs, notifications, the tray, the taskbar, the recent list and web links all go through core's hosts and hooks, which `dovetail-desktop` installs. So docking, commands, documents, data and rich text do not depend on the desktop or on layout.
- **The theme reaches painting through elements** (`Element::window_style`), so `dovetail-theme` does not depend on the desktop or the renderer.
- **Core needs only the standard library** for everything it holds, including:
  - top-level `Window`s, monitors and `SavedWindows` ([D0029](../milestones/M19-window-management.md));
  - `SystemSettings` and animation (`use_animated`, `Transition`) ([D0028](../milestones/M18-system-settings-and-motion.md));
  - `RichText` spans, and the clipboard's HTML and RTF formats ([D0031](../milestones/M26-rich-text.md));
  - dropped files, `args`, `on_open_files` and `settings_dir` ([D0032](../milestones/M21-files-from-the-system.md));
  - notifications, the tray, the taskbar and `SystemIcon`, behind `SystemShell`, with a `MemoryShell` for tests ([D0033](../milestones/M23-notifications-and-tray.md));
  - `Locale` and `LayoutDirection`, so layout and the desktop read the direction without `dovetail-locale` ([D0037](../milestones/M22-localisation.md));
  - `Settings` and `write_whole`, which writes a fresh file and renames it over the old one ([D0041](../milestones/M34-settings.md));
  - the log, the panic hook, rescues (`on_panic`) and crash reports ([D0045](../milestones/M29-diagnostics.md));
  - the run-time `Identity` and the `identity!` macro ([D0035](../milestones/M27-packaging.md)).
- **The desktop** installs the panic hook, catches a panic in each of winit's calls into it (`app/caught.rs`), and ends the process with `platform::end_now`. `dovetail-text` reports font problems through a hook that the desktop logs.
- **The session** asks `dovetail-locale` for a window's direction and gives it to layout.
- **Printing** does not use `dovetail-render`: pages are drawn as vectors, and the preview on the CPU. `dovetail-desktop` depends on `dovetail-print` to install the system's printer.
- **Packaging** uses `dovetail-desktop`'s `install` module for the registry, shortcuts and resources on Windows, and asks it for the toast activator's class. So `dovetail-cli` links the framework.
- **Locale tables** are generated from the Unicode CLDR by `tools/cldr-gen`. `dovetail-macros` reads message files at build time to check `messages!` and `tr!`.
- **Features of `dovetail-desktop`:**
  - `testing` adds the `Context` methods that act as the user would (`click`, `key`, `pointer` and others). `dovetail-testing`'s `windows` feature and the facade's `testing` feature turn it on.
  - `device-loss-testing` lets tests cause a GPU device loss.
  - `prototypes` holds code that only `prototypes/` use.
- **Testing stays out of applications.** No framework package depends on `dovetail-testing` outside its tests, and the facade does not re-export it or `dovetail-session`.
- **No framework crate prints.** A test scans for `println!` and `eprintln!`.

## Rules

- `dovetail-core` depends on no other crate.
- `dovetail-macros` makes code that calls `dovetail-core`, but does not link against it.
- Concrete widgets live outside `dovetail-core`.
- A new package needs a reason in a milestone plan.
- A dev-dependency on another workspace crate has a path and no version, such as `dovetail-testing = { path = "../dovetail-testing" }`. Cargo leaves it out of the published package, so it cannot make a loop ([D0051](../milestones/R01-first-release.md)).
