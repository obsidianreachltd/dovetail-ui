# M31 plan — CLI releases

| Field | Value |
|---|---|
| ID | M31 |
| Status | In progress |
| Overview | [M31 overview](../overviews/M31-cli-releases.md) |
| Last updated | 2026-12-08 |

## Goal

Publish the `dovetail` command as a download for Windows, macOS and Linux, built by GitHub Actions whenever `main` is tagged `v{x}.{y}.{z}`, with a one-line install, new projects that find the framework without a clone, and `dovetail update`.

## Starting point

- **The command** (`crates/dovetail-cli`, M05 and M27):
  - two programs: `dovetail`, and `dovetail-installer`, the Windows installer that `dovetail build --package` puts an application in;
  - it links the framework through `dovetail-package` and `dovetail-ui` ([crates.md](../../architecture/crates.md));
  - developers install it with `cargo install --path crates/dovetail-cli` from a clone.
- **New projects** (`new.rs`):
  - `dovetail new` writes `dovetail = { package = "dovetail-ui", path = … }` and the same for `dovetail-testing`;
  - the path is worked out from `env!("CARGO_MANIFEST_DIR")`, so it is compiled in. In a downloaded command it would be the build machine's folder;
  - the new project's `main.rs` points to the guide in that clone, by the same path;
  - the command refuses to make a project when that clone is missing.
- **The installer program on Windows** (`package.rs`, `installer_stub`):
  - taken from beside an installed `dovetail`;
  - otherwise built for size from the command's own source, which a downloaded command does not have.
- **Signing on macOS:** `dovetail_package::tools::finish_mac` signs ad hoc, or with `DOVETAIL_SIGN_IDENTITY`, and notarises with `DOVETAIL_NOTARY_*` when they are given (M27). The release can sign the command the same way.
- **CI** (`.github/workflows/ci.yml`):
  - runs on pull requests and pushes to `main`, on `windows-latest`, `ubuntu-latest` and `macos-latest`;
  - pins Rust with `dtolnay/rust-toolchain@1.100.0`, the same as `rust-toolchain.toml`, and caches with `Swatinem/rust-cache@v2`;
  - the `package` job already packages `example-documents` on each system with `tools/package-check`.
  - There is no release workflow.
- **Versions:** every crate takes `version.workspace = true`, now `0.1.0`. `publish = false` stops the crates being published until R01.
- **The repository:** `https://github.com/obsidianreachltd/dovetail-ui` (`repository` in the root `Cargo.toml`). It is public, so its releases and tags can be downloaded without signing in.

## Steps

1. [x] **Settle the open questions** below in a decision record, D0039. No new crate dependency is expected: the command reaches the network only through the system's own `curl`. If one turns out to be needed, such as an HTTP or TLS library, D0039 records it first.
   - Done: [D0039](../../decisions/D0039-cli-releases.md) was accepted on 2026-12-03. It adds no crate dependency. The glibc Linux build is still tried in step 5; if it fails, a new decision replaces that part.
2. [x] **How a new project finds the framework,** in `new.rs`:
   - **Where the command came from:** the release workflow builds with `DOVETAIL_RELEASE` set to the tag, such as `v0.1.0`. The command reads it with `option_env!`. A build without it is a build from a clone, as today.
   - **A released command, before R01:** writes a git dependency on that tag, `{ package = "dovetail-ui", git = "<repository>", tag = "v0.1.0" }`, and the same for `dovetail-testing`.
   - **A released command, after R01:** writes the crates.io version, `{ package = "dovetail-ui", version = "0.1.0" }`. Which of the two is chosen by a value the release sets, as D0039 decides, so the command's code does not change at R01.
   - **A command built from a clone:** writes the path to that clone, as today.
   - **`dovetail new --path <clone>`:** writes a path to the clone given, whatever the command is. It checks that `crates/dovetail-ui/Cargo.toml` is there.
   - **The guide:** a released command points `main.rs` to the guide online at its tag, not to a file.
   - **Messages:** the command no longer refuses when there is no clone, unless it is a build from a clone and the clone has gone.
   - Done: `release.rs` reads `DOVETAIL_RELEASE` and `DOVETAIL_RELEASE_SOURCE`, and `new.rs`'s `Source` is a clone, a git tag or a crates.io version. A released command says Rust is needed if `cargo` is missing.
3. [x] **The installer program without source:** `installer_stub` finds `dovetail-installer` beside the command in a released install. If it is missing, the error says to install the command again, instead of trying to build from a source folder that does not exist.
   - Done. Checked on Windows: `dovetail build --package` run by an installed archive took the installer from beside it.
4. [x] **`dovetail --version`** prints the version, the tag it was released as or "built from source", and the target, such as `dovetail 0.1.0 (v0.1.0, x86_64-pc-windows-msvc)`.
   - Done, with the system and processor it runs on instead of the Rust target, which the command does not know: `dovetail 0.1.0 (v0.1.0, windows x86_64)`. A universal macOS program shows the processor it runs on.
5. [x] **The archives,** made by a small tool, `tools/release`, which CI and a developer run the same way:
   - **Names:** `dovetail-<version>-<target>.zip` on Windows and `dovetail-<version>-<target>.tar.gz` on macOS and Linux, such as `dovetail-0.1.0-x86_64-unknown-linux-gnu.tar.gz`.
   - **What is inside:** `dovetail`, `dovetail-installer`, `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE` and a short `README.txt`.
   - **Built for size:** both programs with the release profile settings that M27 uses for the installer: fat LTO, `opt-level = "z"` for the installer, stripped, and `panic = "abort"`. The size of each is recorded.
   - **Targets,** as D0039 decides:
     - `x86_64-pc-windows-msvc`;
     - macOS: one universal program, `aarch64-apple-darwin` and `x86_64-apple-darwin` joined with `lipo`, named `universal-apple-darwin`;
     - `x86_64-unknown-linux-gnu`, built on the oldest Ubuntu runner, so it runs on older systems;
     - `aarch64-pc-windows-msvc` and `aarch64-unknown-linux-gnu`, on GitHub's Arm runners. If one cannot be built, the release goes ahead without it.
   - **Checksums:** one `SHA256SUMS` file for all the archives, written by the publishing job with the system's `sha256sum` (step 8).
   - **macOS signing:** both programs are signed through `finish_mac`: ad hoc always, and with the developer's identity and notarised when the repository's secrets give them. A missing secret skips its step with a message.
   - Done when `tools/release` makes the archive for the system it runs on, and the archive's contents are checked by a test.
   - Done: `cargo run -p release -- [--target <t>] [--out <dir>] [--quick]`. It makes the archive with the system's `tar`, which on Windows is bsdtar and writes ZIP files too, so it needs no archive code of its own. It reads the archive back before it ends. On macOS it signs both programs with `codesign` itself, ad hoc or with `DOVETAIL_SIGN_IDENTITY`, since `finish_mac` signs bundles. `--quick` leaves out the size settings, for CI.
   - Sizes on Windows x64, 2026-12-03, with the size settings: `dovetail.exe` 0.7 MB, `dovetail-installer.exe` 4.0 MB, and the ZIP 2.2 MB.
   - Notarising, and the signing certificate on the macOS runner, are step 13's.
6. [x] **The install scripts,** in `install/` at the repository root:
   - **`install.sh`,** for macOS and Linux, in POSIX `sh`:
     - finds the system and processor with `uname`, and picks the archive;
     - downloads it and `SHA256SUMS` with `curl` (or `wget` where there is no `curl`) over HTTPS, and stops if the checksum does not match;
     - installs into `~/.dovetail/bin`, as D0039 decides, replacing an older copy;
     - adds that folder to the `PATH` in the shell's start-up file, once, and says which file it changed and how to use it now;
     - with `--uninstall`, removes the folder and the line it added.
   - **`install.ps1`,** for Windows, in Windows PowerShell 5.1 and PowerShell 7:
     - picks the archive from the processor;
     - downloads it with `Invoke-WebRequest`, checks it with `Get-FileHash`, and unpacks it with `Expand-Archive`;
     - installs into `%LOCALAPPDATA%\Programs\Dovetail\bin`, as D0039 decides;
     - adds that folder to the user's `PATH` with `[Environment]::SetEnvironmentVariable(…, "User")`, and to this session's;
     - replaces a running `dovetail.exe` by renaming it aside first, since Windows will not overwrite a running program;
     - with `-Uninstall`, removes the folder and its `PATH` entry.
   - **Both scripts:**
     - install the latest release, or the version in `DOVETAIL_VERSION`;
     - install from a local archive in `DOVETAIL_ARCHIVE`, for the workflow's own checks;
     - need no administrator, and never use `sudo`;
     - check for `cargo`, and if it is missing, say that Dovetail needs Rust and give the link to rustup, without installing it;
     - print the version installed and the first commands: `dovetail new my-app`, `cd my-app`, `dovetail dev`.
   - **Where they come from:** each release carries both scripts, so `https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.sh` always gives the latest. The one-line installs are:
     - `curl -fsSL https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.sh | sh`
     - `irm https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.ps1 | iex`
     - A shorter address of our own can come later, as D0039 decides.
   - Done. Both were tried here from a local archive with a checksum: installing, installing again over it, a wrong checksum, and uninstalling. `install.sh` ran in Git Bash with a stand-in `uname`; CI runs it for real on Linux and macOS.
   - `install.ps1` changes the user's `PATH` in the registry, unexpanded, so entries such as `%USERPROFILE%\bin` are kept. It runs in a block of its own, so nothing is left defined in the user's session, and never calls `exit`. `-Uninstall` also works as `DOVETAIL_UNINSTALL=1`, since `irm … | iex` cannot pass arguments.
   - The scripts find the archive's name, with its version, in the release's `SHA256SUMS`, so they need neither GitHub's API nor a redirect.
7. [x] **`dovetail update`:**
   - **What it does:** runs the install script for the latest release, or `dovetail update <version>`, through the system's `curl` and `sh`, or `powershell`. The script does the work, so updating and installing again are the same.
   - **`--check`:** asks GitHub for the latest release's tag through `curl`, compares it with the command's own version, and says whether there is a newer one.
   - **A command built from a clone** does not update itself. It says to pull and run `cargo install --path crates/dovetail-cli` again.
   - **Errors:** no network, no `curl`, or a version that does not exist, each say what is wrong and what to do.
   - **Projects are not changed:** after updating, the command says that existing projects keep the framework version they name.
   - Done, in `update.rs`. It passes `DOVETAIL_HOME` from where it is installed, so a command installed elsewhere is updated in place. It cannot be tried end to end until there is a release: step 10 and the checks by hand do that.
8. [x] **The release workflow,** `.github/workflows/release.yml`:
   - **When:** `on: push: tags: ['v[0-9]+.[0-9]+.[0-9]+']`.
   - **Job `check-tag`:**
     - fetches `main`, and stops unless the tagged commit is on it (`git merge-base --is-ancestor`);
     - stops unless the tag, without its `v`, equals `workspace.package.version`.
   - **Job `test`:** the same format, lint and test steps as CI's `check` job, on all three systems. A release never waits on another workflow's result.
   - **Job `build`,** one per target: builds with `DOVETAIL_RELEASE` set to the tag, runs `tools/release`, and keeps the archive as an artifact. On macOS it signs, and notarises when the secrets are set.
   - **Job `try`,** one per system, on the archives from `build`:
     - installs with the install script and `DOVETAIL_ARCHIVE`, into a temporary home;
     - runs `dovetail --version`, then `dovetail new hello`, `cargo test` in it, `dovetail build`, and `dovetail build --package`;
     - before R01 the new project depends on the git tag, which exists already, so this checks the dependency the users will get;
     - uninstalls with the script, and checks that nothing is left.
   - **Job `publish`:** after all the others pass, writes `SHA256SUMS`, and makes the GitHub release with `gh release create`, attaching the archives, `SHA256SUMS`, `install.sh` and `install.ps1`. The notes come from the tag's message, or are generated by GitHub, as D0039 decides.
   - **Permissions:** `contents: read` for every job but `publish`, which has `contents: write`. Signing secrets are given only to the macOS `build` job.
   - **Attestations:** the archives get build provenance with `actions/attest-build-provenance`, as D0039 decides, so a user can check them with `gh attestation verify`.
   - Done, with two changes:
     - **`test`** calls `ci.yml` itself, which now also runs on `workflow_call`, so a release runs every CI job, not a copy of some.
     - **`try`** is a step of each `build` job, not a job of its own: `tools/release/try.sh --full` installs the archive, makes a project, runs its tests, builds and packages it, and uninstalls. The archive is kept only when that passes, so an Arm target that fails leaves no archive. `publish` checks that the three needed targets are there.
   - A run by hand (`workflow_dispatch`) does everything but publish. Its new project uses the checkout with `--path`, since its tag does not exist yet.
   - Signing secrets reach one step of the macOS `build` job (step 13).
9. [x] **CI on pull requests:**
   - a job on each system runs `tools/release` for its own system, installs the archive with the install script and `DOVETAIL_ARCHIVE`, runs `dovetail new` with `--path` to the checkout, builds the project, and uninstalls;
   - `shellcheck` checks `install.sh` on Linux;
   - so the scripts and the tool are checked on every change, not only when a tag is pushed.
   - Done: the `cli-release` job in `ci.yml`, with `tools/release/try.sh`. It also checks that `install.ps1` parses, on Windows, and `shellcheck` checks `try.sh` too. It passed here on Windows, with `--full` as well.
10. [x] **A trial release** on a tag that the workflow does not publish, such as a run with `workflow_dispatch` that stops before `publish`, or a draft release that is deleted after. It proves the workflow before `v0.1.0`.
   - Done on 2026-12-04, with a run by hand (`workflow_dispatch`) on `main`. Every job passed: the tag check (`v0.1.0`), CI on all three systems, and the build of all five targets, Arm included, each tried with `try.sh --full`. `publish` was skipped, as it should be. Before it, the Windows x64 archive was built and tried the same way on a developer's machine: 2.2 MB, with `dovetail.exe` 0.7 MB and `dovetail-installer.exe` 4.0 MB.
   - A trial has no tag, so its new projects use the checkout (`--path`). A project made from the `v0.1.0` git tag is first tried by the real release, and by hand in step 14.
11. [x] **Tests,** listed under Testing below.
   - Done: unit tests in `dovetail-cli` (`release`, `new`, `update` and the arguments) and in `tools/release`, and the scripts in CI. The trial release passed on 2026-12-04, but did not record the sizes of the other archives or its time, so those measurements wait for the next run.
12. [x] **Documentation:**
    - **The README's Getting started:** the two one-line installs first, then `dovetail new`, `cd`, `dovetail dev`. Building from a clone moves to CONTRIBUTING.
    - **The guide's first chapter** (`docs/guide/`), which is [M28](../overviews/M28-guide.md)'s, starts from the one-line install. Its samples come from `examples/guide`, so they are copied again if they change.
    - **CONTRIBUTING,** a new section, "Making a release": change the version in the root `Cargo.toml`, merge to `main`, tag `v{x}.{y}.{z}` on `main` and push the tag, and what to do when the workflow fails.
    - **The command's help** for `update`, `--version` and `new --path`.
    - **What users see:** SmartScreen and Gatekeeper warnings, how to check the checksums, and how to uninstall.
    - Done: the README, the guide's chapter 1, CONTRIBUTING's Setup, its tools list and a new "Making a release" section, and the command's help.
13. [x] **Signing with the developer's identity on macOS:** a step in the macOS `build` job imports a certificate from the repository's secrets into a temporary keychain, sets `DOVETAIL_SIGN_IDENTITY`, and notarises the archive's programs with `xcrun notarytool`. Without the secrets the programs stay signed ad hoc, with a message.
    - Done: `tools/release/mac-signing.sh` reads five secrets:
      - `MACOS_CERTIFICATE`, a Developer ID Application certificate with its key, as a `.p12` file in base64, and `MACOS_CERTIFICATE_PASSWORD`;
      - `MACOS_NOTARY_KEY`, the text of an App Store Connect API key's `.p8` file, with `MACOS_NOTARY_KEY_ID` and `MACOS_NOTARY_ISSUER`.
    - It imports the certificate into a keychain of its own, with a password it makes, and stores the key there as the `notarytool` profile `dovetail`. It writes `DOVETAIL_SIGN_IDENTITY`, `DOVETAIL_NOTARY_PROFILE` and `DOVETAIL_NOTARY_KEYCHAIN` for the next steps. A last step deletes the keychain, even when the job fails.
    - Only that step sees the secrets. With no certificate it says so and the programs are signed ad hoc; with no key they are signed but not notarised.
    - `tools/release` signs each program with the hardened runtime and a timestamp, then sends both to Apple in one ZIP with `notarytool submit --wait`. If Apple does not accept them, it prints Apple's log and fails, so nothing unnotarised is published once the secrets are set. A bare program cannot be stapled, so Gatekeeper looks its ticket up online.
    - `shellcheck` checks the script in CI. It has not run on a Mac yet: that needs the secrets, and the trial release (step 10) tries it.
14. [ ] **Checks by hand** on a clean machine or virtual machine of each system, then the report.
    - 2026-12-08: the checks by hand passed on macOS and on Linux.
    - Still to do: the checks by hand on Windows, including whether SmartScreen or Defender warn, and then the report. Criteria 2, 3 and 4 wait for them.

## Prototypes and open decisions

Decided in [D0039](../../decisions/D0039-cli-releases.md), accepted on 2026-12-03. Its choice is given after each question.

- **How a released command finds the framework before R01:**
  - **A git dependency on the release's tag:** works now, with no publishing. Cargo fetches the whole repository once, which is slow the first time. It needs the repository to be public.
  - **A source archive in the release,** unpacked beside the command, and a path to it: works offline and for a private repository, but makes the download much larger and puts the framework in a folder that updates must keep.
  - **Wait for R01** and use crates.io only: the simplest, but nothing can be released before R01.
  - Decided: the git tag before R01, and crates.io after it, both pinned to the command's own version.
- **The Linux build:** built against an old glibc on the oldest Ubuntu runner, or a static program for musl. musl runs on any Linux, but wgpu and the windowing libraries the command links for the installer window may not build or work with it. To try in step 5.
  - Decided: glibc, built on `ubuntu-22.04`. A static program cannot load the Vulkan and windowing libraries that wgpu and winit load while they run.
- **Which targets:** x64 for all three systems and a universal macOS program are needed. Arm on Windows and Linux can be added if GitHub's Arm runners build them without trouble.
  - Decided: all five, each built on a runner of its own kind. An Arm target that fails is left out of that release.
- **Where the command is installed:**
  - `~/.dovetail/bin` and `%LOCALAPPDATA%\Programs\Dovetail\bin`: a folder of its own, easy to remove;
  - or `~/.local/bin`: often on the `PATH` already, but shared with other programs.
  - Decided: a folder of its own, which `DOVETAIL_HOME` can change.
- **How `dovetail update` reaches the network:** the system's `curl` and the install script, with no new dependency, or an HTTP and TLS library in the command, which needs a decision record and adds size. `curl` is part of Windows 10 1803 and later, macOS and most Linux systems.
  - Decided: `curl` and the install script, with no new dependency. `--check` reads the tag from where `releases/latest` redirects to.
- **Checksums:** written by the framework's own SHA-256, if it has one, or by the system's tools.
  - Decided: the system's tools. The framework has no SHA-256.
- **Build provenance:** whether to add `actions/attest-build-provenance`, a new GitHub Action from GitHub itself, beside those the workflows already use.
  - Decided: yes. It is an Action, not a crate.
- **A shorter install address,** such as a page of our own that serves the scripts. Not needed for the first release.
  - Decided: none yet. The scripts come from `releases/latest/download/`.
- **Release notes:** from the tag's message, from a changelog file, or generated by GitHub.
  - Decided: generated by GitHub, edited afterwards if needed.

## Risks

- **The repository must stay public:**
  - Release downloads, the install scripts and a git dependency all need it public. It is public now (2026-12-03).
  - If it were made private, the one-line installs and new projects before R01 would stop working.
- **Unsigned programs are warned about:**
  - Windows SmartScreen and macOS Gatekeeper may warn about a new unsigned program.
  - `curl` and `Invoke-WebRequest` do not mark the files they download, so the one-line installs are usually not warned about. A browser download is.
  - The macOS programs are signed ad hoc, and with the developer's identity when the secrets are set. Signing on Windows needs a certificate, which is left for later.
  - The docs say what users will see.
- **Antivirus software:** a new program, downloaded and run from a script, can be flagged. The trial release is checked with Windows Defender.
- **Piping a script into a shell** is a pattern some people distrust. The docs also show downloading the script, reading it and running it, and checking an archive by hand.
- **A git dependency is slow:** the first `cargo build` of a new project fetches the whole repository. Its time is measured. If it is too slow, a new decision can choose the source archive instead, until R01.
- **The command and the framework drift:** a project made by an older command keeps its older framework. `dovetail update` says so, and updating projects is left for later.
- **A tag pushed by mistake:** the workflow publishes nothing unless the tag is on `main`, matches the version, and every job passes. A bad release is deleted on GitHub, and a new patch version is tagged. Tags are never moved.
- **Replacing a running program on Windows:** the script renames the old `dovetail.exe` aside and removes it on the next install. This is tried with `dovetail update`, which runs while it is being replaced.
- **CI time:** a release builds the whole framework on several systems. The build jobs use `Swatinem/rust-cache`, and the time of a release is recorded.

## Testing

- **Unit tests in `dovetail-cli`:**
  - the dependency lines `dovetail new` writes for each source: a path, a git tag, and a crates.io version;
  - `--path` with a folder that is not a clone;
  - the guide's address for a released command;
  - the `--version` text;
  - comparing versions for `update --check`.
- **Tests in `tools/release`:** the archive's name and contents, read back, and `SHA256SUMS` checked against known values.
- **Scripts:** `shellcheck` on `install.sh`; both scripts installing from `DOVETAIL_ARCHIVE` and uninstalling, in CI on each system (step 9).
- **The release workflow's `try` job** on each system (step 8), and a trial release (step 10).
- **Measurements:** the size of each archive; the time of a release; the time of a new project's first build with a git dependency.
- **Checks by hand** on a clean machine or virtual machine of each system, with Rust installed and no clone:
  - the one-line install, in a new terminal, with no administrator;
  - `dovetail new my-app`, `dovetail dev`, and `dovetail build --package`;
  - `dovetail update` from an older release to the latest, and the install line run again;
  - the script's warning when Rust is not installed;
  - uninstalling, and seeing that nothing is left, including the `PATH` entry;
  - on Windows, whether SmartScreen or Defender warn; on macOS, whether Gatekeeper warns for the downloaded program.

## Done when

Copied from the overview.

1. Pushing a tag `v{x}.{y}.{z}` to a commit on `main` publishes a GitHub release with `dovetail` for Windows, macOS and Linux and their checksums, and a tag that is not on `main` or does not match the workspace's version publishes nothing.
2. One line in a terminal installs `dovetail` for one user, with no administrator, and puts it on the `PATH`, on a clean machine of each system.
3. On a machine with Rust and no copy of the repository, `dovetail new`, `dovetail dev` and `dovetail build --package` work with the installed command, on all three systems.
4. `dovetail update` replaces the installed command with the latest release on all three systems, and running the install line again does the same.
5. The release workflow installs its own archives and creates, builds and packages a new project with them on each system before it publishes the release.
6. The README and the guide start a new developer from the one-line install.
