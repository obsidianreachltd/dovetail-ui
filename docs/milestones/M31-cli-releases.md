# M31 — CLI releases

| Field | Value |
|---|---|
| ID | M31 |
| Status | In progress |
| Depends on | M05, M27 |
| Last updated | 2026-12-09 |

## Summary

Publish the `dovetail` command as a download for Windows, macOS and Linux, built by GitHub Actions whenever `main` is tagged `v{x}.{y}.{z}`. A developer installs it with one line, creates a project that finds the framework without a clone, and updates the command with `dovetail update`. [R01](R01-first-release.md)'s tag, `v0.1.0`, is the first one it publishes.

## Scope

- **In:** `.github/workflows/release.yml` on a version tag: check the tag, run CI, build, try the archives, publish.
- **In:** archives for five targets, with `SHA256SUMS` and build provenance.
- **In:** one-line installs (`install.sh`, `install.ps1`) for one user, with uninstall.
- **In:** new projects that depend on the framework by git tag (before R01) or crates.io version (after), or a clone's path.
- **In:** `dovetail update` and `dovetail update --check`.
- **In:** the README, the guide's first chapter, and "Making a release" in CONTRIBUTING.
- **Out:** publishing the crates to crates.io, and their order: [R01](R01-first-release.md).
- **Out:** system package managers (winget, Homebrew, Scoop, apt).
- **Out:** updating a project's framework version; `dovetail update` updates the command only.
- **Out:** checking for updates when the command runs; pre-release tags; installing Rust.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Pushing a tag `v{x}.{y}.{z}` to a commit on `main` publishes a GitHub release with `dovetail` for Windows, macOS and Linux and their checksums, and a tag that is not on `main` or does not match the workspace's version publishes nothing. | Not met | `release.yml`'s `check-tag` and `publish` written; waits for the first real tag |
| 2 | One line in a terminal installs `dovetail` for one user, with no administrator, and puts it on the `PATH`, on a clean machine of each system. | Not met | Checked by hand on macOS and Linux (2026-12-08); waits for Windows |
| 3 | On a machine with Rust and no copy of the repository, `dovetail new`, `dovetail dev` and `dovetail build --package` work with the installed command, on all three systems. | Not met | `a_released_command_depends_on_its_tag_then_on_crates_io`, `a_path_must_be_a_copy_of_dovetail`; checked by hand on macOS and Linux; waits for a release and Windows |
| 4 | `dovetail update` replaces the installed command with the latest release on all three systems, and running the install line again does the same. | Not met | `the_latest_tag_comes_from_the_address`, `scripts_come_from_the_release`, `a_build_from_source_does_not_update_itself`; checked by hand on macOS and Linux; needs two releases and Windows |
| 5 | The release workflow installs its own archives and creates, builds and packages a new project with them on each system before it publishes the release. | Met | Each `build` job runs `try.sh --full`; trial release (`workflow_dispatch`) on 2026-12-04 passed all five targets |
| 6 | The README and the guide start a new developer from the one-line install. | Met | `README.md` Getting started, [chapter 1](../guide/01-getting-started.md) |

## Decisions

### D0039 — CLI releases: GitHub releases on a tag, install scripts, the framework from a git tag until R01, and updates through the scripts (Accepted, 2026-12-03)

- **Decision:** releases are GitHub releases made by a workflow on a version tag, holding an archive per target, `SHA256SUMS` and two install scripts. A released command depends new projects on its own version: git tag until R01, then crates.io. It updates by running the install script through the system's `curl`, so it gains no crate dependency.
- **Why:** a downloaded command has no clone, so `CARGO_MANIFEST_DIR` paths break. Building from a clone is slow to start. A workflow builds the same way every time and checks its own downloads.
- **Consequences, the workflow:**
  - runs on tags `v[0-9]+.[0-9]+.[0-9]+`; pre-release tags are not released;
  - publishes only if the tagged commit is on `main` (`git merge-base --is-ancestor`), the tag without `v` equals `workspace.package.version`, all of CI passes, and each archive passes `try.sh --full`;
  - publishes with `gh release create --generate-notes`, not a third-party action. Notes can be edited afterwards;
  - only `publish` has `contents: write`. Signing secrets reach only one step of the macOS `build` job;
  - tags are never moved. A bad release is deleted, and a new patch version is tagged.
- **Consequences, the archives:**
  - targets: `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`, `universal-apple-darwin` (`aarch64` and `x86_64` joined with `lipo`), `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`. Each built on a runner of its own kind. A failed Arm target is left out; the install script then says there is no archive;
  - Linux is built against glibc on `ubuntu-22.04` (glibc 2.35);
  - names: `dovetail-<version>-<target>.zip` (Windows) or `.tar.gz`;
  - contents: `dovetail`, `dovetail-installer`, `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `README.txt`. The installer is always there, so `dovetail build --package` never needs source;
  - macOS: signed ad hoc always; with the developer's identity, hardened runtime and timestamp, and notarised, when secrets are set. Windows is unsigned until there is a certificate;
  - checksums with the system's `sha256sum`; the scripts check with `sha256sum`/`shasum -a 256` or `Get-FileHash`, and stop on a mismatch. Provenance with `actions/attest-build-provenance` (an Action, so D0002 does not apply), checked with `gh attestation verify`.
- **Consequences, installing:**
  - `curl -fsSL https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.sh | sh`
  - `irm https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.ps1 | iex`
  - into `~/.dovetail/bin` or `%LOCALAPPDATA%\Programs\Dovetail\bin`; `DOVETAIL_HOME` names another folder;
  - `PATH`: one line in the shell's start-up file; on Windows the user's `PATH` in the registry, unexpanded;
  - no administrator, never `sudo`;
  - `DOVETAIL_VERSION` picks a version, `DOVETAIL_ARCHIVE` a local archive, `--uninstall` / `-Uninstall` / `DOVETAIL_UNINSTALL=1` removes the folder and `PATH` entry;
  - Rust is not installed; a missing `cargo` gets a link to rustup;
  - on Windows a running `dovetail.exe` is renamed aside; the next install removes it.
- **Consequences, new projects:**
  - the command reads `DOVETAIL_RELEASE` (the tag) and `DOVETAIL_RELEASE_SOURCE` (`git` or `crates-io`, from a repository variable) with `option_env!`;
  - `git`: `dovetail = { package = "dovetail-ui", git = "https://github.com/obsidianreachltd/dovetail-ui", tag = "v0.1.0" }`, the same for `dovetail-testing`;
  - `crates-io`: `dovetail = { package = "dovetail-ui", version = "0.1.0" }`. R01 changes the variable, not the code;
  - neither set: a path to the clone. `dovetail new --path <clone>` chooses one, checking `crates/dovetail-ui/Cargo.toml`;
  - a released command points `main.rs` to the guide online at its tag.
- **Consequences, updating:**
  - `dovetail update [<version>]` runs the install script with `curl` and `sh`, or `powershell`, passing `DOVETAIL_HOME` from where it is installed;
  - `--check` reads the tag from where `releases/latest` redirects. No GitHub API, so no JSON and no rate limit;
  - the command reaches the network only when asked;
  - a build from source refuses and says how to rebuild;
  - projects keep the framework version they name, and the command says so.
- **Consequences, other:** the repository must stay public. Before R01 a new project's first build fetches the whole repository. After R01, `cargo install dovetail-cli` also works, with `dovetail-installer` only if both programs are installed. For R01's part, see [R01](R01-first-release.md).
- **Rejected:** a source archive in each release (far larger; updates keep old copies). Waiting for R01 (nothing to try before). A static musl Linux program (cannot load Vulkan, X11 and Wayland libraries at run time). Only x64 and universal macOS (Arm laptops are common). `~/.local/bin` (shared, harder to remove). An HTTP and TLS library (a new dependency and larger). The program replacing itself (duplicates the scripts). Checking for updates on every run. GitHub's API. Our own SHA-256. `softprops/action-gh-release`. A changelog file (none yet). System package managers (later).

## Built

- `crates/dovetail-cli/src/release.rs`: reads `DOVETAIL_RELEASE` and `DOVETAIL_RELEASE_SOURCE`; `--version` text such as `dovetail 0.1.0 (v0.1.0, windows x86_64)`, giving the system and processor it runs on.
- `crates/dovetail-cli/src/new.rs`: `Source` is a clone, a git tag or a crates.io version; `--path`; guide link at the tag; says Rust is needed if `cargo` is missing.
- `crates/dovetail-cli/src/update.rs`: `dovetail update [<version>] [--check]`.
- `crates/dovetail-cli/src/package.rs`: a released command takes `dovetail-installer` from beside itself, and says to reinstall if missing.
- `tools/release` (no dependencies): `cargo run -p release -- [--target <t>] [--out <dir>] [--quick]`. Builds both programs for size (fat LTO, `opt-level = "z"` for the installer, stripped, `panic = "abort"`), archives with the system's `tar` (bsdtar writes ZIP on Windows), reads it back. On macOS joins with `lipo`, signs with `codesign`, notarises with `notarytool submit --wait` and prints Apple's log on refusal. `--quick` skips the size settings for CI.
- `tools/release/try.sh`: installs an archive into a temporary folder, makes, builds, tests and (with `--full`) packages a project, uninstalls, and checks nothing is left.
- `tools/release/mac-signing.sh`: imports `MACOS_CERTIFICATE` (`.p12` in base64) and `MACOS_CERTIFICATE_PASSWORD` into its own keychain, stores `MACOS_NOTARY_KEY` (`.p8` text), `MACOS_NOTARY_KEY_ID` and `MACOS_NOTARY_ISSUER` as `notarytool` profile `dovetail`, and writes `DOVETAIL_SIGN_IDENTITY`, `DOVETAIL_NOTARY_PROFILE`, `DOVETAIL_NOTARY_KEYCHAIN`. A last step deletes the keychain. Missing certificate: ad hoc; missing key: signed, not notarised.
- `install/install.sh` (POSIX `sh`) and `install/install.ps1` (PowerShell 5.1 and 7, runs in its own block, never calls `exit`). Both find the archive's name in `SHA256SUMS`.
- `.github/workflows/release.yml`: jobs `check-tag`, `test` (calls `ci.yml` through `workflow_call`), `build` (one per target, runs `try.sh --full`, keeps the archive only if it passes), `publish` (checks the three needed targets are there). `workflow_dispatch` does all but publish, with `--path` to the checkout.
- `.github/workflows/ci.yml`: `cli-release` job on each system builds, installs and tries an archive; `shellcheck` on the scripts; checks `install.ps1` parses on Windows.
- Tests: in `dovetail-cli`, `the_version_says_where_the_command_came_from`, `versions_are_read_and_compared` and those in the table. In `tools/release`, `options_are_read`, `macos_is_one_program_for_both_processors_unless_asked`, `archives_are_named_for_their_version_and_target`, `only_the_installer_is_built_for_size_above_speed`, `the_readme_says_how_to_start`, `notarytool_answers_are_read`, `without_a_profile_nothing_is_notarised`, `an_archive_holds_one_folder_with_everything`.
- Docs: README Getting started, guide chapter 1, CONTRIBUTING's Setup, tools list and "Making a release" (with the macOS secrets), the command's help.

## Left to do

- [ ] Checks by hand on a clean Windows machine or virtual machine, with Rust and no clone:
  - the one-line install in a new terminal, with no administrator;
  - `dovetail new my-app`, `dovetail dev`, `dovetail build --package`;
  - `dovetail update` from an older release to the latest, and the install line run again (replacing a running `dovetail.exe`);
  - the script's warning when Rust is missing;
  - uninstall, and nothing left, including the `PATH` entry;
  - whether SmartScreen or Defender warn.
- [ ] Push the first real tag, then confirm criterion 1 and criteria 3 and 4 with a git-tag project and a second release.
- [ ] Record the archive sizes for every target, the time of a release, and a new project's first build time with a git dependency.
- [ ] Update this file and the matrix when the criteria are met.

## Notes

- **The repository must stay public.** Downloads, the scripts and the git dependency all need it.
- **A bare program cannot be stapled,** so Gatekeeper looks its notarisation ticket up online.
- **`curl` and `Invoke-WebRequest` do not mark files as downloaded,** so the one-line installs are usually not warned about. A browser download is.
- **A trial run has no tag,** so its projects use `--path`. A project from the `v0.1.0` git tag is first tried by the real release.
- **The `.sh` files are not executable in git.** The workflows run them with `sh`.
- **Sizes (Windows x64, size settings):** `dovetail.exe` 0.7 MB, `dovetail-installer.exe` 4.0 MB, ZIP 2.2 MB.
- **A git dependency may be slow** on a new project's first build. If it is too slow, a new decision can put a source archive in the release until R01.

## Follow-up

- macOS signing secrets are not set yet; until then releases are signed ad hoc.
- Signing on Windows needs a certificate. Left for later.
- A shorter install address, and system package managers (winget, Homebrew, Scoop). Left for later.
- Updating a project's framework version. Left for later.
