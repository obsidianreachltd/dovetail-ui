# M23 — Notifications and the tray

| Field | Value |
|---|---|
| ID | M23 |
| Status | In progress |
| Depends on | M08, M11, M17, M19 |
| Last updated | 2026-12-09 |

## Summary

Lets applications reach the user outside their windows: system notifications, an icon in the tray or menu bar, and progress, a badge or a request for attention on the taskbar or dock icon. A long task that ends while its window is hidden can say so, and a background tool can run from its tray icon. [R01](R01-first-release.md) uses it: the validation editor shows a long save's progress on its taskbar or dock icon.

## Scope

- **In:** notifications with a title, text, icon, a click command and up to two buttons.
- **In:** a tray icon with a tooltip, a menu made from commands, and a click.
- **In:** taskbar and dock progress, a badge with a count, and attention.
- **In:** running in the background from the tray icon, whatever the `ExitPolicy`.
- **In:** fakes for tests, and an example with a `--self-test`.
- **Out:** notifications pushed from a server while the application is not running.
- **Out:** a notification click after the application has ended, which needs the system to start it again.
- **Out:** desktop widgets.
- **Out:** registering the application with the system beyond what running needs: installers are in [M27](M27-packaging.md).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A notification shows with its title, text and icon, and clicking it brings the application to the front and runs its command, on Windows, Linux and macOS. | Partly met | Checks by hand passed on Linux (GNOME, KDE, X11, Wayland) and macOS on 2026-12-08. The prototype passed on Windows; the real code's Windows check is still to do. |
| 2 | A tray icon shows its menu, and its commands run. | Met | `dovetail-testing/tests/shell.rs`; tray self-test; checks by hand on Linux and macOS. |
| 3 | A task's progress shows on the taskbar or dock icon, and a badge shows a count. | Met | `TaskbarTask` and `Badge` tests; self-test; checks by hand on Linux and macOS. |
| 4 | An application can keep running from its tray icon with no window open. | Met | Tray self-test closes its window and reopens it from the tray. |
| 5 | The example's self-test checks what it can, and the plan lists the manual checks for the rest. | Met | `example-tray --self-test` passed in CI on all three systems (commit `da79344`). |

## Decisions

### D0033 — Notifications and the tray: our own D-Bus client, toasts with a shortcut on Windows, bundles on macOS, and the system's menus (Accepted, 2026-12-02)

- **Decision:** use each system's own notifications, tray icon and taskbar through its own interfaces, with no new dependency. Applications describe what they want through interfaces in `dovetail-core`, which the desktop installs and tests replace with fakes.
- **D-Bus on Linux:** our own client in `dovetail-desktop/src/dbus.rs`, no `unsafe`. A thread of its own reads the bus; a `Sender` any thread can use writes. Replies and signals reach the UI thread through the event loop. It also serves [M24](M24-printing.md)'s printing portal. If it grows well past about 840 lines (plus about 340 for M23's parts), a new decision replaces it with zbus.
- **Windows notifications:** toasts, through WinRT called by hand through COM. The application's id and name are registered for the user under `HKCU\Software\Classes\AppUserModelId`. Clicks come back through the activator's COM class only, registered with `CoRegisterClassObject` while the application runs, never also through the toast's `Activated` event (both together give each click twice). A balloon's click is told apart by its empty arguments.
- **Start menu shortcut:** clicks come back only with a shortcut carrying `System.AppUserModel.ID` and `System.AppUserModel.ToastActivatorCLSID`. [D0035](M27-packaging.md)'s installer makes it; under `dovetail dev` the desktop makes one.
- **No `CustomActivator` in the registry:** with it, Windows showed no toasts at all.
- **Balloons** from the tray icon are used only when the system refuses toasts and a tray icon shows.
- **macOS notifications:** `UNUserNotificationCenter`, which needs a bundle. Without one, as with `cargo run`, notifications are logged and not shown. `dovetail dev` should run the application from a bundle it makes (not yet built: see Follow-up).
- **Linux notifications:** `org.freedesktop.Notifications`, with actions for buttons, and `ActionInvoked` and `NotificationClosed` for answers.
- **A click** brings the front window forward with `bring_to_front` and runs the notification's command. A button runs its own.
- **Tray icon:** Windows `Shell_NotifyIconW` (version 4) with a hidden message-only window on the UI thread; only `NIN_SELECT` and `NIN_KEYSELECT` count as clicks (`WM_LBUTTONUP` would double them); added again on `TaskbarCreated`. macOS an `NSStatusItem` with a template image. Linux a `StatusNotifierItem` the application serves and registers with the watcher.
- **Tray menu:** the system's own on Windows (`TrackPopupMenuEx`) and macOS (`NSMenu` built with the menu bar's code), made from `MenuModel`. Linux uses `com.canonical.dbusmenu`, drawn by the desktop. A `ContextMenu` call from a host with no dbusmenu is taken as a click for now.
- **Taskbar and dock:** Windows `ITaskbarList3` progress and states, and an overlay icon for the badge. macOS `NSDockTile`'s `badgeLabel`, with progress drawn in the tile's view. Linux the `com.canonical.Unity.LauncherEntry` signal (progress, count, urgency), naming the `.desktop` file from D0035's identity. Attention through winit's `request_user_attention`.
- **Where components live:** no new package. `TrayIcon` in `dovetail-commands`; `TaskbarTask` and `Badge` in `dovetail-documents`; `notify` and the interfaces in `dovetail-core`.
- **Background:** while a tray icon shows, the application keeps running with no window, whatever its `ExitPolicy`.
- **Consequences:** under plain `cargo run` on Windows a toast shows but its clicks are lost. GNOME shows no tray icon without the AppIndicator extension, and only some Linux docks show progress and the badge: known gaps an application can detect. COM and WinRT code needs `unsafe` in `platform/` with `// SAFETY:` comments.
- **Rejected:** zbus (asynchronous, with its own executor; each call must be handed back to the UI thread anyway). Balloons only (no buttons, need a tray icon). A registry `CustomActivator` (no toasts shown). Toast `Activated` events (do not fire without the shortcut; double clicks with it). Logging only on macOS in development. A Dovetail-drawn tray menu everywhere (users expect the system's). A new package.

## Built

- `crates/dovetail-core/src/shell.rs`: `Notification`, `NotificationSpec`, `NotificationHandle` (`withdraw`), `notify`, `SystemIcon` (`template`), `Tray`, `TraySpec`, `set_tray`, `tray_shown`, `TaskbarState`, `TaskbarProgress` (none, fraction, unknown, paused, failed), `set_taskbar_progress`, `set_badge`, `set_attention`, `taskbar`.
- Same file: `SystemShell` trait, `MemoryShell` fake, `set_system_shell`, `ShellEvent`, and `queue_shell_event` / `deliver_shell_events`, which bring clicks to the UI thread (a test's events stay on its own thread).
- The taskbar state is one for the whole application; the desktop shows it on every window's button, again when it changes or a window opens.
- `crates/dovetail-desktop/src/shell.rs`: the desktop's `SystemShell`, over the platform code.
- `crates/dovetail-desktop/src/platform/windows_shell.rs`: message window, tray icon and menu, balloons, toasts (keyed by id so they can be withdrawn), activator, `ITaskbarList3`, Start menu shortcut under `dovetail dev`.
- `crates/dovetail-desktop/src/platform/macos_shell.rs`: status item, menu, dock badge and progress, `UNUserNotificationCenter` with a delegate and categories for buttons.
- `crates/dovetail-desktop/src/dbus.rs`: D-Bus client with fd passing, a shared `Sender`, replies, errors and signals.
- `crates/dovetail-desktop/src/linux_shell.rs`: notifications, `StatusNotifierItem`, dbusmenu, `LauncherEntry`, on a bus thread.
- `crates/dovetail-desktop/src/app.rs`: `should_end` and `would_end` are false while `tray_shown()`.
- `crates/dovetail-commands/src/tray.rs`: `TrayIcon` component, its menu from commands.
- `crates/dovetail-documents/src/taskbar.rs`: `TaskbarTask` (follows a task's progress) and `Badge`. Each component clears its state when it goes.
- `crates/dovetail-image/src/lib.rs`: `Icon::system_icon` and `Bitmap::system_icon`. A one-colour icon is a template: macOS colours it; Windows and Linux ink it white or black for the system's light or dark mode.
- `crates/dovetail-testing/src/shell.rs` and `src/windows.rs`: `notifications`, `click_notification`, `tray`, `click_tray`, `choose_from_tray`, `taskbar` on `TestUi` and `TestWindows`, and `would_end` on `TestWindows`. A clicked notification goes, as on the systems.
- `crates/dovetail-testing/tests/shell.rs`: tests without a window.
- Unit tests in `dovetail-core`, `dovetail-image`, `dovetail-desktop` (toast XML and arguments, menu, inking, activator; on Linux the dbusmenu layout and ARGB pictures) and `dovetail-documents`.
- `examples/tray`: a timer run from its tray icon, with progress and a notification. `--self-test` checks the notification asked for, progress, badge, and closing and reopening the window from the tray command. CI step in `.github/workflows/ci.yml`.
- `prototypes/notify-tray`: `--check` asks the real systems; `--slow` paces it for a person; `--shortcut` makes the Start menu shortcut on Windows. Reaches the platform code through the hidden `dovetail_desktop::prototype_shell` (feature `prototypes`).

## Left to do

- [ ] Checks by hand on Windows with the real code (Linux and macOS passed on 2026-12-08), with `examples/tray`:
  - a notification shows with its icon; a click brings the window forward and runs the command; each button runs its own;
  - the tray icon shows, its tooltip and menu work, and it comes back after Explorer restarts;
  - progress and the badge show on the taskbar button, and attention flashes it;
  - closing every window leaves the application running from its tray icon; Quit ends it;
  - a screen reader reads the tray icon's name and the notification.
- [ ] Then mark the milestone Done.

## Notes

- Tests cannot see what the system shows. Tests check what the application asked for; checks by hand check what was shown.
- Windows shows one notification at a time. A balloon sent just after a toast waits behind it and may vanish when its tray icon goes. Do not rely on two notifications in quick succession.
- Windows: toasts show for an unpackaged program once its id is registered, but clicks need the shortcut. A balloon's click also arrives through the activator with empty arguments.
- The prototype leaves registry keys and a shortcut on Windows: `HKCU\Software\Classes\AppUserModelId\Dovetail.Prototype.NotifyTray`, `CLSID\{6D1A1F0B-5C2E-4E8B-9F3A-2B7C1D0E4A51}`, and `Dovetail tray prototype.lnk` in the Start menu.
- On Linux, GNOME needs the AppIndicator extension for tray icons; KDE and the Ubuntu dock show `LauncherEntry` progress and counts.
- The macOS self-test once read the taskbar before a change arrived; the self-test now waits for each change.
- Prototype sizes: Windows 1,196 lines, macOS 759, D-Bus client 837, Linux parts 342.

## Follow-up

- `dovetail dev` running a macOS application from a bundle it makes, so notifications show while developing.
- A Dovetail-drawn tray menu on Linux hosts with no dbusmenu, which now take `ContextMenu` as a click.
- On macOS, each notification's buttons replace the categories set before, so an older notification's buttons may change.
- The Windows badge shows a dot in the accent colour, not the number (the number is its accessible description).
- Template icons are inked for the system's light or dark mode, not the taskbar's own colour, which can differ on Windows.
- Platform tests, ignored by default, that ask the real systems, in place of the prototype's `--check`.
