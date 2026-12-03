# Notifications and the tray: prototype report

This report answers the open questions in the [M23 plan](../milestones/plans/M23-notifications-and-tray.md):

- should Linux's D-Bus be a client of Dovetail's own, or zbus, which AccessKit already brings in?
- toast notifications on Windows, or balloons from the tray icon?
- what happens on macOS when the application does not run from a bundle?
- the system's own menu for the tray icon, or one drawn by Dovetail?

[D0033](../decisions/D0033-notifications-and-tray.md) decides them, with this report as its evidence.

The code is in `prototypes/notify-tray`. It is throw-away code, but it stays in the repository so these results can be checked again. Its `unsafe` code lives in `dovetail-desktop`'s platform modules, as [D0013](../decisions/D0013-scoped-unsafe-for-platform-code.md) requires: `platform/windows_shell.rs` and `platform/macos_shell.rs`. The prototype reaches them through `dovetail_desktop::prototype_shell`, which is hidden from the documentation and, since M30, there only with the `prototypes` feature and will be replaced by M23's real interface. Linux's parts use a D-Bus client in the prototype itself, `dbus.rs` and `linux.rs`, which need no `unsafe`.

Run it by hand:

```sh
cargo run -p prototype-notify-tray
cargo run -p prototype-notify-tray -- --shortcut
```

On Windows, `--shortcut` makes a Start menu shortcut so toast clicks come back (see below), and `--activator` tries the registry's `CustomActivator` instead.

The application runs from its tray icon. The icon's menu shows the window again, shows a notification with two buttons, shows a balloon (Windows), steps the taskbar's progress through its states, shows or hides a badge, asks for attention, and quits. Closing the window leaves it running. Every event is logged to stderr.

Run it without a person with `--check`. It shows each in turn, checks what the system answers, closes the window, opens it again through the menu's command, and ends. It moves no pointer and presses nothing, so it cannot click a notification or the tray icon: those are checks by hand.

`--slow` runs the same check with eight seconds between the toast, the balloon and the rest, so a person can watch each, and keeps running from the tray icon until Quit. It also logs whether Windows is holding notifications back (`SHQueryUserNotificationState`).

Every event is also added to `dovetail-notify-tray.log` in the temporary folder (`$TMPDIR` on macOS, `%TEMP%` on Windows, `/tmp` on Linux), with each copy's process id.

macOS shows notifications only for an application that runs from a bundle. To check them, package the prototype with M27's command. It has its own identity, so no other application is touched. Then open it from the Applications folder and read the log file:

```sh
cd prototypes/notify-tray
cargo run -p dovetail-cli --bin dovetail -- build --package
```

On Windows, use `--shortcut` from `cargo run` instead. The installed package's shortcut carries the identity's id, not the prototype's own.

## The question

- **Linux:** notifications, tray icons and taskbar progress all go through D-Bus. Dovetail has no D-Bus code. AccessKit's Linux adapter uses zbus 5.19, so zbus is already built into every Linux build, but [D0002](../decisions/D0002-build-own-stack.md) needs a decision before Dovetail uses it directly.
- **Windows:** toast notifications are WinRT objects, which need COM written by hand and an application id the system knows. Balloon notifications need only the tray icon, but have no buttons.
- **macOS:** `UNUserNotificationCenter` is the only notification interface that is not deprecated, and it refuses applications that do not run from a bundle, which is how `cargo run` and `dovetail dev` run them.
- **The menu:** Windows and macOS have their own menus for a tray icon. Dovetail draws its menus in the window everywhere but the macOS menu bar.

## The design tried

- **Windows** (`windows_shell.rs`):
  - a hidden message-only window, made on the UI thread, whose messages winit's loop hands on like any other window's;
  - the tray icon with `Shell_NotifyIconW` (version 4), an icon made from RGBA pixels with `CreateIcon`, and its menu with `TrackPopupMenuEx`;
  - balloons with `NIF_INFO`;
  - toasts: the application's id and name registered under `HKCU\Software\Classes\AppUserModelId`, then WinRT's `ToastNotificationManager`, `XmlDocument` and `ToastNotification`, called through COM by hand, with an `Activated` handler of our own, which the system calls on a thread of its own;
  - progress and an overlay icon with `ITaskbarList3`;
  - attention with winit's `request_user_attention`.
- **macOS** (`macos_shell.rs`):
  - an `NSStatusItem` with a template image and an `NSMenu`, whose items call a target class of our own, as the menu bar's do;
  - the dock tile's `badgeLabel`;
  - notifications with `UNUserNotificationCenter`: a delegate class of our own for clicks and for showing notifications while the application is in front, buttons as a notification category, and the blocks its callbacks need, made by hand as global blocks.
- **Linux** (`dbus.rs`, `linux.rs`):
  - a D-Bus client: the wire format, message headers, the session bus's address, `EXTERNAL` authentication, calls, replies, signals, and answering calls to objects we serve, over a Unix socket from the standard library;
  - notifications with `org.freedesktop.Notifications`, and its `ActionInvoked` and `NotificationClosed` signals;
  - a `StatusNotifierItem` we serve ourselves, registered with the watcher, without dbusmenu: with no `Menu` property, the desktop calls `ContextMenu` on a right click, where a Dovetail-drawn menu could open;
  - progress and a count with `com.canonical.Unity.LauncherEntry`'s `Update` signal.

## Results

Run on 2026-11-30, on Windows 11 with one monitor at a scale of 1. `--check` passed:

| Check | Result |
|---|---|
| The tray icon | Added, with its menu set. The system gave its place on the taskbar: 32 × 48 pixels at the right. |
| Toast notifications | The application's id was registered for the user, and the toast was shown with no error. |
| Whether toasts are allowed | On the first run, just after the id was registered, the system could not say. On later runs it said they are allowed. |
| A balloon | Shown with no error. In the quick check it was not seen; with `--slow` it was (see below). |
| Taskbar progress | Each state was accepted: normal, paused, failed, unknown and none. |
| The badge | An overlay icon with its description was accepted, and taken away. |
| Attention | Asked for with no error. |
| Running with no window | The window was closed, and the application kept running. The menu's Show command opened it again. |
| The structures' sizes | `NOTIFYICONDATAW`, `WNDCLASSEXW` and `NOTIFYICONIDENTIFIER` have the sizes Windows expects, checked by a test. |
| A toast's XML | Escaped, with its buttons, checked by a test. |
| The D-Bus client's wire format | Values, padding, arrays, dictionaries, variants and messages are read back as they were written. The `Hello` message's header has the length the specification gives. |
| Type-checked for Linux and macOS (arm64) | Passed. |

### A balloon straight after a toast is not seen

In the quick check the balloon was sent a millisecond after the toast, and the person watching saw only the toast. With `--slow`, eight seconds apart, both were seen. Windows 11 shows a balloon as a notification too, and shows one at a time; the balloon most likely waited behind the toast, and went when the check took its tray icon away two seconds later. Whatever M23 shows should not depend on two notifications in quick succession, and a balloon lasts only as long as its tray icon.

### The tray icon's clicks and menu

In a run with `--slow`, a click on the tray icon opened the window again after it was closed, and the right-click menu opened and its Quit ended the application. Windows showed notifications (`SHQueryUserNotificationState` gave 5).

Each left click arrived twice, about 5 ms apart. With `NOTIFYICON_VERSION_4`, a click sends `NIN_SELECT` and the button's own `WM_LBUTTONUP`, and the prototype took both as clicks. It now takes only `NIN_SELECT` and `NIN_KEYSELECT`.

### Toasts show without a package, but their clicks do not come back

Registering the application's id and name under `HKCU\Software\Classes\AppUserModelId` was enough for Windows to show a toast from an application started with `cargo run`, with its name. No Start menu shortcut and no package was needed.

But clicks did not come back. In a run with `--slow`, the toast's body and its Snooze button were clicked, and the `Activated` handler was never called. Windows accepted the handler when it was added, and gave no error.

Windows tells unpackaged applications about clicks through a COM class of their own, named as the id's `CustomActivator`, whose `INotificationActivationCallback::Activate` it calls. The prototype tried that: the class's id under the application id, the class under `HKCU\Software\Classes\CLSID` with this program as its `LocalServer32`, and the class registered with `CoRegisterClassObject` while the program runs. COM took the registration. But from then on Windows showed no toast at all, as a banner or in the notification centre, though it accepted each one without an error. Without it, with the `CustomActivator` value taken away, toasts showed again. The prototype now leaves the activator out unless run with `--activator`.

### A Start menu shortcut brings toast clicks back

Microsoft's documentation asks unpackaged programs whose toasts are clicked for a Start menu shortcut to the program, carrying the application id (`System.AppUserModel.ID`) and the activator's class (`System.AppUserModel.ToastActivatorCLSID`). `--shortcut` makes one, with `IShellLinkW`, its property store and `IPersistFile`, in the user's Start menu folder. The class is registered as before, under `LocalServer32` and with `CoRegisterClassObject`, and no `CustomActivator` is named.

With it, run with `--slow` on 2026-11-30:

- toasts showed, the first and one from the menu's Notify;
- each Snooze click came back twice, 2 ms apart: through the activator, with the button's arguments, and through the toast's `Activated` event;
- a click on the balloon came back as the balloon's click, and also through the activator with empty arguments: Windows shows a balloon as a toast of the same application id.

So an application whose toasts are clicked needs the shortcut, which packaging in R01 makes, and `dovetail dev` can make while developing. The real code takes clicks from one of the two ways only: the activator, which also serves a click after the application has ended, once that is wanted. A balloon's click is told apart from a toast's by its empty arguments.

Clicking a toast's body, not a button, also came back with the shortcut, checked by hand on 2026-12-02.

The prototype leaves these, which can be deleted: under `HKCU\Software\Classes`, `AppUserModelId\Dovetail.Prototype.NotifyTray` and `CLSID\{6D1A1F0B-5C2E-4E8B-9F3A-2B7C1D0E4A51}`; and the shortcut `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Dovetail tray prototype.lnk`, which a run without `--shortcut` takes away.

A click on a toast after the application has ended needs the system to start it again, through a COM server registered for it. That is left out of M23, as its overview says.

### zbus is asynchronous

zbus brings its own asynchronous runtime: `async-io`, `async-executor`, `async-channel`, `event-listener` and others. All of them are already built into Linux builds through AccessKit, so using zbus directly costs no build time. But its interface is asynchronous, and Dovetail's UI thread is not. Each call would be run on zbus's executor and handed back to the UI thread, which is the same work our own client does with a thread and a socket.

### Our own D-Bus client is small

The client, with its wire format, connection and authentication, is about 840 lines without its tests. Notifications, the tray icon and the taskbar entry on top of it are about 340 lines. dbusmenu, which a menu drawn by the desktop needs, is not done: it is a tree of items with properties and a layout call. At a guess, it would be about another 300 lines.

### Linux's tray icon can do without dbusmenu

The StatusNotifierItem specification says a host calls `ContextMenu(x, y)` on a right click when an item has no `Menu` property. An application can then open a menu of its own there. It would be drawn by Dovetail in a window of its own, as M23's open question asks for Windows and macOS. The checks by hand will show whether each desktop calls it.

## Measurements

| Part | Lines, without tests |
|---|---|
| Windows: message window, tray icon, menu, balloons, toasts and taskbar | 1,196 |
| macOS: status item, menu, badge and notifications | 759 |
| Linux: D-Bus client | 837 |
| Linux: notifications, tray icon and taskbar entry | 342 |

### Checks by hand

| Check | Windows | Linux (GNOME) | Linux (KDE) | macOS |
|---|---|---|---|---|
| The tray icon shows, with its tooltip, and is sharp at 100 % and 150 % | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 |
| A click on the icon opens the window | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 | n/a: the menu opens |
| A right click opens the menu, and each item works | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 |
| The menu closes when clicking elsewhere | Passed, 2026-12-02 | n/a | n/a | Passed, 2026-12-02 |
| A notification shows with the application's name, title and text | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 |
| Clicking it opens the window; each button logs its id | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 |
| A balloon shows, and clicking it opens the window | Passed, 2026-12-02 | n/a | n/a | n/a |
| Progress shows on the taskbar button or dock, in each state | Passed, 2026-12-02 | Passed on the Ubuntu dock, 2026-12-02 | Passed, 2026-12-02 | n/a yet |
| The badge shows on the taskbar button or dock | Passed, 2026-12-02 | Passed on the Ubuntu dock, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 |
| Attention flashes the taskbar button or bounces the dock icon | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 |
| Restart Explorer: the tray icon comes back | Passed, 2026-12-02 | n/a | n/a | n/a |
| Without the AppIndicator extension, GNOME's answer to registering the icon | n/a | Passed, 2026-12-02 | n/a | n/a |
| A screen reader reads the tray icon's name and the notification | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 | Passed, 2026-12-02 |

## What decides

- **D-Bus:** both work, and neither adds build time. Our own client keeps the UI thread's model simple and is small. zbus is complete, tested and kept up to date by others, but asynchronous.
- **Windows notifications:** toasts show for an unpackaged application once its id is registered for the user, and have buttons. Their clicks come back only with a Start menu shortcut carrying the id and the activator's class. Balloons need a tray icon and have no buttons, but their clicks come back without a shortcut.
- **macOS:** notifications need a bundle. `dovetail dev` could run the application from a bundle it makes, so notifications can be tried during development.
- **The menu:** Windows and macOS give native menus for free. Linux's desktops draw dbusmenu menus themselves, but without dbusmenu they ask the application to show one.

## Recommendation

For D0033, which accepted it on 2026-12-02 ([D0033](../decisions/D0033-notifications-and-tray.md)):

1. **D-Bus:** our own client, in `dovetail-desktop`, with no `unsafe`, on a thread of its own with a writer any thread can use. It serves M23's notifications, tray icon and taskbar entry, and [M24](../milestones/overviews/M24-printing.md)'s printing portal. If it grows past what is measured here, D0033 is replaced with a decision to use zbus.
2. **Windows notifications:** toasts, with the application's id, a Start menu shortcut carrying it and the activator's class, and the class registered while the application runs; clicks taken from the activator only. Packaging in R01 makes the shortcut, and `dovetail dev` makes one while developing. Balloons only when the system refuses toasts. No `CustomActivator` in the registry: with it, Windows showed no toasts.
3. **macOS notifications:** `UNUserNotificationCenter`. `dovetail dev` runs the application from a bundle it makes, so notifications work during development. Without a bundle, they are logged.
4. **The tray icon's menu:** the system's own menu on Windows and macOS, made from `MenuModel`. On Linux, dbusmenu, so the desktop draws it, with a menu drawn by Dovetail at `ContextMenu` where dbusmenu is not shown.
5. **Taskbar progress:** `ITaskbarList3` on Windows, the dock tile on macOS (progress drawn in the tile is still to try), and `LauncherEntry` on Linux, which needs the application's `.desktop` file from packaging.
6. **Tests:** what the application asks for is tested with the fakes in `dovetail-core`. What the system shows is tested by this prototype's `--check` and by hand.
