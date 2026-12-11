# M05 — CLI and rebuild loop

| Field | Value |
|---|---|
| ID | M05 |
| Status | Done |
| Depends on | M04 |
| Last updated | 2026-12-09 |

## Summary

Builds the `dovetail` command (from `dovetail-cli`) with `new`, `dev` and `build`, and a reliable rebuild-and-restart loop. It is the first thing a new developer touches, and a fast loop speeds up every later milestone.

## Scope

- **In:** `dovetail new <name>`, which makes a small working project.
- **In:** `dovetail dev`, which watches source files, rebuilds and restarts the application.
- **In:** `dovetail build --release`, a release build for the current system.
- **In:** clear messages when a build fails.
- **Out:** live updates without a restart (after the first release).
- **Out:** packaging for installers ([M27](M27-packaging.md)).
- **Out:** building for another system from one machine (after the first release).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A project created by `dovetail new <name>` builds and runs with no changes. | Met | `crates/dovetail-cli/tests/new_project.rs`, in CI on all three systems |
| 2 | `dovetail dev` rebuilds and restarts the application when a source file is saved, and keeps the window position. | Met | Scripted check on Windows |
| 3 | The time from saving a file to the restarted application is measured and recorded. | Met | 5.1–5.2 s on Windows (Notes) |
| 4 | `dovetail build --release` makes a release binary for the current operating system. | Met | `new_project` test; 7.3 MB program on Windows |
| 5 | When a build fails, `dovetail dev` shows a clear error and keeps running. | Met | Scripted check on Windows |

## Decisions

None.

## Built

- `crates/dovetail-cli/src/main.rs`: hand-written argument parsing (no dependencies, [D0002](M00-workspace-foundation.md)); unknown commands or options print a clear message and the usage. `--help` after a command, or `help` before it, shows that command's help ([#47](https://github.com/obsidianreachltd/dovetail-ui/issues/47)).
- `crates/dovetail-cli/src/new.rs`: `dovetail new <name> [--path <repo>]`; `check_name` (valid crate name), refuses a non-empty folder; writes `Cargo.toml` (own empty `[workspace]`), `src/main.rs` (counter with a test), `messages/en.ftl`, `rust-toolchain.toml`, `AGENTS.md`, `CLAUDE.md`, `.gitignore` and `icon.svg`.
- `new.rs` `Source`: a new project depends on `dovetail-ui` by path (a repository clone), by git tag (a released command), or by crates.io version (after R01) ([M31](M31-cli-releases.md)).
- `crates/dovetail-cli/src/cargo.rs`: `dovetail build [--release]` runs `cargo build` with JSON messages, shows the compiler's messages unescaped and in colour, and prints `Built <path>`.
- `crates/dovetail-cli/src/dev.rs`: `dovetail dev`; polls modification times of `src/`, `assets/` and `Cargo.toml` every 200 ms; runs a copy of the program from `target/dovetail-dev/`, alternating `<name>-dev-0` and `<name>-dev-1`; replaces the running program only after a successful build; reports the restart time.
- `crates/dovetail-desktop/src/dev.rs`: `DOVETAIL_DEV_STATE` keeps windows' places across restarts (as saved windows' text); `DOVETAIL_DEV_READY` is written after the first frame.
- Unit tests in `dovetail-cli` (arguments, names, template, JSON path, unescaping, file watching) and in `dovetail-desktop/src/dev.rs` (window placement).
- `crates/dovetail-cli/tests/new_project.rs`: ignored by default; CI's `check` job runs it with `--ignored`.

## Left to do

Nothing.

## Notes

- Windows trap: the linker cannot replace a running program, so `dovetail dev` runs a copy, and alternates two copy names so it never overwrites the running one.
- Stopping the old program is a hard kill. Window places are saved on every move, so nothing is lost.
- Polling modification times sees both save styles (write in place, or write and rename).
- Wayland does not let a program place its own window, so `dovetail dev` keeps only the size there.
- Measured on Windows, debug, NVIDIA TITAN RTX on Vulkan, one string edit: save to restarted window 5.1–5.2 s, of which 3.0 s is the incremental build and 1.9–2.1 s is start to first frame (mostly GPU set-up).
- First build of a new project with nothing cached: 42 s debug, 46 s release. Release program: 7.3 MB.
- A path-dependent project breaks if the Dovetail source folder moves.

## Follow-up

- Run the dev loop by hand on Linux (X11 and Wayland) and macOS.
- Find out why GPU set-up takes about 2 s at start.
- Consider the system's file-change notifications instead of the 200 ms poll, if the poll proves to matter.
- Live UI updates without a restart (after the first release).
