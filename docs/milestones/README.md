# Milestones

Each milestone has up to three files with the same name in three folders:

- [overviews](overviews/): what the milestone is about. Every milestone has one.
- [plans](plans/): how it will be done. Written when the milestone is about to start.
- [reports](reports/): what was done and whether it met its criteria. Written when it finishes.

Use the `_template.md` file in each folder for a new document.

## Completion matrix

| ID | Milestone | Status | Depends on | Overview | Plan | Report | Criteria met |
|---|---|---|---|---|---|---|---|
| M00 | Workspace foundation | Done | — | [Overview](overviews/M00-workspace-foundation.md) | [Plan](plans/M00-workspace-foundation.md) | [Report](reports/M00-workspace-foundation.md) | 6/6 |
| M01 | Window and GPU | In progress | M00 | [Overview](overviews/M01-window-and-gpu.md) | [Plan](plans/M01-window-and-gpu.md) | — | 5/6 |
| M02 | Component and state core | Done | M00 | [Overview](overviews/M02-component-and-state-core.md) | [Plan](plans/M02-component-and-state-core.md) | [Report](reports/M02-component-and-state-core.md) | 6/6 |
| M03 | Declarative macro | Done | M02 | [Overview](overviews/M03-declarative-macro.md) | [Plan](plans/M03-declarative-macro.md) | [Report](reports/M03-declarative-macro.md) | 5/5 |
| M04 | Layout and painting | Done | M01, M03 | [Overview](overviews/M04-layout-and-painting.md) | [Plan](plans/M04-layout-and-painting.md) | [Report](reports/M04-layout-and-painting.md) | 6/6 |
| M05 | CLI and rebuild loop | Done | M04 | [Overview](overviews/M05-cli-and-rebuild-loop.md) | [Plan](plans/M05-cli-and-rebuild-loop.md) | [Report](reports/M05-cli-and-rebuild-loop.md) | 5/5 |
| M06 | Text and input | In progress | M04 | [Overview](overviews/M06-text-and-input.md) | [Plan](plans/M06-text-and-input.md) | [Report](reports/M06-text-and-input.md) | 6/7 |
| M07 | Accessibility | In progress | M06 | [Overview](overviews/M07-accessibility.md) | [Plan](plans/M07-accessibility.md) | — | 4/5 |
| M08 | Commands and undo | In progress | M06 | [Overview](overviews/M08-commands-and-undo.md) | [Plan](plans/M08-commands-and-undo.md) | — | 5/5 |
| M09 | Custom GPU canvas | In progress | M06 | [Overview](overviews/M09-custom-gpu-canvas.md) | [Plan](plans/M09-custom-gpu-canvas.md) | — | 5/5 |
| M10 | Docking | In progress | M08 | [Overview](overviews/M10-docking.md) | [Plan](plans/M10-docking.md) | — | 5/5 |
| M11 | Documents | In progress | M08 | [Overview](overviews/M11-documents.md) | [Plan](plans/M11-documents.md) | — | 5/5 |
| M13 | Complex scripts | In progress | M06 | [Overview](overviews/M13-complex-scripts.md) | [Plan](plans/M13-complex-scripts.md) | — | 4/4 |
| M14 | Theming | In progress | M06, M10, M11 | [Overview](overviews/M14-theming.md) | [Plan](plans/M14-theming.md) | — | 5/6 |
| M15 | Everyday controls | In progress | M07, M08, M14 | [Overview](overviews/M15-everyday-controls.md) | [Plan](plans/M15-everyday-controls.md) | — | 6/6 |
| M16 | Data views | In progress | M15 | [Overview](overviews/M16-data-views.md) | [Plan](plans/M16-data-views.md) | — | 6/6 |
| M17 | Icons and images | In progress | M14 | [Overview](overviews/M17-icons-and-images.md) | [Plan](plans/M17-icons-and-images.md) | — | 8/8 |
| M18 | System settings and motion | In progress | M07, M14, M17 | [Overview](overviews/M18-system-settings-and-motion.md) | [Plan](plans/M18-system-settings-and-motion.md) | — | 4/5 |
| M19 | Window management | In progress | M10, M11 | [Overview](overviews/M19-window-management.md) | [Plan](plans/M19-window-management.md) | — | 6/6 |
| M20 | Testing tools | Done | M07, M15 | [Overview](overviews/M20-testing-tools.md) | [Plan](plans/M20-testing-tools.md) | [Report](reports/M20-testing-tools.md) | 6/6 |
| M21 | Files from the system | Done | M11, M19 | [Overview](overviews/M21-files-from-the-system.md) | [Plan](plans/M21-files-from-the-system.md) | [Report](reports/M21-files-from-the-system.md) | 5/5 |
| M22 | Localisation | Done | M13, M15, M16 | [Overview](overviews/M22-localisation.md) | [Plan](plans/M22-localisation.md) | [Report](reports/M22-localisation.md) | 6/6 |
| M25 | Pickers and tool palettes | In progress | M10, M15, M17 | [Overview](overviews/M25-pickers-and-tool-palettes.md) | [Plan](plans/M25-pickers-and-tool-palettes.md) | — | 7/7 |
| M26 | Rich text | In progress | M08, M13, M15, M25 | [Overview](overviews/M26-rich-text.md) | [Plan](plans/M26-rich-text.md) | — | 4/6 |
| M23 | Notifications and the tray | In progress | M08, M11, M17, M19 | [Overview](overviews/M23-notifications-and-tray.md) | [Plan](plans/M23-notifications-and-tray.md) | — | 4/5 |
| M24 | Printing | Done | M11, M13, M15, M17 | [Overview](overviews/M24-printing.md) | [Plan](plans/M24-printing.md) | [Report](reports/M24-printing.md) | 6/6 |
| M27 | Packaging | In progress | M05, M17, M21, M23 | [Overview](overviews/M27-packaging.md) | [Plan](plans/M27-packaging.md) | — | 4/6 |
| M28 | Guide | In progress | M05, M11, M15, M20 | [Overview](overviews/M28-guide.md) | [Plan](plans/M28-guide.md) | — | 2/5 |
| M29 | Diagnostics | Done | M11, M15, M19 | [Overview](overviews/M29-diagnostics.md) | [Plan](plans/M29-diagnostics.md) | [Report](reports/M29-diagnostics.md) | 5/5 |
| M30 | API review | Done | M28 | [Overview](overviews/M30-api-review.md) | [Plan](plans/M30-api-review.md) | [Report](reports/M30-api-review.md) | 6/6 |
| M31 | CLI releases | In progress | M05, M27 | [Overview](overviews/M31-cli-releases.md) | [Plan](plans/M31-cli-releases.md) | [Report](reports/M31-cli-releases.md) | 2/6 |
| M32 | Pointer cursors and polish | Done | M04, M10, M15, M16, M20 | [Overview](overviews/M32-pointer-cursors-and-polish.md) | [Plan](plans/M32-pointer-cursors-and-polish.md) | [Report](reports/M32-pointer-cursors-and-polish.md) | 7/7 |
| M33 | Guide gaps | Done | M28, M32 | [Overview](overviews/M33-guide-gaps.md) | [Plan](plans/M33-guide-gaps.md) | [Report](reports/M33-guide-gaps.md) | 5/5 |
| M34 | Settings that last | Done | M10, M11, M19 | [Overview](overviews/M34-settings.md) | [Plan](plans/M34-settings.md) | [Report](reports/M34-settings.md) | 5/5 |
| M35 | Modern look | In progress | M10, M14, M15, M16, M32 | [Overview](overviews/M35-modern-look.md) | [Plan](plans/M35-modern-look.md) | [Report](reports/M35-modern-look.md) | 6/7 |
| M36 | Callbacks that end with their component | In progress | M29 | [Overview](overviews/M36-callbacks-end-with-component.md) | [Plan](plans/M36-callbacks-end-with-component.md) | [Report](reports/M36-callbacks-end-with-component.md) | 4/5 |
| R01 | First release | Not started | M05, M07, M09, M10, M11, M13, M14, M15, M16, M17, M18, M19, M20, M21, M22, M23, M24, M27, M28, M29, M30, M31, M32, M33, M34, M35, M36 | [Overview](overviews/R01-first-release.md) | — | — | 0/7 |

There are two kinds of milestone:

- **Mnn** milestones build part of the framework.
- **Rnn** milestones are releases. They gather finished milestones, package them and publish them. R01, the first release, was called M12 until 2026-11-23. It comes after more feature milestones than it did then, so new Mnn milestones may be added before it.

IDs are not the order of work: "Depends on" is. M13 was split from M06 on 2026-11-20 and comes after it, before the first release. M18 to M24 were added on 2026-11-25: M18 to M22 come before the first release, and M23 and M24 after it. On the same day CI first passed on all three systems, which finished M00 and M04 and met five of M01's six criteria. M01's last one, moving between displays with different scales, needs a person. M25 and M26 were added on 2026-11-27. They can be done before R01, but R01 does not wait for them. On 2026-11-30 M23 and M24 were moved into the first release: R01 now depends on them, and they no longer wait for it. M27 (packaging), M28 (a guide) and M29 (diagnostics) were added the same day, and R01 depends on them too. M30 (an API review) was added on 2026-12-02, after a review against the Rust API Guidelines, and R01 depends on it. M31 (releasing the `dovetail` command as a download, with a one-line install and `dovetail update`) was added on 2026-12-03. R01 depends on it, and its tag is the first one M31's workflow publishes. M32 (pointer cursors, such as the double arrow over dock splitters, and other small UI improvements found in a review of the UI crates) was added on 2026-12-04, and R01 depends on it. M33 (the gaps a review of the guide found) was added on 2026-12-06, and R01 depends on it. M34 (settings that last, as [D0041](../decisions/D0041-settings-store.md) proposes) was added the same day, from M33's first step. R01 depends on it. M35 (a modern look, with shadows, rounder corners and a compact density, after the user found the controls looked dated) was added on 2026-12-07, and R01 depends on it. M36 (timers and tasks that stop with their component, after [B0023](../bugs/B0023-guide-chapter-9-panics-on-close.md)) was added on 2026-12-09 from M29's report, and R01 depends on it.

## Status words

| Status | Meaning |
|---|---|
| Not started | Only the overview exists. |
| Planned | The plan is written, but work has not begun. |
| In progress | Work has begun. |
| Done | The report is written and every criterion is met. |
| Dropped | The milestone will not be done. Its overview says why. |

## Updating the matrix

- Change a row whenever you change that milestone's status. Use the same status in the overview, the plan and the matrix.
- When a plan is added, link it and set the status to Planned.
- When work begins, set the status to In progress.
- Update "Criteria met" as each "Done when" item is met.
- When the report is added, link it and set the status to Done. A milestone is Done only when every criterion is met.
- `—` means the document does not exist yet.
