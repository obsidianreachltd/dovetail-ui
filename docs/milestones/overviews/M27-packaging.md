# M27 — Packaging

| Field | Value |
|---|---|
| ID | M27 |
| Status | In progress |
| Depends on | M05, M17, M21, M23 |
| Plan | [M27 plan](../plans/M27-packaging.md) |
| Report | — |

## Summary

Make `dovetail build` package an application for installing on Windows, Linux and macOS. The package carries the application's identity: its name, id, version, icon and file types, declared once in its `Cargo.toml`.

## Why it matters

- **The first release needs it:** [R01](R01-first-release.md) requires CI to package the validation editor, and the packages to install and run on a clean machine. Today `dovetail build` only runs `cargo build`.
- **Other milestones wait for it:**
  - [M21](M21-files-from-the-system.md) needs the application's file types registered, so the system opens its files with it and lists them as recent.
  - [M23](M23-notifications-and-tray.md)'s prototype found that, on Windows, a notification's click reaches the application only when a Start menu shortcut carries its id. An installer is the right place to make that shortcut.
  - macOS sends open-file events and shows notifications only for an application in a bundle.
- **One place for identity:** the M21 and M23 prototypes each made up an id and a name. A real application should declare them once.
- **What developers expect:** a framework for desktop applications should take an application as far as an installer, not stop at an executable.

## What it includes

- **The application's identity** in `[package.metadata.dovetail]` in its `Cargo.toml`:
  - its name, id, version and publisher;
  - its icon;
  - its file types, each with a name, extensions and an icon;
  - a starting set, which `dovetail new` writes.
- **Reading the identity at run time:** the desktop crate gives the application's name and id to M21 and M23 instead of each asking for them.
- **Windows:**
  - an executable with its icon, version details and a manifest, including DPI awareness, built into it;
  - an installer for one user that needs no administrator, with a Start menu shortcut carrying the application's id and notification class, and registered file types;
  - uninstalling, which removes what installing added.
- **macOS:**
  - a `.app` bundle with `Info.plist`, an `.icns` icon made from the application's icon, and its document types;
  - a disk image to install from;
  - signing and notarisation, as steps that run with the developer's own keys when they are given.
- **Linux:**
  - a `.desktop` file, icons at the usual sizes, and a MIME type for each file type;
  - an archive that installs into the user's own folders, and one packaging format to be chosen in the plan, such as AppImage or Flatpak.
- **The command:** `dovetail build --package`, which builds in release and makes the package for the system it runs on.
- **CI:** packages an example with file types on each system, installs it, checks it and uninstalls it, and keeps the packages. R01 packages the validation editor the same way.
- **Checks by hand:** installing, running, opening a file from the file manager, and uninstalling, on a clean machine of each system.

## What it leaves out

- Building packages for other systems from one machine, which comes after the first release ([goals](../../vision/goals.md#first-release-and-later)).
- Updating an installed application.
- Application stores: the Microsoft Store, the Mac App Store, Flathub and Snapcraft.
- Installing for every user of a machine, which needs an administrator.
- The developer's signing keys and certificates, which they provide.

## Done when

1. `dovetail build --package` makes an installable package of a new project on Windows, Linux and macOS.
2. The installed application shows its own name and icon in the system's launcher, task switcher and notifications.
3. Opening a file of a declared type from the system's file manager opens it in the application, on all three systems.
4. On Windows, clicking a notification brings the installed application to the front and runs its command.
5. Uninstalling removes the application, its shortcut and its file types.
6. CI packages an example application with file types on all three systems, as R01 will package the validation editor.
