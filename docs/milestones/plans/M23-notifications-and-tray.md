# M23 plan — Notifications and the tray

| Field | Value |
|---|---|
| ID | M23 |
| Status | In progress |
| Overview | [M23 overview](../overviews/M23-notifications-and-tray.md) |
| Last updated | 2026-12-08 |

## Goal

Let applications reach the user outside their windows: system notifications, an icon in the system tray or menu bar, and progress, a badge or a request for attention on the taskbar or dock icon.

## Starting point

- **Tasks** (M11): `dovetail_core::spawn_task` runs work off the UI thread, and reports `Progress` (a fraction and a message) and how it ended. `dovetail-documents`' `TaskProgress` shows a task in a window.
- **Commands** (M08): a command is defined once and shown in menus, toolbars and command search. `MenuModel` describes menus. On macOS, `platform/macos.rs` builds the system menu bar from it with `NSMenu` (`NativeMenus`). On Windows and Linux menus are drawn in the window, so there is no native menu code there.
- **Icons and images** (M17): `dovetail-image` has `Bitmap`, Dovetail's icon set, and icons drawn from SVG outlines at any size.
- **Windows** (M19): `ExitPolicy` says whether the application ends with its last window. `KeepRunning` is already the macOS default. `bring_to_front` brings a window forward, ignoring the Alt press winit sends on Windows. winit has `request_user_attention` on all three systems.
- **Platform code** ([D0013](../../decisions/D0013-scoped-unsafe-for-platform-code.md)): `platform/` has the clipboard, menus, dialogs, settings and windows for Windows, macOS and X11, through the systems' own interfaces. M21's prototype added OLE and COM objects written by hand on Windows (`windows_files.rs`).
- **No D-Bus yet.** On Linux, Dovetail reads settings with the `gsettings` program and shows file dialogs with `zenity` or `kdialog`. Notifications, tray icons and taskbar progress all go through D-Bus there. AccessKit's Linux adapter already brings in zbus 5.19, but Dovetail does not use it directly.
- **Testing** (M20): the clipboard and the file dialogs are interfaces in `dovetail-core`, with fakes kept in memory for tests. Notifications and the tray follow the same pattern.

## Steps

1. [x] **Settle the open questions** below, in a decision record, D0033, after the prototype.
   - The prototype, `prototypes/notify-tray`, was built on 2026-11-30, with its [report](../../architecture/notify-tray-prototype.md). Its automatic check passed on Windows. Its platform code is in `platform/windows_shell.rs` and `platform/macos_shell.rs`, behind the hidden `dovetail_desktop::prototype_shell`; its D-Bus client is in the prototype. The macOS and Linux code is type-checked only. D0033 is written after the report's checks by hand.
   - On 2026-12-02 the prototype gained a package identity and a log file, so macOS's notifications could be checked from a bundle.
   - Done: the checks by hand passed on Windows, Linux (GNOME and KDE) and macOS on 2026-12-02, and [D0033](../../decisions/D0033-notifications-and-tray.md) decides each question. The components live in `dovetail-commands`, `dovetail-documents` and `dovetail-core`, with no new package.
2. [x] **Interfaces in `dovetail-core`**, as the clipboard has:
   - `Notification`: a title, text, an icon, a command run on a click, and up to two buttons, each with a label and a command;
   - `TrayIcon`: an icon, a tooltip, a menu (`MenuModel`) and a command for a click;
   - `TaskbarState` for each window: progress (none, a fraction, unknown, paused or failed), a badge (a count or nothing), and attention;
   - a `SystemShell` interface the desktop installs, with a fake kept in memory that records what was shown, for tests and for systems that have none.
   - Done, in `dovetail-core/src/shell.rs`: `Notification`, `SystemIcon`, `Tray` and `TraySpec`, `TaskbarState` and `TaskbarProgress`, `SystemShell` and `MemoryShell`, and `ShellEvent`. The taskbar is one state for the whole application, not one for each window: the desktop shows it on every window's button. Clicks reach the UI thread through a queue, `queue_shell_event`, which keeps a test's events on the test's own thread.
3. [x] **D-Bus on Linux**, as D0033 decides: a connection to the session bus, method calls, replies and signals, on a thread of its own, with messages handed to the UI thread. Shared with [M24](M24-printing.md)'s printing portal.
   - M24 moved the prototype's client to `dovetail-desktop/src/dbus.rs`, with fd passing, for the printing portal. It is blocking and single-threaded; M23 still needs its own thread and signals handed to the UI thread.
   - Done: `dbus.rs` gained a `Sender` that many threads share, and replies, errors and signals. `linux_shell.rs` reads the bus on a thread of its own, answers the tray's calls there, and hands clicks to the UI thread through `queue_shell_event`.
4. [x] **Notifications:**
   - Windows: as D0033 decides, toast notifications through WinRT, with the application's id registered for the user, or balloon notifications from the tray icon;
   - macOS: `UNUserNotificationCenter`, which needs the application to run from a bundle; when it does not, as with `cargo run`, notifications are logged and not shown, and the example says so;
   - Linux: `org.freedesktop.Notifications`, with actions for the buttons, and `ActionInvoked` and `NotificationClosed` for the answers;
   - a click brings the application's front window forward with `bring_to_front`, and runs the notification's command; a button runs its own;
   - `dovetail dev` makes the Start menu shortcut on Windows and runs the application from a bundle it makes on macOS, so notifications can be tried while developing (D0033).
   - Done in `dovetail-desktop/src/shell.rs`, with the prototype's platform code. Toasts are keyed by the notification's id, so they can be withdrawn, and their clicks come back through the activator. A balloon shows when toasts cannot, if a tray icon shows. Under `dovetail dev` the desktop makes the Start menu shortcut itself. Running from a bundle on macOS under `dovetail dev` is a follow-up.
5. [x] **The tray icon:**
   - Windows: `Shell_NotifyIconW`, with a hidden message-only window on the UI thread for its clicks, and added again when Explorer restarts (`TaskbarCreated`);
   - macOS: an `NSStatusItem` with an `NSMenu`, built from `MenuModel` with the code that makes the menu bar, and a template image so it follows a light or dark menu bar;
   - Linux: a `StatusNotifierItem` registered with the watcher, with its menu through `com.canonical.dbusmenu`. GNOME shows one only with the AppIndicator extension: recorded as a known gap;
   - the menu: as D0033 decides, the system's own menu on Windows (`TrackPopupMenuEx`) and macOS, or one drawn by Dovetail.
   - Done: the system's own menus on Windows and macOS, and dbusmenu on Linux. The system is told only of changes to the icon. On Linux a `ContextMenu` call, from a host with no dbusmenu, is taken as a click, and a menu drawn by Dovetail is a follow-up.
6. [x] **The taskbar and dock icon:**
   - Windows: `ITaskbarList3`'s progress, its states, and an overlay icon for the badge;
   - macOS: `NSDockTile`'s `badgeLabel`, and a progress bar drawn in the tile;
   - Linux: `com.canonical.Unity.LauncherEntry`, which KDE and the Ubuntu dock show, with progress, a count and urgency. It needs the application's `.desktop` file name: recorded for packaging in [M27](../overviews/M27-packaging.md);
   - attention through winit's `request_user_attention`.
   - Done. The badge on Windows is a dot in the accent colour, with the number as its description for assistive tools. The desktop shows the state again when it changes or a window opens, and asks for attention again only when attention changes.
7. [x] **Running in the background:** while a tray icon shows, the application keeps running with no window open, whatever its `ExitPolicy`. The tray icon's menu can open a window again and quit.
   - Done: `should_end` and `would_end` are false while `tray_shown()`.
8. [x] **Components:**
   - `TrayIcon` in `dovetail-commands`, shown while the component is: its menu is made from commands, which stay enabled or disabled as elsewhere;
   - `notify(Notification)` in `dovetail-core`, called from anywhere on the UI thread, which gives a handle to withdraw the notification;
   - `TaskbarProgress` in `dovetail-documents`, which follows a task's progress on the taskbar or dock icon, and a `Badge` that sets the count.
   - Done. The progress component is called `TaskbarTask`, since `TaskbarProgress` is the core type it sets. Each component takes its state away when it goes.
9. [x] **Icons for the system:** a Dovetail icon or bitmap drawn at the sizes and scales each system asks for: Windows' tray and overlay sizes for the display's scale, macOS's template images, and Linux's ARGB pictures.
   - Done: `Icon::system_icon` and `Bitmap::system_icon` in `dovetail-image`. A one-colour icon is a template: macOS colours it, and on Windows and Linux the desktop inks it white or black for the system's light or dark mode.
10. [x] **Accessibility:** the tray icon has its tooltip as its name. Notifications and the taskbar are read by the system's own assistive tools, which the checks by hand confirm.
    - Done: the tooltip is given to each system as the icon's name. The checks by hand in step 14 confirm what screen readers read.
11. [x] **Testing tools:** `TestUi` and `TestWindows` list the notifications shown, click one or its buttons, open the tray icon's menu and choose an item, and read the taskbar's state.
    - Done: `notifications`, `click_notification`, `tray`, `click_tray`, `choose_from_tray` and `taskbar` on both, and `would_end` on `TestWindows`. A clicked notification goes, as on the systems.
12. [x] **Example:** a new `examples/tray`, a timer that runs from its tray icon, shows its progress on the taskbar or dock icon, and notifies when it ends. Its `--self-test`:
    - shows a notification and checks the system took it, where the system says;
    - sets the progress and a badge;
    - closes its window, checks it still runs, and opens the window again from the tray icon's command.
    - Add it to `examples/README.md` and the root README.
    - Done, with a CI step. A test cannot read what the system did with a notification, so the self-test checks what the application asked for. The prototype's `--check` asks the real systems.
   - The self-test passed in CI on Windows, Linux and macOS on commit `da79344` (2026-12-02), which meets criterion 5. Its first macOS run read the taskbar a moment before the notification's change reached it, so the self-test now waits for each change.
13. [x] **Tests**, listed under Testing below.
    - Done: unit tests in `dovetail-core`, `dovetail-image`, `dovetail-desktop` (toast XML and arguments, the menu, inking and the activator, and on Linux the dbusmenu layout and ARGB pictures) and `dovetail-documents`; `dovetail-testing/tests/shell.rs` without a window; and the example's self-test with real windows. The platform tests that ask the real systems are the prototype's `--check` for now. Tests of our own, ignored by default, are a follow-up.
14. [ ] **Checks by hand** on Windows, Linux (GNOME and KDE, X11 and Wayland) and macOS, then the report.
    - 2026-12-08: the checks by hand passed on Linux (GNOME and KDE, X11 and Wayland) and macOS, screen readers included. Still to do: the checks on Windows, then the report.
    - Follow-ups found while building, for the report:
      - `dovetail dev` running a macOS application from a bundle it makes, so notifications show while developing;
      - a tray menu drawn by Dovetail on Linux hosts with no dbusmenu, which now take a `ContextMenu` call as a click;
      - on macOS, each notification's buttons replace the categories set before, so an older notification's buttons may change;
      - the Windows badge shows a dot, not the number;
      - template icons are inked for the system's light or dark mode, not the taskbar's own colour, which can differ on Windows;
      - platform tests, ignored by default, that ask the real systems, in place of the prototype's `--check`.

## Prototypes and open decisions

Decided in [D0033](../../decisions/D0033-notifications-and-tray.md). The prototype, `prototypes/notify-tray`, and its [report](../../architecture/notify-tray-prototype.md) answer each question below; its recommendation is in the report.

- **D-Bus:** a small D-Bus client of Dovetail's own (the wire format, authentication, method calls and signals over a Unix socket, with no `unsafe`), or zbus, which AccessKit's Linux adapter already brings in. Using zbus directly is a new dependency, which [D0002](../../decisions/D0002-build-own-stack.md) allows only with a decision. The prototype measures how much our own client needs, and what zbus adds to build times when used directly.
  - Prototyped: our own client is about 840 lines, with 340 more for notifications, the tray icon and the taskbar entry. zbus adds no build time, since AccessKit builds it already, but it is asynchronous, with its own executor.
- **Notifications on Windows:** toast notifications need WinRT, called through COM by hand, and an application id registered for the user (`HKCU\Software\Classes\AppUserModelId`). Balloon notifications from the tray icon need only `Shell_NotifyIconW`, but have no buttons and need a tray icon. The prototype tries both.
  - Prototyped: both show. Toasts show for an application started with `cargo run` once its id and name are registered for the user, but their clicks did not come back. Naming a COM activator for the id stopped toasts showing at all. Balloons' clicks come back. With a Start menu shortcut carrying the id and the activator's class, toasts show and their buttons' clicks come back, through both the activator and the `Activated` event.
- **macOS without a bundle:** `UNUserNotificationCenter` refuses applications that do not run from a bundle. Decide whether `dovetail dev` runs the application from a bundle it makes, or whether notifications are only logged in development.
  - Prototyped: the code checks for a bundle and says so; not yet run on a Mac.
- **The tray icon's menu:** the system's own menu on Windows and macOS (native, and expected there), or a menu drawn by Dovetail in a window of its own (themed, and the same everywhere). Linux has no choice: dbusmenu is drawn by the desktop.
  - Prototyped: the system's menus on Windows and macOS. On Linux, an item with no dbusmenu is asked to show a menu of its own at `ContextMenu`, where one drawn by Dovetail could open.
- **Where the components live:** `TrayIcon` needs commands, so it belongs in `dovetail-commands`; `TaskbarProgress` follows tasks, which `dovetail-documents` shows. Decide whether a new package is clearer.

## Risks

- **Linux desktops differ.** GNOME shows no tray icons without an extension, and only some docks show progress. We record what each desktop shows, and an application can tell whether its tray icon is shown.
- **Toast notifications on Windows** need an application id and, for some features, a Start menu shortcut. If the registry key alone is not enough, notifications fall back to the tray icon's balloons until packaging in [M27](../overviews/M27-packaging.md) adds the shortcut.
- **COM and WinRT by hand** are easy to get wrong. Each object is small, and the prototype tests its reference counts with many notifications.
- **A D-Bus client of our own** is a protocol to keep correct. Its messages are tested against recorded ones from the real bus, and against `dbus-monitor` in the checks by hand.
- **Notifications are shown by the system, not the application,** so a test cannot see one on screen. Tests check what the application asked for, and the checks by hand check what was shown.

## Testing

- **Unit tests:** the D-Bus message format (if our own), dbusmenu's layout from a `MenuModel`, the icon sizes each system asks for, and `TaskbarState` from a task's progress.
- **Tests without a window** (`TestUi`): a notification's command runs when it is clicked, the tray icon's menu follows its commands' state, and a task's progress reaches the taskbar.
- **Tests with real windows** (`TestWindows`): the application keeps running with its window closed while a tray icon shows, and ends when the icon goes.
- **Platform tests,** ignored by default and run in CI where the system allows: a notification sent and withdrawn, a tray icon added and taken away, and progress set, each checking the system's answer.
- **The example's self-test,** run in CI on all three systems.
- **Checks by hand,** on Windows, Linux (GNOME and KDE, X11 and Wayland) and macOS:
  - a notification shows with its icon; a click brings the window forward and runs the command; each button runs its own;
  - the tray icon shows, its tooltip and menu work, and it comes back after Explorer restarts on Windows;
  - progress and the badge show on the taskbar or dock icon, and attention flashes it;
  - closing every window leaves the application running from its tray icon; Quit ends it;
  - a screen reader reads the tray icon's name and the notification.
  - 2026-12-08: passed on Linux (GNOME and KDE, X11 and Wayland) and macOS. Windows is still to do.

## Done when

Copied from the overview.

1. A notification shows with its title, text and icon, and clicking it brings the application to the front and runs its command, on Windows, Linux and macOS.
2. A tray icon shows its menu, and its commands run.
3. A task's progress shows on the taskbar or dock icon, and a badge shows a count.
4. An application can keep running from its tray icon with no window open.
5. The example's self-test checks what it can, and the plan lists the manual checks for the rest.
