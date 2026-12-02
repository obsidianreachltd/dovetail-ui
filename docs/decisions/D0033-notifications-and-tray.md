# D0033 — Notifications and the tray: our own D-Bus client, toasts with a shortcut on Windows, bundles on macOS, and the system's menus

| Field | Value |
|---|---|
| ID | D0033 |
| Status | Accepted |
| Date | 2026-12-02 |

## Context

M23 lets applications reach the user outside their windows: system notifications, an icon in the tray or menu bar, and progress, a badge or a request for attention on the taskbar or dock icon ([M23 plan](../milestones/plans/M23-notifications-and-tray.md), step 1). Its plan left five questions open:

- whether Linux's D-Bus is a client of our own or zbus, which AccessKit already brings in;
- toast notifications on Windows, or balloons from the tray icon;
- what happens on macOS when the application does not run from a bundle;
- the system's own menu for the tray icon, or one drawn by Dovetail;
- which packages the components live in.

The prototype, `prototypes/notify-tray`, answered the first four. Its [report](../architecture/notify-tray-prototype.md) has the results. The checks by hand passed on Windows on 2026-12-02, and on Linux (GNOME and KDE) and macOS the same day. On macOS the prototype was run from a bundle that M27's packaging made.

Since the prototype, [M24](../milestones/overviews/M24-printing.md) moved its D-Bus client into `dovetail-desktop` for the printing portal ([D0034](D0034-printing.md)). [D0035](D0035-packaging.md) gives each application an identity, and its Windows installer makes a Start menu shortcut that carries the application's id and the toast activator's class.

## Decision

Each system's own notifications, tray icon and taskbar are used through its own interfaces, with no new dependency. Linux uses our own D-Bus client. Applications describe what they want through interfaces in `dovetail-core`, which the desktop installs and tests replace with fakes.

- **D-Bus on Linux:**
  - **Our own client,** the one in `dovetail-desktop/src/dbus.rs`, with no `unsafe`.
  - **It gains a thread of its own** that reads the bus, and a writer any thread can use. Replies and signals are handed to the UI thread through the event loop, as other messages from outside are.
  - **It serves** M23's notifications, tray icon and taskbar entry, and M24's printing portal.
  - **If it grows** well past the size measured in the prototype, about 840 lines and 340 more for M23's parts, a new decision replaces this one with zbus.
- **Notifications:**
  - **Windows: toasts,** through WinRT called by hand through COM. The application's id and name are registered for the user. Clicks come back through the activator's COM class only, registered while the application runs, and never through the toast's `Activated` event as well, so each click arrives once. A balloon's click is told apart by its empty arguments.
  - **The Start menu shortcut,** carrying the id and the activator's class, is needed for clicks to come back. D0035's installer makes it. `dovetail dev` makes one while developing.
  - **No `CustomActivator` in the registry:** with it, Windows showed no toasts at all.
  - **Balloons** from the tray icon are used only when the system refuses toasts.
  - **macOS: `UNUserNotificationCenter`.** It needs the application to run from a bundle. `dovetail dev` runs the application from a bundle it makes, so notifications work while developing. Without a bundle, as with `cargo run`, notifications are logged and not shown.
  - **Linux: `org.freedesktop.Notifications`,** with actions for the buttons, and `ActionInvoked` and `NotificationClosed` for the answers.
  - **A click** brings the application's front window forward with `bring_to_front`, and runs the notification's command. A button runs its own.
- **The tray icon:**
  - **Windows:** `Shell_NotifyIconW` (version 4), with a hidden message-only window on the UI thread. Only `NIN_SELECT` and `NIN_KEYSELECT` count as clicks. The icon is added again on `TaskbarCreated`, when Explorer restarts.
  - **macOS:** an `NSStatusItem` with a template image.
  - **Linux:** a `StatusNotifierItem` served by the application and registered with the watcher. GNOME shows none without the AppIndicator extension, a known gap that an application can detect.
- **The tray icon's menu:**
  - **Windows and macOS:** the system's own menu, made from `MenuModel`: `TrackPopupMenuEx`, and an `NSMenu` built with the menu bar's code.
  - **Linux:** `com.canonical.dbusmenu`, so the desktop draws it. Where a desktop calls `ContextMenu` instead, a menu drawn by Dovetail opens there.
- **The taskbar and dock icon:**
  - **Windows:** `ITaskbarList3`'s progress and states, and an overlay icon for the badge.
  - **macOS:** `NSDockTile`'s `badgeLabel`, and progress drawn in the tile's view, which the prototype did not try.
  - **Linux:** the `com.canonical.Unity.LauncherEntry` signal, with progress, a count and urgency. It names the application's `.desktop` file from D0035's identity. The Ubuntu dock and KDE show it.
  - **Attention:** winit's `request_user_attention`.
- **Where the components live:** no new package. `TrayIcon` is in `dovetail-commands`, because its menu is made from commands. `TaskbarProgress` and `Badge` are in `dovetail-documents`, beside `TaskProgress`, because they follow tasks. `notify` and the interfaces are in `dovetail-core`.
- **Running in the background:** while a tray icon shows, the application keeps running with no window open, whatever its `ExitPolicy`.

## Consequences

- Notifications, the tray icon and the taskbar work on all three systems through their own interfaces, with no new dependency.
- On Windows, clicks on toasts come back only once the shortcut exists: from an installed package, or after `dovetail dev` has made it. Under plain `cargo run` a toast shows but its clicks are lost.
- On macOS, notifications show only from a bundle, which `dovetail dev` and packages give.
- On GNOME the tray icon shows only with the AppIndicator extension, and only some Linux docks show progress and the badge. Both are recorded as known gaps.
- The D-Bus client is ours to keep correct. Its messages are tested against ones recorded from the real bus.
- WinRT and COM by hand need `unsafe` in `platform/`, with a `// SAFETY:` comment on every block ([D0013](D0013-scoped-unsafe-for-platform-code.md)).
- A click on a notification after the application has ended, which needs the system to start it again, is left out of M23.

## Alternatives considered

- **zbus:** complete and kept up to date by others, and it adds no build time, since AccessKit builds it already. But it is asynchronous, with its own executor, and each call would be handed back to the UI thread, which is the same work our own client does with a thread and a socket.
- **Balloons only on Windows:** their clicks come back without a shortcut, but they have no buttons and need a tray icon. They are kept as the fallback.
- **A `CustomActivator` in the registry, with no shortcut:** COM took the registration, but Windows then showed no toasts at all.
- **Taking clicks from the toast's `Activated` event:** it does not fire without the shortcut either, and with both, each click came back twice.
- **Logging notifications in development on macOS, with no bundle:** simpler, but notifications could not be tried until an application is packaged.
- **A tray menu drawn by Dovetail everywhere:** themed and the same on each system, but Windows and macOS users expect the system's menu, which comes for free. Linux's desktops draw dbusmenu themselves.
- **A new package for the shell's components:** `TrayIcon` needs commands and `TaskbarProgress` follows tasks, which already have their packages.
