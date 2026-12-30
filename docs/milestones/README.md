# Milestones

Each milestone has one file here, written from the [template](_template.md). It holds the milestone's scope, its "Done when" criteria, its decisions, what it built, and what is left. Git history keeps how the work went.

There are two kinds of milestone:

- **Mnn** milestones build part of the framework.
- **Rnn** milestones are releases. They gather finished milestones, package them and publish them.

IDs are not the order of work: "Depends on" is. New Mnn milestones may be added before R01.

## Completion matrix

| ID | Milestone | Status | Depends on | Criteria met |
|---|---|---|---|---|
| [M00](M00-workspace-foundation.md) | Workspace foundation | Done | — | 6/6 |
| [M01](M01-window-and-gpu.md) | Window and GPU | In progress | M00 | 5/6 |
| [M02](M02-component-and-state-core.md) | Component and state core | Done | M00 | 6/6 |
| [M03](M03-declarative-macro.md) | Declarative macro | Done | M02 | 5/5 |
| [M04](M04-layout-and-painting.md) | Layout and painting | Done | M01, M03 | 6/6 |
| [M05](M05-cli-and-rebuild-loop.md) | CLI and rebuild loop | Done | M04 | 5/5 |
| [M06](M06-text-and-input.md) | Text and input | In progress | M04 | 6/7 |
| [M07](M07-accessibility.md) | Accessibility | In progress | M06 | 4/5 |
| [M08](M08-commands-and-undo.md) | Commands and undo | In progress | M06 | 6/6 |
| [M09](M09-custom-gpu-canvas.md) | Custom GPU canvas | In progress | M06 | 5/5 |
| [M10](M10-docking.md) | Docking | In progress | M08 | 6/6 |
| [M11](M11-documents.md) | Documents | In progress | M08 | 5/5 |
| [M13](M13-complex-scripts.md) | Complex scripts | In progress | M06 | 4/4 |
| [M14](M14-theming.md) | Theming | In progress | M06, M10, M11 | 5/6 |
| [M15](M15-everyday-controls.md) | Everyday controls | In progress | M07, M08, M14 | 6/6 |
| [M16](M16-data-views.md) | Data views | In progress | M15 | 6/6 |
| [M17](M17-icons-and-images.md) | Icons and images | In progress | M14 | 8/8 |
| [M18](M18-system-settings-and-motion.md) | System settings and motion | In progress | M07, M14, M17 | 4/5 |
| [M19](M19-window-management.md) | Window management | In progress | M10, M11 | 5/6 |
| [M20](M20-testing-tools.md) | Testing tools | Done | M07, M15 | 6/6 |
| [M21](M21-files-from-the-system.md) | Files from the system | Done | M11, M19 | 5/5 |
| [M22](M22-localisation.md) | Localisation | Done | M13, M15, M16 | 6/6 |
| [M25](M25-pickers-and-tool-palettes.md) | Pickers and tool palettes | In progress | M10, M15, M17 | 7/7 |
| [M26](M26-rich-text.md) | Rich text | In progress | M08, M13, M15, M25 | 3/6 |
| [M23](M23-notifications-and-tray.md) | Notifications and the tray | In progress | M08, M11, M17, M19 | 4/5 |
| [M24](M24-printing.md) | Printing | Done | M11, M13, M15, M17 | 6/6 |
| [M27](M27-packaging.md) | Packaging | In progress | M05, M17, M21, M23 | 4/6 |
| [M28](M28-guide.md) | Guide | In progress | M05, M11, M15, M20 | 4/5 |
| [M29](M29-diagnostics.md) | Diagnostics | Done | M11, M15, M19 | 5/5 |
| [M30](M30-api-review.md) | API review | Done | M28 | 6/6 |
| [M31](M31-cli-releases.md) | CLI releases | In progress | M05, M27 | 2/6 |
| [M32](M32-pointer-cursors-and-polish.md) | Pointer cursors and polish | Done | M04, M10, M15, M16, M20 | 7/7 |
| [M33](M33-guide-gaps.md) | Guide gaps | Done | M28, M32 | 5/5 |
| [M34](M34-settings.md) | Settings that last | Done | M10, M11, M19 | 5/5 |
| [M35](M35-modern-look.md) | Modern look | In progress | M10, M14, M15, M16, M32 | 8/8 |
| [M36](M36-callbacks-end-with-component.md) | Callbacks that end with their component | Done | M29 | 5/5 |
| [M37](M37-easier-app-code.md) | Easier app code | Done | M03, M04, M15, M20, M34 | 5/5 |
| [R01](R01-first-release.md) | First release | In progress | M05, M07, M09, M10, M11, M13, M14, M15, M16, M17, M18, M19, M20, M21, M22, M23, M24, M27, M28, M29, M30, M31, M32, M33, M34, M35, M36 | 4/7 |

## Status words

| Status | Meaning |
|---|---|
| Not started | Only the summary, scope and criteria are written. |
| Planned | The steps are written under "Left to do", but work has not begun. |
| In progress | Work has begun. |
| Done | Every criterion is met, and nothing is left to do. |
| Dropped | The milestone will not be done. Its summary says why. |

## Updating the matrix

- Change a row whenever you change that milestone's status, and use the same status in the milestone's file.
- Update "Criteria met" as each "Done when" item is met.
- A milestone is Done only when every criterion is met.

## Decisions

Each decision is a section of the milestone that made it. Code and documents refer to decisions by ID. Numbers are never reused: D0007 and D0023 were replaced and removed. To add one, see [CONTRIBUTING.md](../../CONTRIBUTING.md#proposing-a-decision).

| ID | Decision | Status | In |
|---|---|---|---|
| D0001 | The framework is the product | Accepted | [M00](M00-workspace-foundation.md) |
| D0002 | Build our own stack on a few foundations | Accepted | [M00](M00-workspace-foundation.md) |
| D0003 | Use AccessKit for accessibility | Accepted | [M07](M07-accessibility.md) |
| D0004 | One repository as a Cargo workspace | Accepted | [M00](M00-workspace-foundation.md) |
| D0005 | Use a permissive licence | Accepted | [M00](M00-workspace-foundation.md) |
| D0006 | Name of the facade crate | Accepted | [M00](M00-workspace-foundation.md) |
| D0008 | Draw only when needed | Accepted | [M01](M01-window-and-gpu.md) |
| D0009 | One shared GPU device, with surfaces replaced on device loss | Accepted | [M01](M01-window-and-gpu.md) |
| D0010 | Reactive state uses Copy arena handles | Accepted | [M02](M02-component-and-state-core.md) |
| D0011 | Dependencies for the macros | Accepted | [M03](M03-declarative-macro.md) |
| D0012 | How M04 draws text | Accepted | [M04](M04-layout-and-painting.md) |
| D0013 | `unsafe` only in marked platform modules | Accepted | [M00](M00-workspace-foundation.md) |
| D0014 | Unicode tables generated from the Unicode Character Database | Accepted | [M06](M06-text-and-input.md) |
| D0015 | AccessKit through its winit adapter, pinned | Accepted | [M07](M07-accessibility.md) |
| D0016 | Docking: our own layout format, drag and drop in core | Accepted | [M10](M10-docking.md) |
| D0017 | Documents: native file dialogs, recovery snapshots, tasks in core | Accepted | [M11](M11-documents.md) |
| D0018 | Complex scripts: the full bidirectional algorithm, paragraph direction, one caret | Accepted | [M13](M13-complex-scripts.md) |
| D0019 | Theming: Flutter-like theme data, OKLCH colour schemes, values passed down the tree | Accepted | [M14](M14-theming.md) |
| D0020 | The default theme: deep slate, smaller text, bold buttons | Accepted | [M14](M14-theming.md) |
| D0021 | Everyday controls: scrollbars, context menus and tooltips | Accepted | [M15](M15-everyday-controls.md) |
| D0022 | Data views: rows made from the scroll position, data from functions | Accepted | [M16](M16-data-views.md) |
| D0024 | Images, icons and animation: our own decoders, SVG outlines in their colours, a texture for each image | Accepted | [M17](M17-icons-and-images.md) |
| D0025 | Windows paint into a texture kept between frames | Accepted | [M04](M04-layout-and-painting.md) |
| D0026 | Real-window tests run from `cargo test`, driving the event loop step by step | Accepted | [M20](M20-testing-tools.md) |
| D0027 | Testing foundations: windowless input in `dovetail-session`, a clock in core, and `dovetail-testing` | Accepted | [M20](M20-testing-tools.md) |
| D0028 | System settings in core, animation on frames, and opacity and offsets in layout | Accepted | [M18](M18-system-settings-and-motion.md) |
| D0029 | Windows in the component tree, saved as text, fitted onto the monitors there are | Proposed | [M19](M19-window-management.md) |
| D0030 | Command state, toolbar overflow by measuring, and pickers drawn with images | Accepted | [M25](M25-pickers-and-tool-palettes.md) |
| D0031 | Rich text: wrapping in layout, styled spans in one text box, and a model of paragraphs and runs | Accepted | [M26](M26-rich-text.md) |
| D0032 | Files from the system: our own drop target on Windows, one copy through a pipe or socket, macOS open-file events, and our own recent list | Accepted | [M21](M21-files-from-the-system.md) |
| D0033 | Notifications and the tray: our own D-Bus client, toasts with a shortcut on Windows, bundles on macOS, and the system's menus | Accepted | [M23](M23-notifications-and-tray.md) |
| D0034 | Printing: a page list in points, our own PDF writer, GDI on Windows, PDFKit on macOS and the portal on Linux | Accepted | [M24](M24-printing.md) |
| D0035 | Packaging: the identity in Cargo.toml, a dovetail-package crate, our own Windows installer, macOS bundles and Linux archives | Accepted | [M27](M27-packaging.md) |
| D0036 | wgpu is a public dependency of dovetail-render and the facade | Accepted | [M30](M30-api-review.md) |
| D0037 | Localisation: a dovetail-locale package, CLDR tables, a Fluent subset and mirroring by layout | Accepted | [M22](M22-localisation.md) |
| D0038 | Messages fall back to English, the base language of every package | Accepted | [M22](M22-localisation.md) |
| D0039 | CLI releases: GitHub releases on a tag, install scripts, the framework from a git tag until R01, and updates through the scripts | Accepted | [M31](M31-cli-releases.md) |
| D0040 | Pointer cursors: CSS's shapes in core, chosen by the session, with cursors by place and a busy flag | Accepted | [M32](M32-pointer-cursors-and-polish.md) |
| D0041 | Settings that last: named values in a text file, kept by core, written safely | Accepted | [M34](M34-settings.md) |
| D0042 | Shadows and corners: one soft shadow and four corner radii in an element's style, drawn in the shader | Accepted | [M35](M35-modern-look.md) |
| D0043 | The default accent: a clear blue, #2F6FDF, in place of the slate | Accepted | [M35](M35-modern-look.md) |
| D0044 | Scroll bars hide as each system's setting says, and fade and widen smoothly | Accepted | [M35](M35-modern-look.md) |
| D0045 | A log of our own, and reports of panics caught by the desktop | Accepted | [M29](M29-diagnostics.md) |
| D0046 | Timers and tasks belong to a component, and a late change to state that has gone is logged | Accepted | [M36](M36-callbacks-end-with-component.md) |
| D0047 | A `Callback` stays one shared pointer, and `ui!` passes one on as it is | Accepted | [M37](M37-easier-app-code.md) |
| D0048 | In a row or column, `Length::Fill` takes what the other children leave | Accepted | [M37](M37-easier-app-code.md) |
| D0049 | `Signal` and `Setting` share a trait, and value controls take either through `bind` | Accepted | [M37](M37-easier-app-code.md) |
| D0050 | `Settings` made with no component building last as long as the thread | Accepted | [M37](M37-easier-app-code.md) |
| D0051 | Publishing the crates: one job in the release workflow, behind an approval, with trusted publishing after the first release | Accepted | [R01](R01-first-release.md) |
| D0052 | One version for every crate, published in dependency order, with Cargo's SemVer rules from the first release | Accepted | [R01](R01-first-release.md) |
| D0053 | On Windows, ask wgpu for Direct3D 12 alone first | Accepted | [M01](M01-window-and-gpu.md) |
| D0054 | Moves with no button held go to a handler of their own | Accepted | [M09](M09-custom-gpu-canvas.md) |
| D0055 | Quitting asks every window first, and nothing closes until all agree | Accepted | [M19](M19-window-management.md) |
| D0056 | Pages may have sizes of their own, and are made smaller where the printer has no such paper | Accepted | [M24](M24-printing.md) |
| D0057 | A task may run in the background, so that it does not slow painting | Accepted | [M11](M11-documents.md) |
| D0058 | The user asks to close a panel, and the application closes it | Proposed | [M10](M10-docking.md) |
| D0059 | Floating panels stay in front of the main window | Proposed | [M10](M10-docking.md) |
| D0060 | Tabs that do not fit: the bar scrolls, and a button at its end lists the hidden ones | Proposed | [M35](M35-modern-look.md) |
| D0061 | A menu can hold menus, opened beside their items | Proposed | [M08](M08-commands-and-undo.md) |
| D0062 | A highlight follows the pointer only when the pointer moves | Proposed | [M15](M15-everyday-controls.md) |
| D0063 | A folder is chosen with a third kind of file dialog | Proposed | [M11](M11-documents.md) |
| D0064 | Pages give a copy of themselves to be drawn on a task's thread | Proposed | [M24](M24-printing.md) |
| D0065 | A pinch on macOS comes as the wheel with Ctrl | Proposed | [M09](M09-custom-gpu-canvas.md) |
| D0066 | A kind gives a copy of its document to be saved on a task | Proposed | [M11](M11-documents.md) |
