# Bugs

Each bug has its own file, `B0001-short-name.md`, written from the [template](_template.md). Numbers are never reused.

## Bug list

| ID | Summary | Status | Severity | Milestone | Platform |
|---|---|---|---|---|---|
| [B0001](B0001-vulkan-close-hangs-after-device-loss.md) | Closing a window hangs after a GPU device loss (Vulkan) | Fixed | High | M01 | Windows |
| [B0002](B0002-dx12-panic-after-device-loss.md) | wgpu panics after GPU device recovery (DX12) | Fixed | High | M01 | Windows |
| [B0003](B0003-held-key-repeats-across-new-windows.md) | A held key acts again in every new window | Fixed | Medium | M01 | Windows |
| [B0004](B0004-doubled-letter-when-typing.md) | A typed letter appeared twice once, and could not be repeated | Closed | Medium | M06 | Windows |
| [B0005](B0005-second-window-loses-rebuilds.md) | A second UI window loses the other window's rebuilds | Fixed | High | M10 | All |
| [B0006](B0006-text-field-right-walk-flaky.md) | The text field self-test's Right walk sometimes ends early | Open | Low | M13 | Windows |
| [B0007](B0007-gpu-tests-crash-on-linux-ci.md) | GPU tests sometimes crash on the Linux CI runner | Open | Medium | M00 | Linux |
| [B0008](B0008-controls-tooltip-step-flaky.md) | The controls self-test's tooltip step sometimes times out | Open | Low | M15 | Windows |
| [B0009](B0009-timer-after-component-removed.md) | A timer that ends after its component has gone panics | Fixed | High | M18 | All |
| [B0010](B0010-docking-float-window-stays-open.md) | The docking self-test's drag-back step sometimes times out | Fixed | Low | M19 | All |
| [B0011](B0011-motion-still-spinner-extra-frame.md) | The motion self-test sometimes sees one frame while the spinner should be still | Open | Low | M18 | Windows |
| [B0012](B0012-window-title-empty-on-x11.md) | A window's title reads back empty on X11 | Fixed | Medium | M19 | Linux |
| [B0013](B0013-macos-unmaximise-keeps-size.md) | On macOS a window does not go back to, or open at, its saved place | Fixed | Medium | M19 | macOS |
| [B0014](B0014-macos-modal-window-shown-before-accesskit.md) | On macOS an owned window panics AccessKit when it opens | Fixed | Critical | M19 | macOS |
| [B0015](B0015-click-lost-when-press-rebuilds.md) | A click is lost when the press builds the element again | Fixed | High | M25 | All |
| [B0016](B0016-windows-clipboard-two-threads.md) | Two threads using the Windows clipboard at once corrupt the heap | Fixed | High | M26 | Windows |
| [B0017](B0017-test-file-drags-follow-real-pointer-on-x11.md) | Files dragged over a window in a test follow the real pointer on X11 | Fixed | Medium | M21 | Linux |
| [B0018](B0018-large-images-print-from-a-smaller-copy.md) | Large images print from a smaller copy | Open | Low | M24 | All |
| [B0019](B0019-update-check-with-version-says-latest.md) | `dovetail update <version> --check` always says this is the latest | Fixed | Low | M31 | All |
| [B0020](B0020-window-builds-after-its-component-went.md) | A window's content builds after its `Window` component went, and loses its context | Fixed | Medium | M33 | All |
| [B0021](B0021-tab-runs-past-its-tab-bar.md) | A tab runs past the end of its tab bar when the bar is too narrow | Fixed | Low | M35 | All |
| [B0022](B0022-gpu-setup-hangs-on-several-threads.md) | Setting up the GPU on several threads at once can hang with NVIDIA's Vulkan driver | Fixed | Medium | M35 | Windows |
| [B0023](B0023-guide-chapter-9-panics-on-close.md) | The guide's chapter 9 self-test can panic as its windows close | Fixed | Medium | M35 | Windows |
| [B0024](B0024-panic-in-a-timer-hangs-on-windows.md) | A panic in a timer or a task's result can hang the application on Windows | Fixed | High | M29 | Windows |
| [B0025](B0025-gpu-dropped-before-first-frame-ends-process.md) | Dropping a window's GPU before its first frame can end the process on Windows | Open | Low | M29 | Windows |
| [B0026](B0026-guide-chapter-8-drag-step-flaky.md) | The guide's chapter 8 self-test sometimes times out waiting for a dragged plant to move | Open | Low | M36 | Windows |

## Status words

| Status | Meaning |
|---|---|
| Open | Reported, not yet being fixed. |
| In progress | Someone is fixing it. |
| Fixed | The fix is merged and a test covers it. |
| Closed | Not fixed (cannot be reproduced, a duplicate, or works as intended). The Notes section says why. |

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
5. When it is fixed, fill in the Fix section and change the status in both places.
