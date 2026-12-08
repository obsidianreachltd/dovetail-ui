# M27 plan — Packaging

| Field | Value |
|---|---|
| ID | M27 |
| Status | In progress |
| Overview | [M27 overview](../overviews/M27-packaging.md) |
| Last updated | 2026-12-08 |

## Goal

Make `dovetail build --package` package an application for installing on Windows, Linux and macOS, with its name, id, version, icon and file types declared once in its `Cargo.toml`.

## Starting point

- **The command** (`dovetail-cli`, M05):
  - `dovetail new` writes a `Cargo.toml` and a `main.rs`;
  - `dovetail build [--release]` runs `cargo build` and finds the program from Cargo's JSON messages, with a small JSON reader of its own.
  - It packages nothing, and it links none of the framework: [crates.md](../../architecture/crates.md) calls it a stand-alone tool.
- **Identity today:**
  - a window has a title, and nothing names the application;
  - the M21 prototype made up a name for its pipe and socket, and the M23 prototype an application id (`Dovetail.Prototype.NotifyTray`) and a COM class id;
  - winit's application id and `WM_CLASS` on Linux, which a `.desktop` file must match, are not set.
- **Windows** ([M23 report](../../architecture/notify-tray-prototype.md)):
  - `platform/windows_shell.rs` already makes a Start menu shortcut with `IShellLinkW`, carrying `System.AppUserModel.ID` and `ToastActivatorCLSID`;
  - it registers the activator's COM class under `HKCU\Software\Classes`.
  - A notification's click reaches an unpackaged program only with that shortcut.
- **macOS:**
  - M21's open-file events (`application:openURLs:`) and M23's `UNUserNotificationCenter` need the program to run from a bundle with an identifier;
  - `codesign`, `hdiutil` and `xcrun notarytool` are part of the system and Xcode's tools.
- **Linux:**
  - recent files and the file manager's "Open with" need a `.desktop` file and MIME types;
  - M23's taskbar entry (`com.canonical.Unity.LauncherEntry`) needs the `.desktop` file's name.
- **Images and compression** (`dovetail-image`):
  - SVG icons drawn at any size (`Icon::render_rgba`) and PNG writing (`encode_png`);
  - since M24, deflate (`deflate::compress`), which a `.tar.gz` and a ZIP file need.
- **Examples:** `example-documents` saves boards of parts as documents of its own kind. Once M21 is done it can open them from the system, so it is the example to package, until R01's validation editor exists.
- **CI:** builds and tests on all three systems, but keeps no build outputs.

## Steps

1. [x] **Settle the open questions** below, in a decision record, D0035, after a prototype in `prototypes/package`. The prototype packages `example-documents` by hand-written code on each system, and checks the risky parts: the installer on Windows, resources in the program, the bundle on macOS, and the format on Linux.
   - The prototype, `prototypes/package`, was built on 2026-11-30, with its [report](../../architecture/package-prototype.md). Its checks passed on Windows: the example was installed for one user, its self-test passed from the installed copy, and uninstalling left nothing but the uninstaller's temporary copy. Its platform code is in `platform/windows_install.rs` and `platform/windows_shell.rs`, behind the hidden `dovetail_desktop::prototype_package`. The macOS bundle and the Linux archive were written and read back, but not used on their systems. On 2026-12-01 the checks by hand on Windows passed: SmartScreen warned about the unsigned installer, which ran after "Run anyway"; the Start menu entry, its icon, Installed apps, and double-clicking a `.board` file all worked. The macOS and Linux checks by hand passed on 2026-12-01: the disk image, the bundle in the Dock and opening `.board` files on macOS; the archive in GNOME's and KDE's launchers, opening `.board` files, uninstalling, and the AppImage on Linux. [D0035](../../decisions/D0035-packaging.md) was accepted the same day, following the report's recommendation.
2. [x] **A new package for packaging,** as D0035 decides (see the open questions), with the rules in `crates.md` updated. It holds:
   - reading the identity;
   - making icons in each system's formats;
   - writing each system's files;
   - writing the archives.
   - Done: `crates/dovetail-package`, re-exported as `dovetail::package`, with `identity`, `icons`, `resources`, `windows`, `macos`, `linux`, `archive` and `tools`, and `package_windows`, `package_macos` and `package_linux`. `dovetail-desktop`'s `install` module is the safe face of the registry, shortcuts and resources. `crates.md` says the command now links the framework.
3. [x] **The identity** in `[package.metadata.dovetail]`:
   - `name`: shown to people, such as "Board Editor";
   - `id`: reverse-domain, such as `com.example.board-editor`;
   - `publisher`;
   - `icon`: a path to an SVG or a PNG of at least 512 × 512;
   - `version`: from `package.version` unless given;
   - `file-types`: each with a name, extensions, a MIME type, an icon, and whether the application is its main editor or only opens it.

   It also covers:
   - **Checks:** missing or malformed values are told to the developer, naming the key and what it needs; a missing icon uses Dovetail's own.
   - **Starting values:** `dovetail new` writes a section with a name, an id made from the project's name, and Dovetail's icon.
   - **Reading the file:** the command reads the manifest through `cargo metadata`, so workspaces and inherited fields work.
   - Done. Each mistake names its key and what to give. `dovetail new` writes the section, an `icon.svg` and a commented file type. With no `icon`, Dovetail's own is used.
4. [x] **The identity at run time,** as D0035 decides:
   - the desktop crate knows the application's name and id;
   - winit gets the id as its application id, and as the class on X11;
   - M21's single running copy and M23's notifications use the id instead of their own names;
   - without packaging, as under `cargo run`, the same values hold.
   - Done: `dovetail::identity!()` and `set_identity` in `dovetail-core`; the desktop sets the process's application id on Windows, and the window class (X11 and Wayland) on Linux. Under `cargo run` and `dovetail dev` the identity is the same, compiled in.
   - With M21 and M23 built, the single running copy (`files.rs`) and the notifications (`shell.rs`) take their names from `dovetail::identity()`.
5. [x] **Icons from one picture:**
   - `.ico` with PNG images at 16, 24, 32, 48, 64 and 256 pixels;
   - `.icns` with PNG images at 16 to 1024 pixels (`icp4` to `ic10`);
   - PNGs at the hicolor theme's sizes for Linux.
   - Each file type gets its own icon, or the application's.
   - Done. A PNG is made smaller by averaging. `encode_png` now compresses, so the `.icns` file is under 0.6 MB, against 5.7 MB in the prototype.
6. [x] **Windows, the program itself:**
   - its icon;
   - version details (`VS_VERSIONINFO`: name, publisher, version, description);
   - a manifest: per-monitor DPI awareness v2, common controls 6, UTF-8 as the code page, long paths, and the systems supported.

   They are put in the program as D0035 decides, for both the MSVC and the GNU toolchains.
   - Done, written into the finished program with `UpdateResourceW` (D0035), which works with both toolchains.
7. [x] **Windows, installing for one user,** as D0035 decides, with no administrator:
   - **Install:**
     - the program and its files go in `%LOCALAPPDATA%\Programs\<name>`;
     - a Start menu shortcut carries the application id and the activator class (M23);
     - the activator class is registered;
     - each file type gets a ProgID under `HKCU\Software\Classes`, with `OpenWithProgids` for its extension, its icon and an `open` command with `"%1"`;
     - the system is told with `SHChangeNotify`;
     - an entry under `HKCU\...\Uninstall` names the version, the publisher, the size and the uninstaller.
   - **Install again:** installing a newer version over an older one replaces it.
   - **Uninstall:** removes all of the above, and leaves the user's settings and documents. A program that is running is asked to close first.
   - Done, in `dovetail-package`'s `windows` module and the `dovetail-installer` program, in `dovetail-cli`. It shows a small Dovetail window, or nothing with `--quiet`. It refuses while the application runs (M21 will ask it to close). An extension's default is set only where none was, and only that is cleared on uninstalling. The uninstaller removes everything but itself, and its folder goes a moment after it ends, through `cmd`, so nothing is left in the temporary folder. The installer is built for size: about 4 MB, and 8.1 MB with the documents example.
8. [x] **macOS, the bundle:**
   - `<name>.app/Contents/MacOS/<program>`;
   - `Contents/Resources/<name>.icns` and the file types' icons;
   - `Contents/Info.plist`: `CFBundleIdentifier`, `CFBundleName`, `CFBundleDisplayName`, both versions, `CFBundleExecutable`, `CFBundleIconFile`, `NSHighResolutionCapable`, `LSMinimumSystemVersion`, `CFBundleDocumentTypes` with each type's role, and `UTExportedTypeDeclarations` for types of the application's own.
   - **Both processors:** as D0035 decides, with both Rust targets built and joined with `lipo`, where both are installed.
   - **A disk image:** made with `hdiutil`, holding the bundle and a link to `/Applications`.
   - Done. The program is universal when both Apple Rust targets are installed. Type-checked here; CI and the checks by hand run it.
9. [x] **macOS, signing:**
   - **Always:** the bundle is signed ad hoc, which Apple Silicon needs to run it.
   - **With the developer's identity** in `DOVETAIL_SIGN_IDENTITY`: signed with `codesign --options runtime --timestamp`, with entitlements only as needed.
   - **With an App Store Connect key** in `DOVETAIL_NOTARY_*`: notarised with `xcrun notarytool submit --wait`, then stapled.
   - **Messages:** a missing key skips its step with a message, never an error. The keys are never printed.
   - Done, in `dovetail_package::tools::finish_mac`. `--no-sign` leaves the bundle unsigned, still in a disk image.
10. [x] **Linux:**
    - `<id>.desktop`, with `Name`, `Exec` with `%F`, `Icon`, `MimeType`, `StartupWMClass` set to the id, and `Categories`;
    - icons in `hicolor` at each size;
    - a shared-mime-info XML for types of the application's own;
    - **An archive:** `<name>-<version>-<arch>.tar.gz` holds them, with an `install.sh` and an `uninstall.sh`. These put everything under `~/.local` and run `update-desktop-database`, `update-mime-database` and `gtk-update-icon-cache` where they exist.
    - **The format D0035 chooses**, as well as the archive.
   - Done. The AppImage is made from an AppDir where `appimagetool` is installed or named by `APPIMAGETOOL`; otherwise the command says so.
11. [x] **The command:** `dovetail build --package`. It builds in release mode for the system it runs on, then writes the package into `target/dovetail/package/`, and prints its path and size.
    - **Options:** `--target` (macOS's two processors) and `--no-sign`.
    - **Errors:** errors name what is wrong and how to fix it, such as a missing system tool.
    - **`dovetail dev`:** it gives the program the identity too, so M21 and M23 behave as when installed, apart from what needs installing.
   - Done. On Windows the installer program is taken from beside an installed `dovetail`, or built for size from the command's own source.
12. [x] **Packaging the example:** `example-documents` gets an identity, with its board files as a file type, and Dovetail's own icon set.
    - Its self-test, run from the installed copy, opens a board file passed by the system, once M21 has that.
   - Done. Its `main` sets its identity, and its icon is `examples/documents/icon.svg`.
   - With M21 built, `package-check --open` hands the installed copy `examples/documents/sample.board` as each system does: Explorer's registered open command on Windows, `open` (an Apple event) on macOS, and the `.desktop` file's `Exec` line on Linux. The program writes the file it opened to the file `PACKAGE_CHECK_OPENED` names, and ends. It passed here on Windows, and in CI on all three systems, on 2026-12-02.
13. [x] **CI:** a job on each system packages `example-documents` and keeps the package as an artifact.
    - **Windows:** installs it for the runner's user, checks the shortcut, the registry and the program's details, runs its self-test, and uninstalls it, checking that everything went.
    - **macOS:** mounts the disk image, copies the bundle, checks `Info.plist`, `codesign --verify` and `lipo -info`, and runs its self-test.
    - **Linux:** installs the archive into a temporary home, checks the files with `desktop-file-validate` and `xdg-mime query default`, runs its self-test, and uninstalls it.
   - Done: the `package` job, with `tools/package-check`, which installs, checks, runs the installed copy's self-test and uninstalls, on each system. On Windows it passed 16 checks here, with the self-test's 19.
14. [x] **Tests,** listed under Testing below.
   - Done: unit tests in `dovetail-package` (identity and its mistakes, icons, resources, the installer's payload, the bundle, the Linux files, tar and gzip), `dovetail-core` (the identity), and the new-project test, which now packages a new project on each system in CI.
15. [x] **Documentation:**
    - the `dovetail` command's help;
    - CONTRIBUTING's commands;
    - the identity keys, documented in the new package and in the template's comments;
    - the guide's packaging chapter, which is [M28](../overviews/M28-guide.md)'s, links here.
   - Done: the command's help, CONTRIBUTING, the README, `crates.md`, the identity keys in `dovetail-package`'s `identity` module and in the template's comments. The guide's chapter is M28's.
16. [ ] **Checks by hand** on a clean machine of each system, then the report.
   - Checked by hand on Windows, macOS and Linux on 2026-12-01, and all worked: packaging, installing, the launcher and its icon, Installed apps, opening a `.board` file from the file manager, and uninstalling.
   - The `package` job's first run in CI, on commit `4153540`, passed on all three systems, which meets criterion 6.
   - A later run on macOS failed when `hdiutil` answered "Resource temporarily unavailable" while opening the new disk image. The image was sound: CI's Macs sometimes hold an image for a moment. `dovetail-package` now runs `hdiutil` through `tools::hdiutil`, which tries again up to six times, waiting longer each time, and CI passed on all three systems on commit `da79344`.
   - Before the report, three things wait:
     - criterion 2's notifications and criterion 4's click need M23's notifications. The prototype's toasts and balloons work on Windows (2026-12-01), but the installed example shows none until M23 is built;
     - criterion 3 needed M21. With M21 done, Board Editor opens the board it is given and keeps one running copy. On 2026-12-02 a double-clicked `.board` opened in the packaged Board Editor on Windows, Linux and macOS, before it ran and while it ran, which meets criterion 3.
   - 2026-12-08: the checks by hand left on macOS and on Linux passed, including the name and icon in the task switcher and notifications, and, on macOS, a signed and notarised disk image. Criterion 2 now waits only for its check by hand on Windows, and criterion 4 for its check on Windows.
   - Still to do: the checks by hand of criteria 2 and 4 on Windows, then the report.
   - Met so far: criteria 1, 3, 5 and 6.

## Prototypes and open decisions

Decided in [D0035](../../decisions/D0035-packaging.md). The prototype, `prototypes/package`, and its [report](../../architecture/package-prototype.md) answer each question below; its recommendation is in the report.

- **The Windows installer:** what the package is. The prototype makes the first and checks how Windows and antivirus software treat it.
  - **Dovetail's own installer:** a small program, built from Dovetail's code, with the application's files appended. It uses `dovetail-desktop`'s platform code for the shortcut and the registry, since `unsafe` stays there ([D0013](../../decisions/D0013-scoped-unsafe-for-platform-code.md)). It needs no tools, but it is code we keep.
  - **An MSI made with WiX:** well known, but WiX must be installed, and its sources are XML we would write.
  - **MSIX:** the system's own format, with clean uninstalling and notifications that need no shortcut. But it must be signed with a certificate the machine trusts, even to try it, and it runs the program in a container that changes where files go.
  - **The program installing itself** (`--install` and `--uninstall`, from a ZIP file): no second program, but a program that is only downloaded must be run once to install.
  - Prototyped: Dovetail's own installer, 326 KB plus the compressed application, installed in 0.6 s and uninstalled in 0.2 s with no administrator, and Defender found nothing. The uninstaller's temporary copy is left behind. WiX was not installed, so an MSI was not tried.
- **Resources in a Windows program without a build script:** an application has no `build.rs` for this. The prototype tries both choices with the MSVC and GNU toolchains.
  - **A `.res` file:** `dovetail build` writes one with Dovetail's own code, and passes it to the linker with `-C link-arg` through `RUSTFLAGS`.
  - **Into the finished file:** the resources are put into the program afterwards, with `UpdateResourceW`.
  - Prototyped: a `.res` file links with MSVC but not with GNU, whose linker does not read it. Writing the resources afterwards worked with GNU, and works with any program.
- **The identity at run time:**
  - **A macro**, `dovetail::identity!()`: it reads the `Cargo.toml` with `include_str!` while compiling, and is read where the program starts.
  - **Environment variables** that `dovetail build` and `dovetail dev` set for the compiler (`option_env!`): these are missing under plain `cargo run`.
  - **The system:** the bundle on macOS and the version details on Windows. Neither exists before packaging.
  - Prototyped: reading the manifest's text, compiled in, took 33 µs and gave the same name and id as `cargo metadata`.
- **The Linux format:**
  - **The `.tar.gz`** with scripts: always.
  - **An AppImage,** made by `appimagetool` where it is installed: one file that runs anywhere, but it needs FUSE.
  - **A Flatpak,** made by `flatpak-builder`: sandboxed, with portals, but slow to build, and installed apart.
  - The prototype makes the archive and an AppImage, and measures both.
  - Prototyped: the archive, 44 KB without the program, read back with its modes. The AppImage is a check by hand on Linux.
- **Where packaging lives:**
  - **A new package, `dovetail-package`, that the command depends on:** this would link `dovetail-image`, for icons and deflate, and so `dovetail-core`, into the command. That changes the rule that the command is stand-alone, and needs saying in D0035.
  - **The other choice:** keep the command apart, and copy what it needs.
  - Prototyped: everything but the installer used `dovetail-image`, for icons, PNG and deflate; the installer used `dovetail-desktop`.
- **macOS's two processors:** a universal program by default, which doubles the build time, or one processor unless asked.

## Risks

- **Unsigned programs are warned about:**
  - SmartScreen on Windows and Gatekeeper on macOS warn about programs that are not signed, or are new.
  - Signing needs the developer's paid certificates, which Dovetail cannot provide.
  - The docs say what users will see, and how to sign.
- **Installers set off antivirus software:**
  - A home-made installer that writes to the registry can look like malware to antivirus software.
  - The prototype's installer is checked with Windows Defender.
  - If it is flagged, D0035 chooses another way.
- **Toolchains:** linking resources differs between MSVC and GNU. Both are tried, and CI builds with MSVC, the default.
- **Linux desktops differ:**
  - GNOME, KDE and others read `.desktop` files and MIME types a little differently.
  - The checks by hand cover GNOME and KDE.
  - `StartupWMClass` must match what winit sets, or the taskbar shows a second icon.
- **Notarisation:**
  - It needs an Apple developer account, so CI cannot check it.
  - It is a check by hand with the developer's own account, and CI checks the ad hoc signature only.
- **A running program:**
  - Uninstalling or installing again while the program runs can leave files behind.
  - The installer asks the running copy to close, through M21's single running copy, and waits.
- **Dependencies:**
  - M21 and M23 are In progress.
  - Steps 4 and 12 wait for what they need.
  - The rest can be built first.

## Testing

- **Unit tests:**
  - reading the identity, with every error message;
  - `.ico` and `.icns` files read back: each size is there and decodes;
  - `Info.plist`, `.desktop` and MIME XML written and read back, and `.desktop` files checked against the specification's keys;
  - the Windows resources' bytes: the icon group, `VS_VERSIONINFO`, and the manifest;
  - the registry keys and the uninstall list made for an identity, as a list, without touching the registry;
  - `.tar.gz` and ZIP files read back with `dovetail-image`'s inflate.
- **Command tests:**
  - `dovetail new`, then `dovetail build --package`, in a temporary folder on each system in CI;
  - the package's files listed and checked.
- **CI on each system:** the packaged example is installed, checked, run with its self-test, and uninstalled (step 13).
- **Measurements:**
  - the time to package the example on each system;
  - each package's size.
- **Checks by hand** on a clean machine or virtual machine of each system:
  - install, and find the application in the Start menu, Launchpad, or GNOME's and KDE's launchers, with its icon;
  - its name and icon in the task switcher and notifications;
  - open a board file from the file manager, and see it among recent files;
  - click a notification on Windows;
  - uninstall, and see that nothing is left;
  - on macOS, a signed and notarised disk image opens with no warning.

## Done when

Copied from the overview.

1. `dovetail build --package` makes an installable package of a new project on Windows, Linux and macOS.
2. The installed application shows its own name and icon in the system's launcher, task switcher and notifications.
3. Opening a file of a declared type from the system's file manager opens it in the application, on all three systems.
4. On Windows, clicking a notification brings the installed application to the front and runs its command.
5. Uninstalling removes the application, its shortcut and its file types.
6. CI packages an example application with file types on all three systems, as R01 will package the validation editor.
