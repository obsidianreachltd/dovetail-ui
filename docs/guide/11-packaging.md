# 11. Packaging

A program that runs under `cargo run` is not yet something people can install. In this last chapter Garden Planner says who it is, gets an icon, and becomes an installer for Windows, a disk image for macOS, and an archive for Linux, each made with one command.

## Who the application is

An application says who it is in its `Cargo.toml`, under `[package.metadata.dovetail]`:

<!-- sample: Cargo.toml#identity -->
```toml
# Who the application is, for `dovetail build --package` and for the
# system while it runs. The id never changes once people have installed it.
[package.metadata.dovetail]
name = "Garden Planner"
id = "dev.dovetailui.examples.garden"
publisher = "Dovetail UI examples"
icon = "icon.svg"
description = "Plan what grows where in a garden"

# Gardens are saved as .garden files, which the system opens with it.
[[package.metadata.dovetail.file-types]]
name = "Garden"
extensions = ["garden"]
mime = "application/x-dovetail-garden"
role = "editor"
```

- **`name`** is what people see: in the Start menu, the Dock, the launcher and Installed apps.
- **`id`** names the application to the system, in reverse-domain form. Choose it once: the system keeps settings, notifications and file types under it, so changing it later makes a different application.
- **`publisher`** is who makes it.
- **`icon`** is an SVG, or a PNG at least 512 pixels square. Packaging makes each system's sizes and formats from it.
- **`description`** is a sentence about what it does.
- **`version`** is optional. It is the version the system shows for the installed application, and part of each package's file name. Without it, the crate's own `version`, in `[package]`, is used. Give one here only when the two should differ.
- **`file-types`** are the files it opens. Here, `.garden` files open in Garden Planner when they are double-clicked, as `editor`. An application that only shows a kind of file says `viewer`.

The program reads the same identity while it runs, so its windows, notifications and taskbar entry match what is installed, even under `cargo run`:

<!-- sample: src/bin/chapter-10.rs#identity -->
```rust
// Who the application is, from Cargo.toml, for the system to see.
dovetail::set_identity(dovetail::identity!());
```

Projects made by `dovetail new` have both already, with an `icon.svg` to replace with your own.

## Making the package

From the project's folder:

```sh
dovetail build --package
```

This makes an optimised build and packages it for the system it runs on, in `target/dovetail/package`. It prints where each file is, and any notes about what it could not do. Build on each system for its package: CI on Windows, Linux and macOS is the usual way.

### Windows

The package is an installer: one `.exe`.

- It installs for the one user, without needing an administrator, into `%LOCALAPPDATA%\Programs`.
- It adds a Start menu entry, the file types, and an entry in Installed apps, from which it can be uninstalled. Uninstalling takes away exactly what was installed.
- `--quiet` installs without asking, for scripts.

The installer is not signed. Windows SmartScreen warns about unsigned programs from the internet, with "Windows protected your PC", until the user chooses "Run anyway". To avoid the warning, sign the installer with a code-signing certificate of your own, for example with Microsoft's `signtool`, before you share it.

### macOS

The package is `Garden Planner.app`, in a disk image (`.dmg`) with a link to Applications for dragging it there.

- **Both processors:** the program runs on Intel and Apple processors when both Rust targets are installed (`rustup target add x86_64-apple-darwin aarch64-apple-darwin`). Otherwise it is for the processor it was built on, and the command says so.
- **Signing:** the bundle is always signed. With no identity it is signed *ad hoc*, which runs on your own Mac. To share it, set `DOVETAIL_SIGN_IDENTITY` to your Developer ID, and set `DOVETAIL_NOTARY_PROFILE` to a `notarytool` profile to have Apple notarise it. Without these, Gatekeeper refuses to open it on other Macs until the user allows it in System Settings.
- `--no-sign` leaves signing out, and `--target` builds for one processor. An unsigned bundle is for signing later with other tools: macOS refuses its notifications, so leave `--no-sign` out to try them.

### Linux

The package is a `.tar.gz` holding the program, its `.desktop` file, its file types, its icons, and `install.sh` and `uninstall.sh`, which install it under `~/.local` for the one user. Where `appimagetool` is installed, an AppImage is made too, which runs without installing.

## Checking it

Install the package on each system and check, by hand:

- the application starts from the Start menu, the Applications folder or the launcher, with its icon and name;
- double-clicking a `.garden` file opens it in Garden Planner;
- it uninstalls cleanly.

Dovetail's own CI packages an example on all three systems, installs it, opens a file in it, and uninstalls it, with the `package-check` tool in `tools/`. A project of your own can do the same.

## What you have

Garden Planner, finished: a document-based desktop application with a data table, commands and undo, dock panels and a settings window, a GPU-drawn plan, keyboard access throughout, tests, and packages for Windows, macOS and Linux.

From here:

- the [examples](../../examples/README.md) show more of each part, such as the data views with a hundred thousand rows and the GPU canvas with thousands of shapes. Some do what Garden Planner does not:
  - [printing](../../examples/printing/src/main.rs): a report in a print preview, printed through the system's dialog, and saved as PDF;
  - [rich text](../../examples/rich-text/src/main.rs): styled text with links, and an editor with a formatting toolbar that reads and writes Markdown;
  - [tray](../../examples/tray/src/main.rs): an icon in the system tray or the menu bar, with its own menu, notifications, and progress and a count on the taskbar button or Dock icon;
  - [files](../../examples/files/src/main.rs): text files dropped from the file manager, taken or refused while they are over the window, and files from the command line or a second copy;
  - [languages](../../examples/languages/src/main.rs): messages with placeholders and plurals, numbers and dates in each language's way, and a window mirrored for Arabic;
- the [architecture documents](../architecture/overview.md) explain how Dovetail works;
- the [milestones](../milestones/README.md) show what is built, and what comes next.
