# M23 — Notifications and the tray

| Field | Value |
|---|---|
| ID | M23 |
| Status | In progress |
| Depends on | M08, M11, M17, M19 |
| Plan | [M23 plan](../plans/M23-notifications-and-tray.md) |
| Report | — |

## Summary

Let applications reach the user outside their windows: system notifications, an icon in the system tray or menu bar, and progress, a badge or a request for attention on the taskbar or dock icon.

## Why it matters

- **What applications need:** a long task that finishes while its window is hidden should say so. Tools that run in the background need a tray icon with a menu.
- **Progress outside the window:** Windows' taskbar and macOS's dock can show the progress of [M11](M11-documents.md)'s tasks and a count of things to look at.
- **The first release:** since 2026-11-30, [R01](R01-first-release.md) includes it. The validation editor shows a long save's progress on its taskbar or dock icon, and a notification when it ends while the window is hidden.
- **Each system does it differently,** and on Linux it all goes through D-Bus, which Dovetail does not use yet. The same D-Bus connection serves [M24](M24-printing.md)'s printing on Linux.

## What it includes

- **Notifications:** a title, text and icon, with a click that brings the application to the front and runs a command, and up to two buttons where the system allows it.
- **A tray icon:** in Windows' notification area, macOS's menu bar and Linux's status notifier, with a tooltip, a menu made with `dovetail-commands`, and a click.
- **The taskbar and dock icon:** progress, a badge with a count, and asking for attention.
- **Running in the background:** an application that keeps running with its windows closed, from its tray icon, with M19's exit policy.
- **Testing:** notifications, the tray icon and the taskbar's state can be checked in tests without the system, as the clipboard can.
- **An example** with a `--self-test` for what can be checked from inside the program.

## What it leaves out

- Notifications sent from a server while the application is not running.
- Clicking a notification after the application has ended, which needs the system to start it again.
- Widgets on the desktop, and the system's own widget areas.
- Registering the application with the system, such as its name and icon for notifications on Windows and its bundle on macOS, beyond what running it needs. Installers are part of packaging in [R01](R01-first-release.md).

## Done when

1. A notification shows with its title, text and icon, and clicking it brings the application to the front and runs its command, on Windows, Linux and macOS.
2. A tray icon shows its menu, and its commands run.
3. A task's progress shows on the taskbar or dock icon, and a badge shows a count.
4. An application can keep running from its tray icon with no window open.
5. The example's self-test checks what it can, and the plan lists the manual checks for the rest.
