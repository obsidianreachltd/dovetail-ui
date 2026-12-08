# M31 report — CLI releases

| Field | Value |
|---|---|
| ID | M31 |
| Finished on | Not finished: criteria 1 to 4 wait for a release and the checks by hand on Windows |
| Commit or tag | Not committed yet |
| Plan | [M31 plan](../plans/M31-cli-releases.md) |

## Summary

The `dovetail` command can now be released as a download:

- a workflow builds, tries and publishes it when `main` is tagged `v{x}.{y}.{z}`;
- one line in a terminal installs it, with no administrator, and the same scripts uninstall it;
- a released command makes projects that find the framework without a clone;
- `dovetail update` installs a newer release over itself.

Everything is built, and was tried from start to finish on Windows from a local archive. Two of the six criteria are met. The trial release on 2026-12-04 ran the workflow on all three systems and met criterion 5. The other four need a real release and checks by hand, so the milestone stays In progress. The checks by hand passed on macOS and on Linux on 2026-12-08; those on Windows are still to do.

## What was delivered

- **[D0039](../../decisions/D0039-cli-releases.md),** accepted on 2026-12-03: how releases are built, installed and updated. It adds no crate dependency.
- **`dovetail-cli`:**
  - `release.rs`: reads `DOVETAIL_RELEASE` (the tag) and `DOVETAIL_RELEASE_SOURCE` (`git` or `crates-io`) while it compiles, and makes the `--version` text, such as `dovetail 0.1.0 (v0.1.0, windows x86_64)`.
  - `new.rs`: a new project depends on the framework by a path to the clone the command was built from, by the release's git tag, or by its crates.io version. `dovetail new --path <copy>` chooses a copy on purpose. A released command links `main.rs` to the guide online at its tag.
  - `update.rs`: `dovetail update [<version>] [--check]`, through the system's `curl` and the install script, or PowerShell on Windows. A build from source refuses to update itself.
  - `package.rs`: a released command takes the Windows installer program from beside itself, and says to reinstall if it is missing.
- **`tools/release`:** `cargo run -p release -- [--target] [--out] [--quick]` builds both programs for size and makes the archive with the system's `tar`. On macOS it joins both processors into one program with `lipo`, signs it, and notarises it when the secrets are set. It reads the archive back before it ends.
- **`tools/release/try.sh`:** installs an archive into a temporary folder, makes, builds, tests and packages a project with it, and uninstalls, checking that nothing is left.
- **`tools/release/mac-signing.sh`:** imports the developer's certificate and Apple's notarisation key from the repository's secrets into a keychain of its own on the macOS runner, and removes it afterwards.
- **`install/install.sh` and `install/install.ps1`:** one-line installs for one user. They check the archive against `SHA256SUMS`, put the command on the `PATH`, say whether Rust is installed, and uninstall.
- **`.github/workflows/release.yml`:** checks the tag, runs all of CI, builds and tries five targets, then publishes the release with `SHA256SUMS`, build provenance and the install scripts. Run by hand, it does everything but publish.
- **`.github/workflows/ci.yml`:** can be called by the release workflow, and has a new `cli-release` job that builds, installs and tries an archive on each system, with `shellcheck` on the scripts.
- **Documentation:** the README's Getting started and the guide's first chapter start from the one-line install; CONTRIBUTING has the release archive in its tools and a new "Making a release" section, with the macOS signing secrets.
- **[R01's overview](../overviews/R01-first-release.md):** depends on M31, and says how the crates are published only from a tag.

## Results

| # | Criterion | Result | Evidence |
|---|---|---|---|
| 1 | A tag on `main` publishes a release for all three systems; a wrong tag publishes nothing | Not met | `release.yml` is written: `check-tag` stops a tag that is not on `main` or does not match the version, and `publish` checks that the three needed archives are there. It has not run yet: the trial release (step 10) and the first tag do that. |
| 2 | One line installs `dovetail` for one user and puts it on the `PATH`, on a clean machine of each system | Not met | Both scripts installed, installed again, refused a wrong checksum and uninstalled here, from a local archive. `install.sh` ran only in Git Bash with a stand-in `uname`. The checks by hand passed on macOS and on Linux on 2026-12-08 (step 14). Waits for the check by hand on Windows. |
| 3 | With Rust and no clone, `dovetail new`, `dev` and `build --package` work on all three systems | Not met | Unit tests `a_released_command_depends_on_its_tag_then_on_crates_io` and `a_path_must_be_a_copy_of_dovetail`. `try.sh --full` on Windows made, built, tested and packaged a project with an installed archive, but with `--path` to this clone, since there is no tag yet. The checks by hand passed on macOS and on Linux on 2026-12-08 (step 14). Waits for a release and the check by hand on Windows. |
| 4 | `dovetail update` replaces the command on all three systems, and the install line does the same | Not met | Unit tests `the_latest_tag_comes_from_the_address`, `scripts_come_from_the_release` and `a_build_from_source_does_not_update_itself`. It cannot be tried until two releases exist. The checks by hand passed on macOS and on Linux on 2026-12-08 (step 14). Waits for the check by hand on Windows. |
| 5 | The release workflow tries its own archives on each system before publishing | Met | Each `build` job runs `try.sh --full` on its archive and keeps it only if that passes, and `publish` needs every `build` job. The trial release on 2026-12-04, run by hand on `main`, passed every job: all five targets were built and tried with `try.sh --full`, and `publish` was skipped, as it should be. |
| 6 | The README and the guide start a new developer from the one-line install | Met | `README.md` Getting started and `docs/guide/01-getting-started.md` start with the two one-line installs. |

Unit tests in `tools/release`: `options_are_read`, `macos_is_one_program_for_both_processors_unless_asked`, `archives_are_named_for_their_version_and_target`, `only_the_installer_is_built_for_size_above_speed`, `the_readme_says_how_to_start`, `notarytool_answers_are_read`, `without_a_profile_nothing_is_notarised` and `an_archive_holds_one_folder_with_everything`. In `dovetail-cli`: `the_version_says_where_the_command_came_from` and `versions_are_read_and_compared` as well as those above. `cargo test --workspace` and `cargo clippy` pass on Windows, and clippy passes for the Linux and macOS targets.

## Changes from the plan

- **The release's `test` job** calls `ci.yml` itself, through `workflow_call`, instead of repeating some of its steps. A release runs every CI job.
- **The `try` job became a step** of each `build` job, `try.sh --full`. An archive is kept only when it passes, so an Arm target that fails leaves nothing to publish. `publish` checks that the three needed targets are there.
- **The archives are made with the system's `tar`,** not `dovetail-package`'s archive code, which is private. On Windows `tar` is bsdtar and writes ZIP files too. `tools/release` has no dependencies.
- **macOS signing is done by `tools/release` itself,** with `codesign` and `notarytool`, not through `finish_mac`, which signs app bundles and staples disk images. A bare program cannot be stapled, so Gatekeeper looks its ticket up online.
- **`--version` shows the system and processor** it runs on, not the Rust target, which the command does not know.
- **Step 13 was added:** signing with the developer's identity and notarising on the macOS runner, from the repository's secrets.

## Known issues

- None recorded as bugs. The checks by hand passed on macOS and on Linux on 2026-12-08; those on Windows are still to do.
- The `.sh` files are not marked executable in git. The workflows run them with `sh`, so nothing depends on it.

## Measurements

| What | Platform | Result |
|---|---|---|
| `dovetail.exe`, with the size settings | Windows x64 | 0.7 MB |
| `dovetail-installer.exe`, with the size settings | Windows x64 | 4.0 MB |
| Release archive (ZIP) | Windows x64 | 2.2 MB |
| Archives for the other targets | Linux, macOS, Windows Arm | Not measured yet: the trial release built them, but their sizes were not recorded |
| Time of a release | All | Not measured yet: the trial release's time was not recorded |
| A new project's first build with a git dependency | All | Not measured yet: needs a tag |

## Follow-up

- **The sizes and time above:** record them from the next run of "Release", by hand from the Actions tab or from the first real release. The trial release on 2026-12-04 passed but did not record them.
- **Step 14, checks by hand** on a clean machine of Windows, including SmartScreen and Defender, `dovetail update` between two releases, and uninstalling. Those on macOS and Linux passed on 2026-12-08.
- **The macOS signing secrets** are not set yet. Until they are, releases are signed ad hoc.
- **Signing on Windows** needs a certificate; left for later (D0039).
- **A shorter install address** and **system package managers** (winget, Homebrew, Scoop) are left for later, as the overview says.
- **If the git dependency is too slow** for a new project's first build, a new decision can choose a source archive in the release instead, until R01.
