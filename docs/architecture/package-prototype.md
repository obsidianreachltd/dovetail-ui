# Packaging: prototype report

This report answers the open questions in the [M27 plan](../milestones/plans/M27-packaging.md):

- what the Windows installer should be;
- how resources get into a Windows program that has no build script;
- how a program knows its identity at run time;
- which Linux format to make besides the archive;
- where packaging code lives;
- whether macOS programs are built for both processors.

[D0035](../decisions/D0035-packaging.md) decided them on 2026-12-01, with this report as its evidence. It follows the recommendation at the end of this report.

The code is in `prototypes/package`, with a program with no dependencies in `prototypes/package-probe`. It is throw-away code, but it stays in the repository so these results can be checked again.

The registry, the shortcut and writing resources need `unsafe`, so they live in `dovetail-desktop`'s platform code, as [D0013](../decisions/D0013-scoped-unsafe-for-platform-code.md) requires:
- `platform/windows_install.rs`;
- the shortcut from `platform/windows_shell.rs`, made general.

The prototype reaches them through `dovetail_desktop::prototype_package`, which is hidden from the documentation and, since M30, there only with the `prototypes` feature.

Run it:

```sh
cargo run -p prototype-package
cargo run -p prototype-package -- --check
```

With no arguments, it packages `example-documents` into `target/package-prototype`.

On macOS and Linux it also finishes the package with the real program:
- **macOS:** it builds the example, for both processors joined with `lipo` when both Rust targets are installed. It puts the program in the bundle, signs it ad hoc (or with `DOVETAIL_SIGN_IDENTITY`), checks the signature, and makes `Board Editor.dmg`. With `DOVETAIL_NOTARY_PROFILE` as well, it notarises the disk image.
- **Linux:**
  - it builds the example and puts it in the archive;
  - it makes an AppDir, and an AppImage from it where `appimagetool` is installed (or named by `APPIMAGETOOL`);
  - it installs the archive with its script into a temporary home under `target/package-prototype/linux/home`, checks what it put there with `desktop-file-validate` and `xdg-mime`, and uninstalls it again.

`--check` also does these things on Windows, then puts everything back:
- installs the example for this user, and checks what was installed;
- runs the installed copy's self-test;
- scans the program with Windows Defender;
- uninstalls it, and checks that nothing is left.

## The question

- **An application has no identity:**
  - nothing names it, gives it an icon, or says which files it opens;
  - the M21 and M23 prototypes made up their own names;
  - an installed application needs all of these on every system.
- **Windows:**
  - a program shows its icon and version only from resources linked into it;
  - Rust programs have none unless a build script adds them;
  - installing for one user means files, a Start menu shortcut, registry keys and an uninstaller. M23 found the shortcut must carry the application id for a notification's click to reach the program.
- **macOS** needs a bundle with an `Info.plist`, and Linux needs a `.desktop` file and MIME types.
- **Tools:** each system's usual packaging tools are another dependency, except what the system itself carries.

## The design tried

- **The identity:**
  - It is written in `[package.metadata.dovetail]` in `example-documents/Cargo.toml`: a name, an id, a publisher, an SVG icon, a description and the board file type.
  - Packaging reads it through `cargo metadata`, with a small JSON reader of the prototype's own.
  - At run time, a program reads its own manifest's text, compiled in with `include_str!`.
- **The toast activator's class** is a GUID made from the id, so it stays the same from one version to the next.
- **Icons:**
  - The SVG is drawn with `dovetail-image` at each size, as PNGs.
  - `.ico` holds 6 sizes and `.icns` holds 10, all PNG.
  - Linux gets the hicolor theme's 8 sizes.
- **Windows resources** are written by the prototype's own code: the icon's images and group, `VS_VERSIONINFO`, and a manifest. The manifest asks for per-monitor DPI awareness v2, UTF-8, long paths and common controls 6. They were put in two ways:
  - **A `.res` file passed to the linker,** with `cargo rustc --release ... -- -C link-arg=app.res`. This applies the flag to the final program only, so no dependency is built again.
  - **Written into the finished program,** with `UpdateResourceW`.
- **The Windows installer** is Dovetail's own:
  - a small program (`installer`) with the application's files appended, compressed with `dovetail-image`'s deflate;
  - run as it is, it installs into `%LOCALAPPDATA%\Programs\<name>`;
  - it writes `install.txt`, listing what it did;
  - it makes the shortcut, the activator's class, the application id's display name, the board file type with its icon and `open` command, and the entry in Installed apps;
  - it copies its own program part as `uninstall.exe`.
- **The uninstaller** copies itself to the temporary folder, so the application's folder can be deleted, and takes away exactly what `install.txt` lists.
- **macOS:**
  - the bundle's files and `Info.plist`, with the document type and an exported type for `.board`;
  - the commands that would finish it on macOS: `lipo`, `codesign`, `hdiutil`, `notarytool` and `stapler`.
- **Linux:**
  - a `.tar.gz` with a `.desktop` file, MIME XML, hicolor icons, and `install.sh` and `uninstall.sh` for `~/.local`;
  - the tar and gzip writers are the prototype's own, using `dovetail-image`'s deflate.

## Results

Run on 2026-11-30, on Windows 11, with Rust 1.100 (MSVC) and 1.94 (GNU):

| Check | Result |
|---|---|
| The identity, through `cargo metadata` | Read, in 73 ms. |
| The identity at run time, from the manifest's text | The same name and id, in 33 µs. |
| `.res` linked by MSVC | The example and the probe show the name, publisher and version in their details, and the icon (its pixel is the icon's green). The manifest is in the program. |
| `.res` linked by GNU | Failed: the GNU linker does not read `.res` files ("file format not recognized"). |
| Resources written into a finished GNU program | The details, icon and manifest read back, and the program runs. |
| Installing | Files, uninstaller and shortcut are made, and all five registry keys are set. `.board` opens with the example's file type. |
| The Start menu's application id | `Get-StartApps` gives the example's id for its shortcut. |
| The installed copy's self-test | All 19 checks passed, from `%LOCALAPPDATA%\Programs\Board Editor`. |
| Windows Defender | No threats in the installer or the installed program. The installer was skipped where it was built, as that folder is excluded on this machine, so a copy in the temporary folder was scanned. |
| Uninstalling | The folder, the shortcut and every key were gone within 0.2 s. |
| The uninstaller's copy | It was left in the temporary folder. |
| `Info.plist` | Read by Python's `plistlib`, with its document type and exported type. |
| The `.tar.gz` | Read by Python's `tarfile`: 21 files, with the scripts' `0755` modes kept. |
| Type-checked for Linux and macOS (arm64) | Passed. |

### A `.res` file does not link with GNU, but resources can be written afterwards

The MSVC linker takes a `.res` file as it is. GNU's linker needs a COFF object instead, which `windres` makes from a `.res` file, but `windres` is not installed with Rust's GNU toolchain.

Writing the resources into the finished program with `UpdateResourceW` works with either toolchain. It needs no linker flags, and it can be done to any program.

### The installer works, and leaves one file behind

Dovetail's own installer did everything the plan's step 7 asks, with no administrator, in 0.6 s, and uninstalling put everything back.

The uninstaller's copy of itself was left in the temporary folder. A copy can delete itself only by asking Windows to delete it at the next restart, which needs an administrator for most folders, or by running a command after it ends. The real uninstaller needs one of these.

### Icons are large, because the PNG writer stores rather than compresses

The `.icns` file was 5.7 MB and the `.ico` file 289 KB, because `encode_png` does not compress. The Linux icons came to 2.7 MB in the tar, but only 44 KB once it was gzipped.

`dovetail-image` has had deflate since M24, so `encode_png` can compress too.

## Measurements

| Measurement | Result |
|---|---|
| Building the example with resources (`cargo rustc`, release, after a release build) | 7.5–14.6 s |
| Writing resources into a finished program | under 1 s, with the probe's build |
| The installer's own program | 326 KB |
| The example's files, compressed in the installer | 4,344 KB, from 10,745 KB |
| The whole installer | 4,670 KB |
| Installing | 0.6 s |
| Uninstalling | 0.2 s |
| `.ico`, 6 sizes, stored PNGs | 289 KB |
| `.icns`, 10 sizes, stored PNGs | 5,741 KB |
| The Linux `.tar.gz`, 21 files | 44 KB, from a 2,778 KB tar |

### Still to check by hand

| Check | Windows | Linux | macOS |
|---|---|---|---|
| The installer, run by double-clicking, from a download: what SmartScreen says | done: "Windows protected your PC", as for any unsigned program; it ran after "Run anyway" | n/a | n/a |
| The application in the Start menu, with its icon; Installed apps lists it, and uninstalls it | done | n/a | n/a |
| A `.board` file in Explorer has the icon, and opens the example | done | n/a | n/a |
| A notification's click reaches the installed example (needs M23) | | n/a | n/a |
| The disk image the prototype makes opens; the bundle, dragged to Applications, starts with its name and icon in the Dock; `.board` files open with it | n/a | n/a | done |
| `install.sh`, run by hand into the real home, makes the application show in GNOME's and KDE's launchers with its icon, and opens `.board` files; `uninstall.sh` takes it away | n/a | done | n/a |
| The AppImage the prototype makes runs | n/a | done | n/a |

## What decides

- **The installer:** Dovetail's own did everything needed, quickly, with nothing to install and no warning from Defender.
  - An MSI needs WiX, which was not installed here, and its own XML.
  - MSIX needs a trusted certificate even to try.
  - A program that installs itself saves 326 KB, but must be run once by hand from a ZIP file.
- **Resources:** writing them into the finished program works with both toolchains, and needs no linker flags. A `.res` file works with MSVC only.
- **The identity at run time:** a program reading its own manifest's text costs nothing to speak of, and works under `cargo run`, `dovetail dev` and when installed.
- **Where packaging lives:** the identity, icons, resources and archives use `dovetail-image` (icons, PNG and deflate), and the installer needs `dovetail-desktop`'s platform code. A command that stays apart from the framework would copy all of that.

## Recommendation

For D0035:

1. **The identity** in `[package.metadata.dovetail]`, read through `cargo metadata` when packaging, and at run time from the program's own manifest text with a `dovetail::identity!()` macro. The activator's class is a GUID made from the id.
2. **A new package, `dovetail-package`,** for the identity, icons, Windows resources, the bundle's and Linux's files, and the archives. The `dovetail` command depends on it, so it links `dovetail-image` and `dovetail-core`, and is no longer stand-alone: `crates.md` says so.
3. **Windows resources** written into the finished program with `UpdateResourceW`, for both toolchains.
4. **Windows installing:** Dovetail's own installer, built from `dovetail-desktop`'s platform code, with the application appended. The uninstaller's temporary copy deletes itself after it ends. The installer's window is a small Dovetail window, with `--quiet` for scripts.
5. **macOS:** the bundle as tried. It is universal only when both Rust targets are installed, and otherwise for the processor it was built on. It is signed ad hoc, or with the developer's identity, and notarised when their key is given.
6. **Linux:** the `.tar.gz` as tried, and an AppImage made with `appimagetool` where it is installed. Flatpak is a follow-up.
7. **PNGs compressed** by `encode_png`, with `dovetail-image`'s deflate, so icons are small.
