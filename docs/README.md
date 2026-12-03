# Documentation

This folder holds all project documents. To build an application with Dovetail, start with the [guide](guide/README.md). To work on Dovetail itself, start with [goals](vision/goals.md), then the [architecture overview](architecture/overview.md), then the [milestones](milestones/README.md).

## Contents

| Folder or file | What it holds |
|---|---|
| [guide/](guide/README.md) | The guide: building a desktop application with Dovetail, chapter by chapter |
| [vision/goals.md](vision/goals.md) | What we are building, who it is for, and what the first release covers |
| [vision/principles.md](vision/principles.md) | Rules that guide design choices |
| [architecture/overview.md](architecture/overview.md) | The layers, component model, rendering, development loop, repository layout, testing and risks |
| [architecture/crates.md](architecture/crates.md) | The packages and how they depend on each other |
| [architecture/syntax.md](architecture/syntax.md) | The declarative `ui!` syntax and its open questions |
| [architecture/testing.md](architecture/testing.md) | How to test a user interface with `dovetail-testing`: headless, pictures and real windows |
| [architecture/localisation.md](architecture/localisation.md) | Messages, numbers and dates in the user's language, and mirroring for right-to-left languages |
| [architecture/reactive-handles-prototype.md](architecture/reactive-handles-prototype.md) | M02 prototype report comparing two designs for reactive state handles |
| [architecture/window-tests-prototype.md](architecture/window-tests-prototype.md) | M20 prototype report: real-window tests run from `cargo test` |
| [architecture/window-modal-prototype.md](architecture/window-modal-prototype.md) | M19 prototype report: modal windows and monitor changes |
| [architecture/file-drop-prototype.md](architecture/file-drop-prototype.md) | M21 prototype report: files dropped from the system, dragged out, and sent by a second copy |
| [architecture/notify-tray-prototype.md](architecture/notify-tray-prototype.md) | M23 prototype report: notifications, the tray icon and the taskbar, and D-Bus on Linux |
| [architecture/print-prototype.md](architecture/print-prototype.md) | M24 prototype report: our own PDF writer, printing with GDI and PDFKit, and the preview |
| [architecture/package-prototype.md](architecture/package-prototype.md) | M27 prototype report: the identity, icons, Windows resources, an installer for one user, a macOS bundle and a Linux archive |
| [decisions/](decisions/README.md) | Records of important decisions |
| [milestones/](milestones/README.md) | Milestone overviews, plans and completion reports, with the completion matrix |
| [bugs/](bugs/README.md) | Bug records |
| [glossary.md](glossary.md) | Plain meanings of terms |

## Document kinds

Every document of one kind follows its template exactly. It has the same headings, in the same order, and a details table at the top.

| Kind | Template | File name |
|---|---|---|
| Milestone overview | [template](milestones/overviews/_template.md) | `M00-short-name.md` |
| Milestone plan | [template](milestones/plans/_template.md) | Same name as its overview |
| Completion report | [template](milestones/reports/_template.md) | Same name as its overview |
| Decision | [template](decisions/_template.md) | `D0001-short-name.md` |
| Bug | [template](bugs/_template.md) | `B0001-short-name.md` |

## Writing style

- Write in British English (behaviour, licence, organise).
- Use short sentences and plain words. Use technical terms only when they are needed, and add new ones to the [glossary](glossary.md).
- Put one idea in each list item.
- Write dates as YYYY-MM-DD.
- Use relative links between documents.
- Put code, commands, crate names and file names in `backticks`.
