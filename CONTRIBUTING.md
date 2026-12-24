# Contributing to Dovetail UI

Thank you for helping. This guide explains how to set up, how work is organised, and how to write changes and documents. AI coding agents also follow [AGENTS.md](AGENTS.md).

## Setup

1. Install Rust with [rustup](https://rustup.rs). The repository's `rust-toolchain.toml` pins the version used for building, linting and testing, and rustup installs it the first time you run `cargo` here. The oldest version Dovetail supports is Rust 1.89 (`rust-version` in `Cargo.toml`).
   - On Windows, rustup installs the pinned version for its default host. Make sure that is MSVC, because the GNU build cannot build wgpu: `rustup set default-host x86_64-pc-windows-msvc`.
   - To upgrade the pinned version, change it in `rust-toolchain.toml` and `.github/workflows/ci.yml`, fix any new clippy lints, and regenerate the macro error snapshots.
2. Add the tools: `rustup component add rustfmt clippy`.
3. Clone the repository and run `cargo build`.
4. To use the `dovetail` command you are working on, install it from your copy with `cargo install --path crates/dovetail-cli`. Projects it makes use your copy by path. A released command does the same with `dovetail new <name> --path <your copy>`.

Dovetail supports Windows, Linux and macOS. On Linux, test with both X11 and Wayland when your change affects windows or input.

## How work is organised

Work is divided into milestones. The [completion matrix](docs/milestones/README.md) shows where each one stands. Each milestone has one file, written from the [milestone template](docs/milestones/_template.md):

1. **Not started:** the summary, scope and "Done when" criteria.
2. **Planned:** the steps are written under "Left to do".
3. **In progress:** as each step is finished, move what it made into "Built", and set the criterion it meets to Met.
4. **Done:** every criterion is Met and "Left to do" says "Nothing".

Keep the file short. It says what exists and what is left, not how the work went: git history keeps that. Keep the status the same in the file and the matrix.

## Making a change

1. Create a branch from `main`, named after the milestone or bug, such as `m01-device-loss` or `issue-36-macos-undo`.
2. Keep each commit to one change, with a short first line in the present tense ("Add surface resize handling").
3. Before you open a pull request, run:

   ```sh
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

4. Open a pull request against `main`. Say which milestone step or bug it covers, and update the related documents in the same pull request.
5. CI must pass on Windows, Linux and macOS before it is merged.
6. A maintainer approves it and squashes it into `main`. See [Repository rules](#repository-rules).

## Other tests and tools

How to write tests for controls and applications, headless, with pictures or with real windows, is in [testing](docs/architecture/testing.md).

Some tests are left out of `cargo test --workspace`, because they need a GPU, change something on your machine, or need files that are not committed.

- **Examples' self-tests:** `cargo run -p example-<name> -- --self-test` drives the example's window by itself and exits with a failure code if a check fails. Run them all after a change to windows, layout or painting.
- **GPU tests** are `#[ignore]`d: `cargo test -p dovetail-render --all-features -- --ignored`. The sharpness test also needs the system fonts.
- **Real-window tests** open windows and drive them through the window itself: `cargo test -p dovetail-testing --features windows --test windows --test quit -- --ignored`. They take focus while they run. Add a word after `--ignored` to run only the tests whose names hold it.
- **Picture tests** compare painted elements with the PNGs in `tests/pictures/`, and need a GPU: `cargo test -p dovetail-testing --features pictures -- --ignored`. When one fails, the picture painted now and a picture of the difference are in `target/dovetail-pictures/`. After a change on purpose, run them with `DOVETAIL_UPDATE_PICTURES=1` to save the new pictures, and look at each one before committing it.
- **A picture of the painter's output:** `cargo run -p dovetail-render --example snapshot -- out.png 2`.
- **The clipboard test** is `#[ignore]`d because it changes the real clipboard: `cargo test -p dovetail-desktop -- --ignored clipboard`.
- **Accessibility checks on Windows**, through UI Automation, are in `tools/access-check/`.
- **Packaging (M27):** in `examples/documents`, `cargo run -p dovetail-cli --bin dovetail -- build --package` makes the package for this system in `target/dovetail/package/`. Then `cargo run -p package-check -- --project examples/documents` installs it for you, checks it, runs the installed copy's self-test and uninstalls it. On Windows this writes to your registry and Start menu, and takes it all away again. The new-project test (`cargo test -p dovetail-cli --test new_project -- --ignored`) also packages a new project.
- **The command's release archive (M31):** `cargo run -p release -- --quick` builds `dovetail` and `dovetail-installer` and puts them in `target/dovetail/release/dovetail-<version>-<target>.zip` or `.tar.gz`. Without `--quick` it uses the release's size settings, which take longer. `sh tools/release/try.sh <archive> --path .` then installs it with the install script into a temporary folder, makes and builds a new project with it, and uninstalls it. On Windows, run it in Git Bash. It never touches your own install or your `PATH`.
- **Another language:** `DOVETAIL_LOCALE=ar cargo run -p example-languages` runs an application in Arabic, or any other locale, without changing the system's language. Tests run in English unless they choose a locale.
- **Light, dark or high contrast:** `DOVETAIL_APPEARANCE=dark cargo run -p example-themes` runs an application as if the system were set to dark mode, without changing the system. It takes `light`, `dark` or `high-contrast`, and reaches applications whose theme follows the system.
- **Compact or comfortable:** `DOVETAIL_DENSITY=compact cargo run -p example-form` runs an application in compact density, or `comfortable`, whatever density the application chose. The outermost `Theme` applies it.
- **The guide's samples:** every Rust, TOML and Fluent sample in `docs/guide/` is copied from a marked region of `examples/guide`, and `cargo test -p example-guide --test samples` fails when one differs. After changing the code, run it with `GUIDE_SAMPLES=write` to copy the regions into the guide again, and read the changed text around them. Each chapter's program has its own self-test: `cargo run -p example-guide --bin chapter-NN -- --self-test`.
- **Macro error messages:** after a deliberate change, run `TRYBUILD=overwrite cargo test -p dovetail-macros --test compile_fail`, and review every `.stderr` difference.
- **Platform code for other systems:** type-check it with `cargo clippy -p dovetail-desktop --target aarch64-apple-darwin -- -D warnings` and `--target x86_64-unknown-linux-gnu`. Add the targets first with `rustup target add`.
- **Unicode tables:** download the UCD 17.0.0 files into `tools/ucd/data/17.0.0/`, then run `cargo run -p ucd-gen -- 17.0.0` ([D0014](docs/milestones/M06-text-and-input.md)). The bidirectional conformance tests also read the whole UCD test files from there when they are present.
- **Test files that are not committed**, in git-ignored folders. The tests that use them are skipped when the files are missing:
  - `tools/fonts/`: two Adobe CFF fonts (SIL Open Font License) for `crates/dovetail-text/tests/cff_fonts.rs`: [SourceSans3-Regular.otf](https://raw.githubusercontent.com/adobe-fonts/source-sans/release/OTF/SourceSans3-Regular.otf) and [SourceHanSansJP-Regular.otf](https://raw.githubusercontent.com/adobe-fonts/source-han-sans/release/SubsetOTF/JP/SourceHanSansJP-Regular.otf);
  - `tools/images/`: test images from the Go source tree, for the image decoder tests. Copy them from a Go installation: `src/image/testdata/*` and `src/image/png/testdata/*.png` into `tools/images/go/`, and `src/image/png/testdata/pngsuite/*` into `tools/images/pngsuite/`.

## Making a release

The `dovetail` command is released by `.github/workflows/release.yml` when `main` is tagged ([M31](docs/milestones/M31-cli-releases.md), [D0039](docs/milestones/M31-cli-releases.md)). Once the publish guard is removed, the same workflow publishes the crates ([D0051](docs/milestones/R01-first-release.md)).

1. Change `version` in the root `Cargo.toml`'s `[workspace.package]`, and the `version` of each crate in `[workspace.dependencies]`, to the new version. Merge that to `main` as an ordinary change.
2. Tag that commit on `main` and push the tag. Only repository admins can push `v*` tags:

   ```sh
   git tag v0.2.0
   git push origin v0.2.0
   ```

3. The workflow checks that the tag is on `main` and matches the version, and runs CI's checks.
4. If the crates are to be published, it waits for a maintainer to approve the `publish the crates` job, then publishes them with `cargo publish --workspace`.
5. It builds and tries the command on each system, and publishes the release with the archives, `SHA256SUMS` and the install scripts.

If it fails before step 4, nothing is published. Fix the cause on `main`, delete the tag (`git push --delete origin v0.2.0`, then `git tag -d v0.2.0`), and tag again. Once a release is published, never move its tag: publish a new patch version instead.

To try the workflow without publishing, run it by hand from the Actions tab on any branch. It does everything but publish.

The macOS programs are signed with the developer's identity and notarised when the repository has these secrets; without them they are signed ad hoc:

- `MACOS_CERTIFICATE`: a Developer ID Application certificate with its private key, exported as a `.p12` file, in base64 (`base64 -i certificate.p12`);
- `MACOS_CERTIFICATE_PASSWORD`: that file's password;
- `MACOS_NOTARY_KEY`: the text of an App Store Connect API key's `.p8` file;
- `MACOS_NOTARY_KEY_ID` and `MACOS_NOTARY_ISSUER`: the key's id and its issuer id.

The repository variable `DOVETAIL_RELEASE_SOURCE` says where new projects get the framework from: `git` (the default) until the crates are published in R01, then `crates-io`.

### Publishing the crates

The crates are published only while `[workspace.package]` in the root `Cargo.toml` has no `publish = false`. The workflow stops if that and `DOVETAIL_RELEASE_SOURCE` disagree. Publishing cannot be undone: a version can be yanked, but its number cannot be used again. If publishing stops part-way, the crates already out stay; publish the rest from the tag once the cause is fixed. A broken crate is yanked, and the fix is a new patch version.

On GitHub, before the first release:

- an environment named `crates-io`, under Settings, then Environments, with a required reviewer and only `v*` tags allowed to deploy;
- in it, a secret `CARGO_REGISTRY_TOKEN`: a crates.io token with only the `publish-new` and `publish-update` scopes, limited to `dovetail-*`, with a short expiry.

After the first release, on crates.io, add a trusted publisher to each crate: this repository, the workflow `release.yml` and the environment `crates-io`. Then delete the secret and the token. The job then gets a short-lived token through `rust-lang/crates-io-auth-action`. A new crate needs the secret again for its first publish. Give each crate a second owner, so the crates do not depend on one account.

CI's `crates package` job builds every crate from its package on each pull request, as crates.io will.

The order the crates are published in, and what each kind of release may change, are in [releases](docs/architecture/releases.md). Choose the version from it before tagging. A pull request that breaks the API says so in its description.

## Repository rules

GitHub rulesets protect `main` and the release tags. They are kept in `.github/rulesets/`, and imported in the repository's Settings, under Rules, then Rulesets, with "Import a ruleset". GitHub does not read the files from there: after changing one, import it again and remove the old ruleset.

- **`protect-main.json`,** on `main`:
  - every change comes through a pull request, approved by someone with write access to the repository;
  - a push after the approval needs a new approval, from someone other than who pushed;
  - every review conversation is resolved;
  - pull requests are squashed, so `main` has one signed commit per pull request and no merge commits;
  - every job of `ci.yml` passes, on a branch that is up to date with `main`;
  - nobody can push to `main` directly, force-push to it or delete it;
  - repository admins may merge a pull request without an approval, so a maintainer working alone is not stopped, but still only through a pull request.
- **`protect-release-tags.json`,** on tags that start with `v`:
  - only repository admins can create, move or delete them, since a tag starts a release;
  - the release workflow makes no tags, so it needs no exception.

The required checks are named by the jobs' `name:` in `ci.yml`. When a job is added or renamed, or the Rust version in its name changes, change `protect-main.json` too and import it again. Otherwise pull requests wait for a check that never runs.

## Code style

- Format with `rustfmt` and follow `clippy`.
- Every public item has a documentation comment.
- Keep the [dependency rules](docs/architecture/crates.md#rules). `dovetail-core` depends on no other Dovetail crate.
- Adding a dependency beyond winit, wgpu and AccessKit needs a decision first.

### New public API

The framework follows the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html). [M30](docs/milestones/M30-api-review.md) brought the crates in line; keep them there:

- **Errors are types** that implement `std::error::Error` and `Display`, never `String` or `bool`. An error enum is `#[non_exhaustive]`, and an error that wraps another gives it from `source()`.
- **Every public type implements `Debug`.** Write it by hand, with `finish_non_exhaustive`, for a type that holds closures or system handles. Lints check this.
- **A function that returns `Result` says when in `# Errors`,** and one that panics on its arguments says when in `# Panics`. A lint checks the first.
- **No `bool` parameter** where an enum reads better at the call, such as `move_by(Direction::Backward, Step::Word, Extend::Select)` rather than `move_left(true, true)`.
- **No public field that holds a rule.** Keep the field private and check it in the constructor. A type that will gain fields or variants is `#[non_exhaustive]`, with constructors for tests. Property structs and `Style` stay open, so applications can fill them with `..Default::default()`.
- **Nothing new at `dovetail-core`'s root** unless applications use it. What only the desktop crate, the session and tests need goes in `dovetail_core::host`.
- **One name for one idea.** Check the [glossary](docs/glossary.md) and the other crates before naming something, and use the same property names across controls: `value`, `selected` and `on_change`.
- **Points, sizes and rectangles** use core's `Point`, `Size` and `Rect`, not tuples. (`Length` is a layout rule, not a size.)

### Text users see

Every word a package shows is a message, so it can be translated ([localisation](docs/architecture/localisation.md)). A test fails when one is written in the code.

- **Add new text to the package's `messages/en.ftl`,** with a comment saying where it is shown, and to `de.ftl` and `ar.ftl` too: Dovetail's packages use `messages!(complete)`. Mark a translation you are unsure of in the pull request, so a reader of the language checks it.
- **Show it with `tr!`,** while the component builds. Text made outside a build, such as a command's name, uses `Commands::named_by` or the system's locale.
- **One whole sentence in one message,** with placeholders for what changes, and counts as placeholders that choose a plural form. Never join pieces of text in code.
- **Numbers and dates** go through `NumberFormat` and `DateFormat`, never `format!`.
- **Check it right to left.** Something placed by `x` in code, or an icon that points a way, needs `keep_left_to_right`, `Icon::pointing`, or `mirror_key` for Left and Right. Run a test with `Options::in_locale` in Arabic, or the application with `DOVETAIL_LOCALE=ar`.

## Reporting a bug

Bugs are tracked as [GitHub issues](https://github.com/obsidianreachltd/dovetail-ui/issues?q=is%3Aissue+is%3Aopen+label%3Abug) labelled `bug`.

1. Check the open issues for the same bug.
2. Open an issue with the Bug report form, or with `gh issue create --label bug`. Give its summary, the smallest steps to reproduce it, what you expected, what happened, the platform, and the milestone it belongs to if you know it.
3. Say how severe it is, with one of the words below.
4. If a milestone file mentions the bug, link the issue there.

| Severity | Meaning |
|---|---|
| Critical | Crash, lost data, or a broken build on a supported platform. |
| High | A main feature does not work, and there is no workaround. |
| Medium | A feature works badly, or there is a workaround. |
| Low | A small or cosmetic problem. |

When a bug is fixed, add a test that fails without the fix, and put `Fixes #nn` in the pull request so the issue closes when it reaches `main`. A bug closed without a fix (it cannot be reproduced, or works as intended) is closed with a comment that says why. Do not leave an issue number in code comments for a fixed bug: say what the code guards against.

Ask for a new feature with the Feature request form.

## Proposing a decision

A decision is recorded in the "Decisions" section of the milestone that needs it, with the next free number: `grep -rhoE 'D[0-9]{4}' docs/milestones | sort | tail -1` shows the highest used. Write it as Proposed, and talk about it in a pull request before you mark it as Accepted. Do not edit an Accepted decision to change it: add a new one that says which it replaces, and mark the old one Replaced. Decisions that hold across the whole project are in [M00](docs/milestones/M00-workspace-foundation.md).

## Writing documents

- Start from the template for that kind of document, and keep its headings and their order.
- Write in British English, with plain words and short sentences.
- Use technical terms only when they are needed, and add new ones to the [glossary](docs/glossary.md).
- See the full [writing style](docs/README.md#writing-style).

## Licence

Dovetail UI is an open-source project owned by Obsidian Reach Ltd. It is licensed under MIT OR Apache-2.0 ([D0005](docs/milestones/M00-workspace-foundation.md)). Anyone may contribute.

Unless you say otherwise, any contribution you submit for inclusion is licensed under MIT OR Apache-2.0, as defined in the Apache-2.0 licence, with no extra terms. You keep the copyright of your contribution. Obsidian Reach Ltd and every other user receive it under those licences.

Do not add a separate copyright header to source files. The copyright for the project is in [NOTICE](NOTICE) and [LICENSE-MIT](LICENSE-MIT).
