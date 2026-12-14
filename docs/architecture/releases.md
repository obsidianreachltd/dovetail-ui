# Releases

How the crates are versioned, the order they are published in, and what a release may change. [D0052](../milestones/R01-first-release.md) set this policy, and [D0051](../milestones/R01-first-release.md) set how the crates are published. The steps for a maintainer are in [CONTRIBUTING.md](../../CONTRIBUTING.md#publishing-the-crates).

## One version

- Every crate in `crates/` has the version in the root `Cargo.toml`'s `[workspace.package]`. They are released together, and a release changes the version of all of them, even those that did not change.
- A release is made only from a tag `v` and that version, such as `v0.1.0`, by the release workflow.
- A breaking change to any crate is a breaking release of all of them. So an application that keeps its `dovetail-*` dependencies at one version always has crates that fit together.
- Examples, prototypes and tools are not published. They keep `publish = false` and their own version.

## The publishing order

`cargo publish --workspace` publishes each crate after every crate it depends on, and waits for each to appear on crates.io. Normal and build dependencies set the order. Dev-dependencies do not, because they are paths with no version and are left out of the package ([D0051](../milestones/R01-first-release.md)).

The order is in tiers. A crate depends only on crates in tiers before its own, so the crates within a tier may go in any order.

| Tier | Crates |
|---|---|
| 1 | `dovetail-core`, `dovetail-macros`, `dovetail-text` |
| 2 | `dovetail-image`, `dovetail-layout`, `dovetail-locale`, `dovetail-theme` |
| 3 | `dovetail-controls`, `dovetail-docking`, `dovetail-render`, `dovetail-session` |
| 4 | `dovetail-commands` |
| 5 | `dovetail-data`, `dovetail-documents`, `dovetail-print`, `dovetail-richtext` |
| 6 | `dovetail-desktop` |
| 7 | `dovetail-package`, `dovetail-testing` |
| 8 | `dovetail-ui` |
| 9 | `dovetail-cli` |

- **If publishing stops part-way,** the crates already out stay. Once the cause is fixed, publish the rest from the same tag, in this order, with `cargo publish -p` for each.
- **A new crate** goes in the tier after the last of its dependencies. Add it to this table in the same pull request.
- **A dependency that changes the order** changes the table too. Cargo works the order out for itself, so a table that is out of date does not stop a release, but it misleads a maintainer who publishes the rest by hand.

## What a release may change

The versions follow [Cargo's rules for SemVer](https://doc.rust-lang.org/cargo/reference/semver.html). Before 1.0, the second number is the breaking one: `0.2.0` may break code written for `0.1.x`, and `0.1.1` may not.

### A breaking release

A breaking release is needed for any of these. Before 1.0 it is the next minor version, and from 1.0 the next major version.

- **Names:** an item is removed, renamed or moved to another path, a public module is removed, or the facade `dovetail` stops re-exporting something.
- **Functions:** a parameter is added, removed or changes type, a return type changes, or a function returns an error type it did not return before.
- **Types:**
  - a public struct whose fields are all public gains a field, or a private field;
  - an enum not marked `#[non_exhaustive]` gains a variant;
  - a trait gains a method that has no default, or loses one;
  - a type stops implementing a trait, such as `Clone`, `Send` or `PartialEq`.
- **Behaviour:** a function does something different from what its documentation said, in a way that code may depend on. A bug fix is not breaking, even if code relied on the bug, unless many applications are known to rely on it.
- **Public dependencies:** wgpu is part of the API ([D0036](../milestones/M30-api-review.md)), through `dovetail::render::wgpu`. Upgrading it to a version that is not compatible is a breaking release. winit, AccessKit and the other dependencies are not part of the API: upgrading them is not breaking unless something public changes with them.
- **The Rust version:** raising `rust-version`, now Rust 1.89, is done only in a breaking release.
- **Features:** a feature is removed or renamed, or stops turning on what it did.

### A compatible release

Anything else may go in a compatible release: the next patch version before 1.0, and the next minor or patch version from 1.0. For example:

- new items, modules, functions, methods and trait implementations;
- new variants of an enum marked `#[non_exhaustive]`, and new fields of a struct marked `#[non_exhaustive]` or with private fields;
- new features that are off by default;
- bug fixes, performance, documentation and new translations.

A new item may still break code that imports with `*` or calls a method of the same name on a trait. Cargo counts this as compatible, and so do we.

### Renaming

An item that is renamed keeps its old name until the next breaking release, as an alias marked `#[deprecated(note = "...")]` that names the new one. [M30](../milestones/M30-api-review.md) removed old names without this, but only because nothing was published.

### Files the framework writes

Files the framework keeps for the user start with a header and a number, such as `dovetail-settings 1`, `dovetail-windows 1`, `dovetail-dock 1`, `dovetail-recent 1` and `dovetail-recovery 1`.

- Every release reads the files that earlier releases wrote, so an upgrade never loses the user's settings or unsaved work.
- What older releases can read is kept that way. A new setting is a new name in the settings file, which older releases keep and ignore.
- A change to a format that older releases cannot read raises its number, and is made only in a breaking release. An older release reads a file with a newer number as an error and starts without what it holds. When it next saves, it writes the file in its own format, so what the newer release kept is lost. Such a change is therefore rare, and its release notes say so.

### Yanking

A release that is broken is yanked on crates.io, and the fix is the next patch version. A version number is never used twice. Yanking stops new projects choosing the version, but does not stop those whose `Cargo.lock` already has it.

## Checking a release

Before tagging, the maintainer reads the changes since the last release for anything in [A breaking release](#a-breaking-release), and chooses the version by it. Pull requests that break the API say so in their description, so this is quick.
