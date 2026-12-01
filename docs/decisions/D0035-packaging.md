# D0035 — Packaging: the identity in Cargo.toml, a dovetail-package crate, our own Windows installer, macOS bundles and Linux archives

| Field | Value |
|---|---|
| ID | D0035 |
| Status | Accepted |
| Date | 2026-12-01 |

## Context

M27 makes `dovetail build --package` package an application for installing ([M27 plan](../milestones/plans/M27-packaging.md), step 1). Its plan left six questions open:

- what the Windows installer should be;
- how resources get into a Windows program with no build script;
- how a program knows its identity at run time;
- which Linux format to make besides the archive;
- where packaging code lives;
- whether macOS programs are built for both processors.

The prototype in `prototypes/package` packaged `example-documents` on all three systems. Its [report](../architecture/package-prototype.md) has the results. Its checks by hand passed on Windows, macOS and Linux.

## Decision

### The identity is in `Cargo.toml`

- An application declares itself in `[package.metadata.dovetail]`:
  - `name`, `id` (reverse-domain), `publisher` and `icon` (an SVG, or a PNG of at least 512 × 512);
  - an optional `description` and `version`, which defaults to the package's;
  - `file-types`, each with a name, extensions, a MIME type and a role, `editor` or `viewer`.
- **Packaging** reads the identity through `cargo metadata`.
- **At run time**, a program reads its own manifest's text, compiled in with `include_str!`, through a `dovetail::identity!()` macro. This works under `cargo run`, `dovetail dev` and once installed, and took 33 µs in the prototype.
- **The toast activator's COM class** is a GUID made from the id, so every version keeps it.

### A new package, `dovetail-package`

- It holds:
  - reading the identity;
  - making icons in each system's formats;
  - Windows resources;
  - the macOS bundle's files and the Linux files;
  - the archives.
- The `dovetail` command depends on it. It therefore links `dovetail-image`, for icons, PNG and deflate, and through it `dovetail-core`. The command is no longer stand-alone, and [crates.md](../architecture/crates.md) says so.

### Windows

- **Resources** are written into the finished program with `UpdateResourceW`, from `dovetail-desktop`'s platform code ([D0013](D0013-scoped-unsafe-for-platform-code.md)):
  - the icon;
  - the version details;
  - a manifest asking for per-monitor DPI awareness v2, UTF-8, long paths and common controls 6.

  This works with the MSVC and GNU toolchains, where a `.res` file links with MSVC only.
- **Installing:** an installer of Dovetail's own, a small program built on `dovetail-desktop` with the application's files appended and compressed.
  - It installs for one user, with no administrator, into `%LOCALAPPDATA%\Programs\<name>`.
  - It makes the Start menu shortcut, carrying the application id and the activator.
  - It registers the activator's class and the file types under `HKCU\Software\Classes`, and adds the entry in Installed apps.
  - It lists what it did in `install.txt`, and the uninstaller takes away exactly that.
  - The uninstaller's temporary copy deletes itself after it ends.
  - The installer shows a small Dovetail window, and takes `--quiet` for scripts.
- **Signing** is the developer's, with their certificate, as a step `dovetail build` runs when it is given. Unsigned installers bring SmartScreen's warning, which the documentation explains.

### macOS

- **The bundle** is `<name>.app`, with an `Info.plist` carrying the identifier, the versions, the document types and an exported type for each of the application's own file types, and an `.icns` icon.
- **Both processors:** the program is universal when both Rust targets are installed, joined with `lipo`. Otherwise it is for the processor it was built on, and `dovetail build` says so.
- **Signing:**
  - always signed, ad hoc unless `DOVETAIL_SIGN_IDENTITY` names the developer's identity, with the hardened runtime;
  - notarised and stapled when `DOVETAIL_NOTARY_PROFILE` names a `notarytool` profile.
- **The disk image** is made with `hdiutil`, with a link to `/Applications`.

### Linux

- **Always:** a `.tar.gz` holding:
  - the program;
  - a `.desktop` file;
  - shared-mime-info XML;
  - icons at the hicolor theme's sizes;
  - `install.sh` and `uninstall.sh`, which install under `~/.local`.
- **Where `appimagetool` is installed:** an AppImage too. Flatpak is a follow-up.
- The program sets its window class to the id, so the taskbar matches the `.desktop` file.

### PNGs are compressed

`dovetail-image`'s `encode_png` compresses with its deflate, so icons are small. The prototype's `.icns` file was 5.7 MB with stored PNGs.

## Consequences

- One section of `Cargo.toml` names the application everywhere: in its packages, and at run time for M21's single running copy and M23's notifications.
- **The `dovetail` command** is larger, and builds with part of the framework. Its tests run with the workspace's.
- **We keep an installer of our own.** It must ask a running copy to close, through M21, before it replaces or removes it.
- **Programs are unsigned** unless developers sign them, so users see warnings on Windows and macOS. Dovetail cannot change that.
- **Tools:** packaging needs no tools beyond the system's own: `codesign` and `hdiutil` on macOS. The optional extras are `appimagetool` and the developer's certificates.

## Alternatives considered

- **An MSI made with WiX:** well known, but WiX must be installed, and its sources are XML we would write. WiX was not installed for the prototype.
- **MSIX:** the system's own format, but it must be signed with a certificate the machine trusts even to try it, and it runs the program in a container that moves its files.
- **A program that installs itself from a ZIP file:** it saves the installer's 326 KB, but users must run it once by hand.
- **A `.res` file passed to the linker:** this works with MSVC only, since GNU's linker does not read `.res` files.
- **Environment variables set by `dovetail build` for the identity:** these are missing under plain `cargo run`.
- **A stand-alone command that copies what it needs:** this would mean a second copy of the icon, PNG and deflate code.
- **Always universal macOS programs:** these double the build time, and need both targets installed.
