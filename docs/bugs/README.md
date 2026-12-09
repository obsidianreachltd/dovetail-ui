# Bugs

Only bugs that are still open are kept here. Each has its own file, `B0001-short-name.md`, written from the [template](_template.md). Numbers are never reused: take the next number after the highest ever used, which git history shows (`git log --all --name-only -- docs/bugs`). B0027 is the highest so far.

## Open bugs

| ID | Summary | Severity | Milestone | Platform |
|---|---|---|---|---|
| [B0006](B0006-text-field-right-walk-flaky.md) | The text field self-test's Right walk sometimes ends early | Low | M13 | Windows |
| [B0007](B0007-gpu-tests-crash-on-linux-ci.md) | GPU tests sometimes crash on the Linux CI runner | Medium | M00 | Linux |
| [B0008](B0008-controls-tooltip-step-flaky.md) | The controls self-test's tooltip step sometimes times out | Low | M15 | Windows |
| [B0011](B0011-motion-still-spinner-extra-frame.md) | The motion self-test sometimes sees one frame while the spinner should be still | Low | M18 | Windows |
| [B0018](B0018-large-images-print-from-a-smaller-copy.md) | Large images print from a smaller copy | Low | M24 | All |
| [B0025](B0025-gpu-dropped-before-first-frame-ends-process.md) | Dropping a window's GPU before its first frame can end the process on Windows | Low | M29 | Windows |
| [B0026](B0026-guide-chapter-8-drag-step-flaky.md) | The guide's chapter 8 self-test sometimes times out waiting for a dragged plant to move | Low | M36 | Windows |
| [B0027](B0027-macos-menu-undo-skips-text-field.md) | On macOS, Command+Z in a text field undoes the document instead of the typing | Medium | M08 | macOS |

## Severity words

| Severity | Meaning |
|---|---|
| Critical | Crash, lost data, or a broken build on a supported platform. |
| High | A main feature does not work, and there is no workaround. |
| Medium | A feature works badly, or there is a workaround. |
| Low | A small or cosmetic problem. |

## Reporting a bug

1. Check the list above for the same bug.
2. Copy the template to a new file with the next number.
3. Fill in every section, and keep the steps to reproduce as short as possible.
4. Add a row to the list above.

## When a bug is fixed

1. Add a test that fails without the fix.
2. Delete the bug's file and its row, and name the bug in the commit message. `git log --all -- 'docs/bugs/B0001-*'` finds an old record.
3. Do not leave the bug's ID in code comments: say in the comment what the code guards against.
4. A bug that is closed without a fix (it cannot be reproduced, or works as intended) is deleted too. The commit message says why.
