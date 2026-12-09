# M27 — Packaging

| Field | Value |
|---|---|
| ID | M27 |
| Status | In progress |
| Depends on | M05, M17, M21, M23 |
| Last updated | 2026-12-09 |

## Summary

Makes `dovetail build --package` package an application for installing on Windows, Linux and macOS. The package carries the application's identity (name, id, version, icon and file types), declared once in its `Cargo.toml` and also read at run time. [R01](R01-first-release.md) needs CI to package the validation editor; [M21](M21-files-from-the-system.md)'s file types, [M23](M23-notifications-and-tray.md)'s notification clicks on Windows and macOS's open-file events all need an installed application.

## Scope

- **In:** the identity in `[package.metadata.dovetail]`, written by `dovetail new`, read at run time.
- **In:** Windows: icon, version details and manifest in the program; a per-user installer with a Start menu shortcut and file types; an uninstaller.
- **In:** macOS: a `.app` bundle, `.icns`, document types, a disk image, signing and notarisation with the developer's keys.
- **In:** Linux: a `.desktop` file, hicolor icons, MIME types, a `.tar.gz` installing into `~/.local`, and an AppImage.
- **In:** CI that packages, installs, checks and uninstalls an example on each system.
- **Out:** building packages for other systems from one machine (after the first release).
- **Out:** updating an installed application.
- **Out:** application stores.
- **Out:** installing for every user, which needs an administrator.
- **Out:** the developer's signing keys and certificates.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | `dovetail build --package` makes an installable package of a new project on Windows, Linux and macOS. | Met | The new-project test packages a new project on each system in CI. |
| 2 | The installed application shows its own name and icon in the system's launcher, task switcher and notifications. | Partly met | Checked by hand on Linux and macOS (2026-12-08). Windows notifications still to check. |
| 3 | Opening a file of a declared type from the system's file manager opens it in the application, on all three systems. | Met | `package-check --open` in CI on all three systems; double-clicked `.board` checked by hand on all three (2026-12-02). |
| 4 | On Windows, clicking a notification brings the installed application to the front and runs its command. | Not met | Check by hand on Windows still to do. |
| 5 | Uninstalling removes the application, its shortcut and its file types. | Met | `package-check` uninstalls and checks; checked by hand on all three systems. |
| 6 | CI packages an example application with file types on all three systems, as R01 will package the validation editor. | Met | The `package` job in `.github/workflows/ci.yml` (first passed on commit `4153540`). |

## Decisions

### D0035 — Packaging: the identity in Cargo.toml, a dovetail-package crate, our own Windows installer, macOS bundles and Linux archives (Accepted, 2026-12-01)

- **Identity keys** in `[package.metadata.dovetail]`: `name` (shown to people), `id` (reverse-domain, such as `com.example.board-editor`), `publisher`, `icon` (SVG, or PNG of at least 512 × 512; Dovetail's own if missing), optional `description` and `version` (defaults to `package.version`), and `file-types`, each with a name, extensions, a MIME type, an icon and a role (`editor` or `viewer`). Each mistake names its key and what to give.
- **Reading it:** packaging reads it through `cargo metadata` (so workspaces and inherited fields work). At run time a program reads its own manifest's text, compiled in with `include_str!`, through `dovetail::identity!()`; this works under `cargo run`, `dovetail dev` and installed (33 µs).
- **The toast activator's COM class** is a GUID made from the id, so every version keeps it.
- **`dovetail-package`** holds identity, icons, Windows resources, the bundle's and Linux's files, and archives. The `dovetail` command depends on it, so it links `dovetail-image` and `dovetail-core` and is no longer stand-alone ([crates.md](../architecture/crates.md)).
- **Windows resources:** written into the finished program with `UpdateResourceW` from `dovetail-desktop`'s platform code: icon, `VS_VERSIONINFO`, and a manifest with per-monitor DPI awareness v2, UTF-8 code page, long paths, common controls 6 and supported systems. Works with MSVC and GNU.
- **Windows installer:** our own small program on `dovetail-desktop` with the application's files appended and compressed. Per-user, no administrator, into `%LOCALAPPDATA%\Programs\<name>`. Makes the Start menu shortcut with `System.AppUserModel.ID` and the activator class; registers the activator and a ProgID per file type under `HKCU\Software\Classes` (with `OpenWithProgids`, icon and `open` command with `"%1"`); calls `SHChangeNotify`; adds an `HKCU\...\Uninstall` entry. It records what it did in `install.txt`, and the uninstaller removes exactly that. A small Dovetail window, or nothing with `--quiet`. Installing a newer version replaces the old.
- **Windows signing** is the developer's step with their certificate. Unsigned installers bring SmartScreen's warning.
- **macOS bundle:** `<name>.app` with `Info.plist` (`CFBundleIdentifier`, `CFBundleName`, `CFBundleDisplayName`, both versions, `CFBundleExecutable`, `CFBundleIconFile`, `NSHighResolutionCapable`, `LSMinimumSystemVersion`, `CFBundleDocumentTypes` with roles, `UTExportedTypeDeclarations` for the application's own types) and an `.icns` (`icp4` to `ic10`).
- **macOS processors:** universal, joined with `lipo`, when both Rust targets are installed; otherwise the build machine's, and the command says so.
- **macOS signing:** always signed with the hardened runtime, ad hoc unless `DOVETAIL_SIGN_IDENTITY` names an identity. Notarised with `notarytool` and stapled when `DOVETAIL_NOTARY_PROFILE` names a keychain profile (needs a signing identity too). A missing key skips its step with a message; keys are never printed. `--no-sign` leaves it unsigned. Disk image by `hdiutil` with a link to `/Applications`.
- **Linux:** always a `<name>-<version>-<arch>.tar.gz` with the program, `<id>.desktop` (`Exec` with `%F`, `StartupWMClass` set to the id), shared-mime-info XML, hicolor icons, and `install.sh` and `uninstall.sh` into `~/.local` (running `update-desktop-database`, `update-mime-database` and `gtk-update-icon-cache` where present). An AppImage too where `appimagetool` is installed or named by `APPIMAGETOOL`. The program sets its window class to the id, so the taskbar matches the `.desktop` file.
- **PNGs are compressed:** `encode_png` uses `dovetail-image`'s deflate.
- **Consequences:** one section names the application everywhere, including M21's single running copy and M23's notifications. We keep our own installer. Programs are unsigned unless developers sign them. Packaging needs no tools beyond the system's (`codesign`, `hdiutil` on macOS); `appimagetool` and certificates are optional.
- **Rejected:** MSI with WiX (WiX must be installed; XML to write). MSIX (needs a trusted certificate even to try; container moves files). A self-installing program from a ZIP (users must run it once by hand). A `.res` passed to the linker (MSVC only; GNU's linker cannot read it and `windres` is not shipped). Environment variables for the identity (missing under `cargo run`). A stand-alone command copying code. Always-universal macOS builds (double build time).

## Built

- `crates/dovetail-package`, re-exported as `dovetail::package`: `identity`, `icons` (`.ico` 16–256, `.icns` 16–1024, hicolor PNGs; smaller sizes by averaging), `resources`, `windows`, `macos`, `linux`, `archive` (tar, gzip), `tools` (`hdiutil`, which retries up to six times; macOS signing and notarising), and `package_windows`, `package_macos`, `package_linux`.
- `crates/dovetail-core/src/identity.rs`: `identity!()`, `identity`, `set_identity`. The desktop sets the process's application id on Windows and the window class on X11 and Wayland. `files.rs` (single running copy) and `shell.rs` (notifications) take their names from it.
- `crates/dovetail-desktop/src/install.rs`: the safe face of the registry, shortcuts and resources; `platform/windows_install.rs` and `platform/windows_shell.rs` hold the `unsafe` code.
- `crates/dovetail-cli/src/package.rs`: `dovetail build --package [--target] [--no-sign]`, release build, output in `target/dovetail/package/`, prints path and size. The installer program is taken from beside an installed `dovetail`, or built for size from the command's own source.
- `crates/dovetail-cli/src/installer/main.rs`: the `dovetail-installer` binary. About 4 MB; 8.1 MB with the documents example. The uninstaller removes all but itself; its folder goes a moment after it ends, through `cmd`.
- `dovetail new` writes the identity section, an `icon.svg` and a commented file type. `dovetail dev` gives the program its identity too.
- `examples/documents` ("Board Editor"): identity with `.board` files as a file type, `examples/documents/icon.svg`, `examples/documents/sample.board`.
- `tools/package-check`: installs the package, checks it, runs the installed copy's self-test, uninstalls. `--open` hands the installed copy `sample.board` as each system does (Explorer's open command, `open` on macOS, the `.desktop` `Exec` line on Linux); the program writes the opened path to the file `PACKAGE_CHECK_OPENED` names.
- CI: the `package` job in `.github/workflows/ci.yml` packages `example-documents` on each system, keeps the package as an artifact, and runs `package-check`.
- Tests: unit tests in `dovetail-package` (identity and its mistakes, icons, resources, installer payload, bundle, Linux files, tar and gzip), `dovetail-core` (identity), and the new-project test.
- Documentation: the command's help, CONTRIBUTING, the README, `crates.md`, the identity keys in `dovetail-package`'s `identity` module and the template's comments.
- `prototypes/package`: the prototype, through the hidden `dovetail_desktop::prototype_package`.

## Left to do

- [ ] Check by hand on Windows that the installed example shows its name and icon in notifications (criterion 2).
- [ ] Check by hand on Windows that clicking a notification brings the installed example to the front and runs its command (criterion 4).
- [ ] Then mark the milestone Done.

## Notes

- Unsigned installers get SmartScreen's "Windows protected your PC"; they run after "Run anyway". Gatekeeper warns likewise on macOS. Defender found nothing in the installer.
- A program cannot delete its own copy without an administrator or a command run after it ends; hence the `cmd` step.
- `StartupWMClass` must match the window class winit sets, or the Linux taskbar shows a second icon.
- CI's Macs sometimes hold a new disk image for a moment ("Resource temporarily unavailable"): always run `hdiutil` through `tools::hdiutil`.
- Notarisation needs an Apple developer account, so CI checks the ad hoc signature only. A signed and notarised disk image was checked by hand on 2026-12-08.
- Prototype sizes: installer program 326 KB; installing 0.6 s, uninstalling 0.2 s; Linux `.tar.gz` 44 KB without the program. The `.icns` was 5.7 MB with stored PNGs, now under 0.6 MB.

## Follow-up

- The installer refuses while the application runs. It should ask the running copy to close through M21's single running copy, and wait.
- A Flatpak.
- Windows signing as a step `dovetail build` runs when the developer gives a certificate.
