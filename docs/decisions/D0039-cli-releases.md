# D0039 — CLI releases: GitHub releases on a tag, install scripts, the framework from a git tag until R01, and updates through the scripts

| Field | Value |
|---|---|
| ID | D0039 |
| Status | Accepted |
| Date | 2026-12-03 |

## Context

[M31](../milestones/overviews/M31-cli-releases.md) publishes the `dovetail` command as a download for Windows, macOS and Linux, built when `main` is tagged `v{x}.{y}.{z}`. It adds a one-line install and `dovetail update`. Its [plan](../milestones/plans/M31-cli-releases.md) left these questions open:

- how a downloaded command finds the framework before the crates are published in [R01](../milestones/overviews/R01-first-release.md);
- how the Linux program is built so that it runs on older systems;
- which targets are released;
- where the command is installed;
- how `dovetail update` reaches the network, and whether that needs a new dependency;
- how checksums are made, and whether to add build provenance;
- where the install scripts are served from;
- where release notes come from.

Today `dovetail new` writes a path to the clone the command was built from, compiled in with `CARGO_MANIFEST_DIR`. A downloaded command has no clone. On Windows, `dovetail build --package` also needs `dovetail-installer` beside the command, or the command's source to build it from ([D0035](D0035-packaging.md)).

## Decision

Releases are GitHub releases, made by a workflow on a version tag. Each one holds an archive of the command for each target, a checksum file and two install scripts. A released command depends new projects on its own version: by git tag until R01 publishes the crates, then from crates.io. It updates itself by running the install script again, through the system's `curl`, so the command gains no new crate dependency.

### Tags and the workflow

- `.github/workflows/release.yml` runs on tags matching `v[0-9]+.[0-9]+.[0-9]+`. Pre-release tags are not released.
- It publishes only when:
  - the tagged commit is on `main`;
  - the tag, without its `v`, equals `workspace.package.version`;
  - the format, lint and test steps pass on all three systems;
  - its own archives install, and create, build and package a new project, on each system.
- It publishes with the `gh` command that GitHub's runners carry, not with a third-party release action.
- Only the publishing job may write to the repository (`contents: write`). Signing secrets reach only the macOS build job.
- Tags are never moved. A bad release is deleted, and a new patch version is tagged.

### The archives

- **Targets:**
  - `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`;
  - `universal-apple-darwin`: one program for both processors, built for `aarch64-apple-darwin` and `x86_64-apple-darwin` and joined with `lipo`, as M27 does for applications;
  - `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`.
  - Each is built on a runner of its own system and processor. If an Arm target cannot be built, the release goes ahead without it, and the install script says there is no archive for that system.
- **Linux is built against glibc** on the oldest Ubuntu runner GitHub offers, now `ubuntu-22.04` (glibc 2.35), so it runs on that and newer systems.
- **Names:** `dovetail-<version>-<target>.zip` on Windows, and `.tar.gz` on macOS and Linux.
- **Contents:** `dovetail`, `dovetail-installer`, `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE` and a short `README.txt`. The installer is always there, so `dovetail build --package` never needs the command's source.
- **macOS signing:** both programs go through `dovetail_package::tools::finish_mac`. They are signed ad hoc always, and with the developer's identity and notarised when the repository's secrets give them.
- **Windows** programs are not signed until there is a certificate for it.
- **Made by `tools/release`,** so CI and a developer make an archive the same way.

### Checksums and provenance

- The publishing job writes one `SHA256SUMS` file for all the archives, with the system's `sha256sum`.
- The install scripts check the archive against it, with `sha256sum` or `shasum -a 256` on macOS and Linux, and `Get-FileHash` on Windows. A mismatch stops the install.
- The archives get build provenance with GitHub's `actions/attest-build-provenance`, so anyone can check them with `gh attestation verify`. It is a GitHub Action, not a crate, so [D0002](D0002-build-own-stack.md) does not apply to it.

### Installing

- **`install.sh`** for macOS and Linux, in POSIX `sh`, and **`install.ps1`** for Windows, for Windows PowerShell 5.1 and PowerShell 7.
- They live in `install/` in the repository, and each release carries a copy. The one-line installs fetch them from the latest release:
  - `curl -fsSL https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.sh | sh`
  - `irm https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.ps1 | iex`
- No address of our own is used yet. One can be added later, pointing at the same files.
- **Where:** `~/.dovetail/bin` on macOS and Linux, and `%LOCALAPPDATA%\Programs\Dovetail\bin` on Windows. `DOVETAIL_HOME` names another folder.
- **`PATH`:**
  - on macOS and Linux, one line is added to the shell's start-up file, and the script says which;
  - on Windows, the folder is added to the user's `PATH`.
- **No administrator** is needed, and the scripts never use `sudo`.
- **Choices:** `DOVETAIL_VERSION` installs a given version. `DOVETAIL_ARCHIVE` installs from a local archive, for the workflow's own checks. `--uninstall` (`-Uninstall`) removes the folder and the `PATH` entry.
- **Rust is not installed.** If `cargo` is missing, the script says Dovetail needs Rust and links to rustup.
- **On Windows,** a running `dovetail.exe` is renamed aside and replaced. The old copy is removed by the next install.

### How a new project finds the framework

- The release workflow builds the command with two values that it reads with `option_env!`:
  - `DOVETAIL_RELEASE`: the tag, such as `v0.1.0`;
  - `DOVETAIL_RELEASE_SOURCE`: `git` or `crates-io`, from a repository variable.
- **`git`, until R01:** `dovetail new` writes `dovetail = { package = "dovetail-ui", git = "https://github.com/obsidianreachltd/dovetail-ui", tag = "v0.1.0" }`, and the same for `dovetail-testing`.
- **`crates-io`, from R01:** it writes `dovetail = { package = "dovetail-ui", version = "0.1.0" }`, and the same for `dovetail-testing`. R01 changes the repository variable, not the command's code.
- **Built from a clone,** with neither value set: it writes a path to the clone, as today.
- **`dovetail new --path <clone>`** writes a path to the clone given, whatever the command is.
- A released command points the new project to the guide online, at its tag.

### Updating

- **`dovetail update [<version>]`** runs the install script for the latest release, or the version given:
  - with `curl` and `sh` on macOS and Linux;
  - with `powershell` on Windows.
  - Updating and installing again are the same code.
- **`dovetail update --check`** asks `curl` where `https://github.com/obsidianreachltd/dovetail-ui/releases/latest` redirects to, reads the tag from that address, and compares it with its own version. It does not use GitHub's API, so there is no JSON to read and no rate limit.
- The command reaches the network only when asked. It never checks for updates by itself.
- A command built from a clone does not update itself. It says how to rebuild it.
- `dovetail update` changes the command only. Projects keep the framework version they name, and the command says so.

### Release notes

The publishing job makes the release with `gh release create --generate-notes`. The notes can be edited on GitHub afterwards. A changelog file can replace this later.

## Consequences

- A developer can start with one line and Rust. They do not need a clone.
- The command gains no crate dependency. It needs the system's `curl`, which Windows 10 1803 and later, macOS and most Linux systems have. When it is missing, `dovetail update` says to run the install line instead.
- **The repository must stay public.** Downloads, the scripts and, before R01, the git dependency all need it. It is public now.
- **Before R01, a new project's first build fetches the whole repository** through Cargo's git support. This is slower than crates.io. Its time is measured in M31.
- Projects made by an older command keep the older framework. Updating a project's framework is left for later.
- The workflow builds on five runners and tries the archives on three. A release takes longer than a CI run, and its time is recorded.
- Windows users may see SmartScreen warnings for a program downloaded in a browser. The one-line install uses `Invoke-WebRequest`, which does not mark files as downloaded.
- Some people distrust piping a script into a shell. The docs also show downloading the script, reading it, and checking an archive by hand.
- R01 must set `DOVETAIL_RELEASE_SOURCE` to `crates-io` before it tags, and publish the crates before the workflow tries its archives, or the new-project check fails.
- After R01, `cargo install dovetail-cli` also works. It builds from source, and so it has `dovetail-installer` only if both programs are installed.

## Alternatives considered

- **A source archive in each release,** unpacked beside the command, with new projects depending on it by path. It works offline and for a private repository. But the download would be far larger, and updates would have to keep old copies for older projects.
- **Waiting for R01** and using crates.io only. It is simpler, but nothing could be released or tried before R01.
- **A static Linux program for musl.** It runs on any Linux, but wgpu and winit load Vulkan, X11 and Wayland's libraries while they run. A static program cannot load them, and the command opens a window for the installer.
- **Only x64 and universal macOS.** It is less work, but Arm laptops running Windows and Linux are common. GitHub has Arm runners for both.
- **`~/.local/bin`.** It is often on the `PATH` already, but it is shared with other programs. A folder of our own is easier to remove completely.
- **An HTTP and TLS library in the command,** for `dovetail update`. It would not need `curl`, but it would be a new dependency, needing a decision of its own, and would make the command larger. The install script would still be needed for the first install.
- **The program replacing itself,** downloading and swapping its own file. It needs the same network code, and it duplicates what the install scripts already do.
- **Checking for updates when the command runs.** It is convenient, but the command would reach the network without being asked, and would be slower when offline.
- **GitHub's API for the latest release.** It returns JSON, which the command would need to read, and it has a rate limit for anonymous requests.
- **Checksums made by Dovetail's own code.** The framework has no SHA-256, and the system tools are on every runner and user machine.
- **A third-party release action,** such as `softprops/action-gh-release`. `gh` is already on every runner, and is GitHub's own.
- **Release notes from a changelog file.** This is better kept, but there is none yet. Generated notes are enough to start with.
- **A system package manager** (winget, Homebrew, Scoop, apt). Each needs its own package and process. They can be added later from the same archives.
