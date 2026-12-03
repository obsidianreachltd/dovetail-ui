# M31 — CLI releases

| Field | Value |
|---|---|
| ID | M31 |
| Status | In progress |
| Depends on | M05, M27 |
| Plan | [M31 plan](../plans/M31-cli-releases.md) |
| Report | [M31 report](../reports/M31-cli-releases.md) |

## Summary

Publish the `dovetail` command as a download for Windows, macOS and Linux, built by GitHub Actions whenever `main` is tagged `v{x}.{y}.{z}`. A developer installs it with one line in a terminal, creates a project that finds the framework without a copy of the repository, and updates the command with `dovetail update`.

## Why it matters

- **Getting started is too slow:** today a developer clones the repository and runs `cargo install --path crates/dovetail-cli`, which builds the whole framework before they see anything.
- **New projects need the clone:** `dovetail new` writes a path to the clone that the command was built from, through `CARGO_MANIFEST_DIR`. A downloaded command has no clone, and that path would be the build machine's.
- **The first release needs it:** [R01](R01-first-release.md) should start its users from a download, not a clone. Its tag, `v0.1.0`, is the first one this workflow publishes.
- **Releases must be repeatable:** a release made by hand on one machine is hard to check and to repeat. A workflow on a tag builds the same way every time, and checks its own downloads before publishing them.
- **[M27](M27-packaging.md) needs it too:** on Windows, `dovetail build --package` takes the installer program from beside an installed `dovetail`. Without it, it builds the installer from the command's own source, which a downloaded command does not have.

## What it includes

- **A release workflow,** `.github/workflows/release.yml`, run when a tag `v{x}.{y}.{z}` is pushed:
  - it checks that the tag is on `main` and matches the workspace's version;
  - it runs the same checks as CI;
  - it builds `dovetail` and `dovetail-installer` for each system;
  - it makes an archive for each system, with checksums;
  - it installs its own archives, and creates, builds and packages a new project with them, on each system;
  - only then does it publish a GitHub release with the archives and the install scripts.
- **The archives:**
  - Windows: a `.zip`;
  - macOS: a `.tar.gz` with one program for both processors, signed ad hoc, or with the developer's identity when it is given;
  - Linux: a `.tar.gz`, built to run on older systems as well as new ones.
- **One-line installs:**
  - `install.sh` for macOS and Linux, run with `curl … | sh`;
  - `install.ps1` for Windows, run with `irm … | iex`;
  - each installs for one user with no administrator, checks the checksum, puts `dovetail` on the `PATH`, and says whether Rust is installed and where to get it.
- **How new projects find the framework:**
  - a released command writes a dependency on the version it was released as: a git tag of the repository before the crates are published, and the crates.io version after R01 publishes them;
  - a command built from a clone keeps writing a path to that clone, as today;
  - `dovetail new --path <clone>` chooses a clone on purpose.
- **Updating:**
  - `dovetail update`, which installs the latest release, or a given version, over the running command;
  - `dovetail update --check`, which only says whether there is a newer one;
  - running the install line again does the same.
- **Removing:** the install scripts take `--uninstall`.
- **Documentation:** the README's Getting started, the guide's first chapter, and how to make a release, in CONTRIBUTING.

## What it leaves out

- Publishing the crates to crates.io, and their order, which is [R01](R01-first-release.md)'s. After R01, `cargo install dovetail-cli` becomes another way to install.
- System package managers: winget, Homebrew, Scoop, apt and others. They can be added later from the same archives.
- Updating the framework version a project depends on. `dovetail update` updates the command only.
- Checking for updates when the command runs. The command never reaches the network unless asked.
- Pre-release tags such as `v0.2.0-beta.1`.
- Installing Rust. The scripts point to rustup.

## Done when

1. Pushing a tag `v{x}.{y}.{z}` to a commit on `main` publishes a GitHub release with `dovetail` for Windows, macOS and Linux and their checksums, and a tag that is not on `main` or does not match the workspace's version publishes nothing.
2. One line in a terminal installs `dovetail` for one user, with no administrator, and puts it on the `PATH`, on a clean machine of each system.
3. On a machine with Rust and no copy of the repository, `dovetail new`, `dovetail dev` and `dovetail build --package` work with the installed command, on all three systems.
4. `dovetail update` replaces the installed command with the latest release on all three systems, and running the install line again does the same.
5. The release workflow installs its own archives and creates, builds and packages a new project with them on each system before it publishes the release.
6. The README and the guide start a new developer from the one-line install.
