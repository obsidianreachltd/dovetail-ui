//! `dovetail new <name>`: creates a small working project.

use std::path::{Path, PathBuf};

use crate::release::{self, Published};

/// Where a new project gets the framework from (M31, D0039).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Source {
  /// A copy of the repository, by path: the one this command was built
  /// from, or one given with `--path`.
  Clone(PathBuf),
  /// The repository at a release's tag, until the crates are published.
  Git {
    /// The tag, such as `v0.1.0`.
    tag: String,
  },
  /// crates.io, from the first release (R01).
  CratesIo {
    /// The version, such as `0.1.0`.
    version: String,
  },
}

impl Source {
  /// Where this command's new projects get the framework from: the release
  /// it was built as, or the copy of the repository it was built from.
  pub(crate) fn for_this_command() -> Self {
    match (release::tag(), release::published()) {
      (Some(_), Some(Published::CratesIo)) => {
        Source::CratesIo { version: release::VERSION.to_owned() }
      },
      (Some(tag), _) => Source::Git { tag: tag.to_owned() },
      (None, _) => Source::Clone(plain_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
      )),
    }
  }

  /// The lines in `[dependencies]` for the framework and its testing
  /// package, each with a comment.
  fn dependencies(&self) -> (String, String) {
    let (comment, ui, testing) = match self {
      Source::Clone(root) => (
        "It comes from\n# your copy of the Dovetail repository, by path.",
        format!(
          "{{ package = \"dovetail-ui\", path = {} }}",
          toml_path(&root.join("crates").join("dovetail-ui"))
        ),
        format!(
          "{{ path = {}, features = [\"windows\"] }}",
          toml_path(&root.join("crates").join("dovetail-testing"))
        ),
      ),
      Source::Git { tag } => (
        "It comes from\n# the Dovetail repository, at the release this project was made with.",
        format!(
          "{{ package = \"dovetail-ui\", git = {}, tag = {} }}",
          toml_string(release::REPOSITORY),
          toml_string(tag)
        ),
        format!(
          "{{ git = {}, tag = {}, features = [\"windows\"] }}",
          toml_string(release::REPOSITORY),
          toml_string(tag)
        ),
      ),
      Source::CratesIo { version } => (
        "It comes from\n# crates.io.",
        format!(
          "{{ package = \"dovetail-ui\", version = {} }}",
          toml_string(version)
        ),
        format!(
          "{{ version = {}, features = [\"windows\"] }}",
          toml_string(version)
        ),
      ),
    };
    (
      format!(
        "# The Dovetail UI framework, used in code as `dovetail`. {comment}\ndovetail = {ui}"
      ),
      format!("dovetail-testing = {testing}"),
    )
  }

  /// Where the guide is, for the comment at the top of `main.rs`: a file
  /// in a copy of the repository, or the guide online at the release.
  fn guide(&self) -> (&'static str, String) {
    let online = |tag: &str| {
      format!("{}/blob/{tag}/docs/guide/README.md", release::REPOSITORY)
    };
    match self {
      Source::Clone(root) => (
        "The guide, in your copy of Dovetail, explains",
        root
          .join("docs")
          .join("guide")
          .join("README.md")
          .display()
          .to_string(),
      ),
      Source::Git { tag } => ("The guide explains", online(tag)),
      Source::CratesIo { version } => {
        ("The guide explains", online(&format!("v{version}")))
      },
    }
  }
}

/// `path` made absolute, in the ordinary form Cargo wants.
fn plain_path(path: &Path) -> PathBuf {
  let path = path
    .canonicalize()
    .unwrap_or_else(|_| path.to_owned());
  // On Windows, `canonicalize` gives a `\\?\C:\...` path.
  match path
    .to_str()
    .and_then(|p| p.strip_prefix(r"\\?\"))
  {
    Some(plain) => PathBuf::from(plain),
    None => path,
  }
}

/// A path as a TOML string.
fn toml_path(path: &Path) -> String {
  toml_string(&path.display().to_string())
}

/// Checks that `name` can be a Cargo package name, and says why not.
pub(crate) fn check_name(name: &str) -> Result<(), String> {
  let mut chars = name.chars();
  let first = chars.next().ok_or("the name is empty")?;
  if !first.is_ascii_alphabetic() {
    return Err(format!("`{name}` must start with a letter"));
  }
  if let Some(bad) = name
    .chars()
    .find(|c| !(c.is_ascii_alphanumeric() || *c == '-' || *c == '_'))
  {
    return Err(format!(
      "`{name}` may only use letters, digits, `-` and `_`, not `{bad}`"
    ));
  }
  if [
    "dovetail",
    "dovetail-ui",
    "test",
    "std",
    "core",
    "alloc",
  ]
  .contains(&name)
  {
    return Err(format!("`{name}` is reserved; choose another name"));
  }
  Ok(())
}

/// `my-app` as "My App", for the name people see.
fn title_case(name: &str) -> String {
  name
    .split(['-', '_'])
    .filter(|w| !w.is_empty())
    .map(|w| {
      let mut c = w.chars();
      c.next()
        .map(|f| f.to_uppercase().chain(c).collect::<String>())
        .unwrap_or_default()
    })
    .collect::<Vec<_>>()
    .join(" ")
}

/// A TOML string with backslashes and quotes escaped.
fn toml_string(text: &str) -> String {
  format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A new project's messages, in English (M22).
const MESSAGES: &str =
  "# The window's words in English. Each other language has a file with the
# same messages, such as de.ftl for German. `tr!(\"clicked\", count = 2)`
# shows one in the user's language.

# How many times the button was clicked: one or more.
clicked = { $count ->
    [one] Clicked { $count } time
   *[other] Clicked { $count } times
}

click-me = Click me
";

/// The Rust version a new project builds with: the one Dovetail itself is
/// built and tested with, in the repository's `rust-toolchain.toml`. A
/// test checks that the two are the same.
const TOOLCHAIN: &str =
  "# The Rust version this project builds with, which rustup installs on the
# first build. It is the version Dovetail was tested with when the project
# was made. New Rust versions bring new clippy lints, so upgrade it on
# purpose.
[toolchain]
channel = \"1.100.0\"
components = [\"clippy\", \"rustfmt\"]
profile = \"minimal\"
";

/// How `cargo fmt` lays out a new project: rustfmt's own style, as the
/// guide's code is. A test checks that the two are the same.
const RUSTFMT: &str =
  "# How `cargo fmt` lays out this project's code: rustfmt's own style, as
# the Dovetail guide's code is. This file also keeps that style when the
# project is inside a folder with a rustfmt.toml of its own.
edition = \"2024\"
style_edition = \"2024\"
";

/// A new project's file for Claude Code, which reads `CLAUDE.md` rather
/// than `AGENTS.md`. It imports `AGENTS.md`, so there is one set of rules.
const CLAUDE: &str = "<!-- Claude Code reads this file. The instructions are in AGENTS.md, which other coding agents read too. -->
@AGENTS.md
";

/// A new project's instructions for coding agents, such as Claude Code,
/// Codex and Cursor. `{title}` and `{guide}` are filled in by `files`.
const AGENTS: &str = "# AGENTS.md

Instructions for coding agents working in this project. People can follow them too.

## The project

{title} is a desktop application for Windows, Linux and macOS, built with Dovetail UI. The framework is the `dovetail-ui` package, used in code as `dovetail`.

- `src/main.rs` is the application, with its tests and its `--self-test`.
- `messages/` has the words the windows show: `en.ftl` in English, and a file for each other language.
- `Cargo.toml` has the package and, in `[package.metadata.dovetail]`, who the application is. Never change its `id` once people have installed the application.
- `icon.svg` is the application's icon.
- `rust-toolchain.toml` pins the Rust version. Change it only on purpose.
- `rustfmt.toml` sets how `cargo fmt` lays out the code.
- `CLAUDE.md` points Claude Code to this file. Keep the instructions here.

## Read before you write

- The guide explains each part of Dovetail, with a worked example: {guide}
- The API documentation is in `cargo doc --open`.
- Read the guide's chapter on a part of the framework before you use it for the first time. Do not guess its API.

## Writing the application

- **State is made while a component builds,** with `use_state`. This includes framework objects such as `Commands`, `Dock`, `Document`, `Selection` and `Expansion`, for example `use_state(Commands::new)`.
- **Keep state in signals, not in views.** Views are built again often. Docking builds a panel's content again when the panel moves.
- **Top-level windows are `Window` components,** opened while shown and closed when they go. Keep their places in `SavedWindows`, by name.
- **Keep the user's choices in `Settings`,** such as a theme or a unit, in a file in `dovetail::app_settings_dir()`, the application's own folder, named by its `id`. Make it with `use_state(Settings::new)`, and do not write files of your own for them.
- **Keep other data in the same folder.** What the user makes and saves is a `Document`. Data that is neither a document nor a setting, such as a list of recent searches or a cache, goes in a file of its own in `dovetail::app_settings_dir()`, written with `dovetail::write_whole`, so a crash never leaves half of it.
- **Edits go through `History`,** so they can be undone. Change a `Document` only with `edit`.
- **Colours come from the theme,** through `theme()`. Do not write fixed colours, so that light, dark and high-contrast themes all work.
- **Words come from `messages/`,** shown with `tr!`. Add each new message to `en.ftl`. While the application takes shape, words may be plain strings in the code, such as `text: \"Save\"`. To move one later, add it to `en.ftl` with a name, such as `save = Save`, and write `tr!(\"save\")` in its place. The build checks each `tr!` name against `en.ftl`.
- **Accessibility:** give every control a role and every text field a `label`. A picture has a label, or is decoration.
- **Animate with `use_animated`,** not timers of your own, so that less motion and tests reach it. Take the `Transition` from `theme().motion`.
- **Canvases use Dovetail's wgpu,** `dovetail::render::wgpu`, not a wgpu of their own.
- **Code on the UI thread reads the time with `dovetail::now()`,** so that tests can move it.
- **Log with `dovetail::info!` and the others,** not `println!`: `error!`, `warning!`, `info!` and `detail!` take a part, such as `\"files\"`, then the text. The log goes to a file in the `logs` folder of the same folder, which a user can send you. Show a crash's report on start with `CrashReportDialog`, from `dovetail::crash_reports()`.

## Testing

- **Test the user interface without a window first,** with `TestUi` from `dovetail-testing`. `src/main.rs` has an example.
- **Find elements by role and label,** as a screen reader would, with `role`, `label` and `text`.
- **Input goes through the window,** with `click`, `key` and `type_text`, never through the system.
- **Move the test clock with `advance`.** Never sleep for timers.
- **The `--self-test`** in `src/main.rs` drives the program in a real window with `TestWindows`. Run it with `cargo run -- --self-test`. Add to it only what a test without a window cannot check, such as drawing, dialogs and drags. The guide's chapter on testing shows how.
- **Add or change a test with each change in behaviour.**

## Commands

Run these before you finish any change:

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

- `dovetail dev` runs the application, and builds and starts it again on each save. It runs until it is stopped, so start it in the background, or use `dovetail build` only to check that the application builds.
- `cargo run -- --self-test` runs the self-test. Run it after a change to what the windows show.
- `dovetail build --package` makes an installer for this system.
";

/// The files of a new project called `name`.
pub(crate) fn files(
  name: &str,
  source: &Source,
) -> Vec<(&'static str, String)> {
  let (dependency, testing) = source.dependencies();
  let (guide_intro, guide) = source.guide();
  let cargo_toml = format!(
    r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[dependencies]
{dependency}
# Tests: those that run the window's components with no window, in
# `cargo test`, and the `--self-test`, which drives a real window. The
# self-test is part of the program, so this is not a dev-dependency.
{testing}

# Who the application is, for `dovetail build --package` and for the
# system while it runs. The id never changes once people have installed it.
[package.metadata.dovetail]
name = {title}
id = {id}
publisher = "Your name"
icon = "icon.svg"
description = "A Dovetail UI application"

# A kind of file the application opens, which the system then opens with
# it. Uncomment and edit it, and add more as needed.
# [[package.metadata.dovetail.file-types]]
# name = "Drawing"
# extensions = ["drawing"]
# mime = "application/x-drawing"
# role = "editor"

# This project builds on its own, even inside another Cargo workspace.
[workspace]
"#,
    title = toml_string(&title_case(name)),
    id = toml_string(&format!(
      "com.example.{}",
      name.to_ascii_lowercase().replace('_', "-")
    )),
  );
  let main_rs = format!(
    r#"//! Made with Dovetail UI. {guide_intro}
//! each part, starting from a program like this one:
//! {guide}

use dovetail::locale::tr;
use dovetail::prelude::*;

// The window's words, from the files in `messages/`: `en.ftl` in English,
// and one for each other language, such as `de.ftl` for German. Windows
// show them in the user's language.
dovetail::locale::messages!();

/// The application's window. Edit it while `dovetail dev` runs: each save
/// rebuilds and restarts it.
#[component]
fn App() -> View {{
    let count = use_state(|| 0);

    ui! {{
        Column {{
            Text {{
                value: tr!("clicked", count = count.get()),
                size: Some(24.0),
            }}

            Button {{
                text: tr!("click-me"),
                kind: ButtonKind::Filled,
                on_click: move |_| count.update(|count| *count += 1),
            }}
        }}
    }}
}}

fn main() {{
    // `--self-test` drives the program in a real window instead, below.
    if std::env::args().any(|a| a == "--self-test") {{
        self_test::run();
        return;
    }}
    // The name and id in Cargo.toml's [package.metadata.dovetail].
    dovetail::set_identity(dovetail::identity!());
    if let Err(error) = dovetail::run({title}, ui! {{ App {{}} }}) {{
        eprintln!("{{error}}");
        std::process::exit(1);
    }}
}}

/// Run these with `cargo test`. They run the window's components with no
/// window, find what is shown as a screen reader would, and click through
/// the window's own input.
#[cfg(test)]
mod tests {{
    use super::*;
    use dovetail_testing::{{TestUi, label, text}};

    #[test]
    fn clicking_the_button_counts() {{
        let mut ui = TestUi::new(ui! {{ App {{}} }});
        ui.find(text("Clicked 0 times"));
        ui.click(label("Click me"));
        ui.find(text("Clicked 1 time"));
    }}
}}

/// Run this with `cargo run -- --self-test`. It opens the window for real,
/// as the program does, and clicks through the window's own input. Check
/// here only what a test without a window cannot.
mod self_test {{
    use dovetail::prelude::*;
    use dovetail_testing::windows::TestWindows;
    use dovetail_testing::{{label, text}};

    pub fn run() {{
        let mut t = TestWindows::new();
        let w = t.open({title}, (400.0, 300.0), ui! {{ super::App {{}} }});
        t.find(w, text("Clicked 0 times"));
        t.click(w, label("Click me"));
        t.find(w, text("Clicked 1 time"));
        println!("PASS  the button counts its clicks");
        t.close(w);
    }}
}}
"#,
    // Names are letters, digits, `-` and `_` (`check_name`), so this is a
    // valid Rust string literal too.
    title = toml_string(name),
  );
  vec![
    ("Cargo.toml", cargo_toml),
    ("src/main.rs", main_rs),
    ("messages/en.ftl", MESSAGES.to_owned()),
    ("rust-toolchain.toml", TOOLCHAIN.to_owned()),
    ("CLAUDE.md", CLAUDE.to_owned()),
    (
      "AGENTS.md",
      AGENTS
        .replace("{title}", &title_case(name))
        .replace("{guide}", &guide),
    ),
    ("rustfmt.toml", RUSTFMT.to_owned()),
    (".gitignore", "/target\n".to_owned()),
    ("icon.svg", dovetail::package::DEFAULT_ICON.to_owned()),
  ]
}

/// Makes the project `name`, with the framework from the copy of the
/// repository at `path` if one is given, or else from where this command
/// came from. A `name` of `.` makes it in the folder the command runs in,
/// named after that folder.
pub fn run(
  name: &str,
  path: Option<&Path>,
) -> Result<(), String> {
  let here = name == ".";
  let (name, folder) = if here {
    let folder = std::env::current_dir()
      .map_err(|e| format!("cannot find the current folder: {e}"))?;
    (folder_name(&folder)?, folder)
  } else {
    check_name(name)?;
    (name.to_owned(), PathBuf::from(name))
  };
  let name = name.as_str();
  if !is_empty(&folder)? {
    return Err(if here {
      "this folder is not empty; run `dovetail new <name>` to make a new folder"
        .to_owned()
    } else {
      format!("the folder `{name}` already exists and is not empty")
    });
  }
  let source = match path {
    Some(path) => {
      let root = plain_path(path);
      if !is_clone(&root) {
        return Err(format!(
          "`{}` is not a copy of the Dovetail repository: it has no `crates/dovetail-ui/Cargo.toml`",
          path.display()
        ));
      }
      Source::Clone(root)
    },
    None => Source::for_this_command(),
  };
  if let Source::Clone(root) = &source
    && path.is_none()
    && !is_clone(root)
  {
    return Err(format!(
      "cannot find the copy of Dovetail this `dovetail` was built from, at `{}`; it has moved. Install `dovetail` again, or give `--path <copy of Dovetail>`",
      root.display()
    ));
  }
  write(&folder, &files(name, &source))?;
  if here {
    println!("Created `{name}` here. To run it:\n\n    dovetail dev\n");
  } else {
    println!(
      "Created `{name}`. To run it:\n\n    cd {name}\n    dovetail dev\n"
    );
  }
  if !matches!(source, Source::Clone(_)) && which("cargo").is_none() {
    println!(
      "Dovetail needs Rust to build it. Install it from https://rustup.rs first.\n"
    );
  }
  Ok(())
}

/// The package name for a project made in `folder`: the folder's own name,
/// if it can be one.
fn folder_name(folder: &Path) -> Result<String, String> {
  let name = folder
    .file_name()
    .and_then(|n| n.to_str())
    .ok_or("this folder has no name a project can take")?;
  check_name(name).map_err(|why| {
    format!(
      "this folder's name cannot name a project: {why}. Rename the folder, or run `dovetail new <name>` to make a new one"
    )
  })?;
  Ok(name.to_owned())
}

/// Whether `folder` is missing or empty. A `.git` folder alone counts as
/// empty, so a project can be made in a repository just made with
/// `git init`.
fn is_empty(folder: &Path) -> Result<bool, String> {
  if !folder.exists() {
    return Ok(true);
  }
  let entries = folder
    .read_dir()
    .map_err(|e| format!("cannot read `{}`: {e}", folder.display()))?;
  for entry in entries {
    let entry =
      entry.map_err(|e| format!("cannot read `{}`: {e}", folder.display()))?;
    if entry.file_name() != ".git" {
      return Ok(false);
    }
  }
  Ok(true)
}

/// Writes `files` into `folder`, making the folders they need.
fn write(
  folder: &Path,
  files: &[(&str, String)],
) -> Result<(), String> {
  for (file, contents) in files {
    let path = folder.join(file);
    if let Some(parent) = path.parent() {
      std::fs::create_dir_all(parent)
        .map_err(|e| format!("cannot create `{}`: {e}", parent.display()))?;
    }
    std::fs::write(&path, contents)
      .map_err(|e| format!("cannot write `{}`: {e}", path.display()))?;
  }
  Ok(())
}

/// Whether `root` is a copy of the Dovetail repository.
fn is_clone(root: &Path) -> bool {
  root
    .join("crates")
    .join("dovetail-ui")
    .join("Cargo.toml")
    .is_file()
}

/// The program `name` on the `PATH`, if there is one.
pub(crate) fn which(name: &str) -> Option<PathBuf> {
  let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
  std::env::split_paths(&std::env::var_os("PATH")?)
    .map(|dir| dir.join(&file))
    .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn good_names_pass() {
    for name in ["my-app", "pcb_studio", "App2"] {
      assert_eq!(check_name(name), Ok(()), "{name}");
    }
  }

  #[test]
  fn bad_names_say_why() {
    assert!(check_name("").unwrap_err().contains("empty"));
    assert!(
      check_name("2app")
        .unwrap_err()
        .contains("start with a letter")
    );
    assert!(
      check_name("my app")
        .unwrap_err()
        .contains("not ` `")
    );
    assert!(
      check_name("dovetail")
        .unwrap_err()
        .contains("reserved")
    );
  }

  /// The file `name` among a new project's files.
  fn file<'a>(
    files: &'a [(&str, String)],
    name: &str,
  ) -> &'a str {
    &files.iter().find(|(f, _)| *f == name).unwrap().1
  }

  #[test]
  fn the_program_points_to_the_guide() {
    let root = Path::new("src").join("dovetail");
    let made = files("my-app", &Source::Clone(root.clone()));
    let guide = root.join("docs").join("guide").join("README.md");
    let main = file(&made, "src/main.rs");
    assert!(
      main.contains(&format!(
        "//! Made with Dovetail UI. The guide, in your copy of Dovetail, explains\n//! each part, starting from a program like this one:\n//! {}\n",
        guide.display()
      )),
      "{main}"
    );
    // A command built from this repository points to its guide.
    let Source::Clone(here) = Source::for_this_command() else {
      panic!("a test build is a build from source")
    };
    assert!(
      here
        .join("docs")
        .join("guide")
        .join("README.md")
        .exists()
    );
    assert!(is_clone(&here));
    // A released command points to the guide online, at its tag.
    for source in [
      Source::Git { tag: "v0.1.0".into() },
      Source::CratesIo { version: "0.1.0".into() },
    ] {
      let files = files("my-app", &source);
      let main = file(&files, "src/main.rs");
      assert!(
        main.contains(&format!(
          "//! Made with Dovetail UI. The guide explains\n//! each part, starting from a program like this one:\n//! {}/blob/v0.1.0/docs/guide/README.md\n",
          release::REPOSITORY
        )),
        "{main}"
      );
    }
  }

  #[test]
  fn the_project_depends_on_dovetail_by_path_and_stands_alone() {
    let files =
      files("my-app", &Source::Clone(PathBuf::from(r"C:\src\dovetail")));
    let cargo = file(&files, "Cargo.toml");
    assert!(cargo.contains(r#"name = "my-app""#));
    assert!(
      cargo.contains(r#"path = "C:\\src\\dovetail\\crates\\dovetail-ui""#)
        || cargo.contains(r#"path = "C:\\src\\dovetail/crates/dovetail-ui""#),
      "{cargo}"
    );
    assert!(cargo.contains("\n[workspace]\n"));
    // Its identity, for packaging, and the icon it names.
    assert!(
      cargo.contains(
        "[package.metadata.dovetail]\nname = \"My App\"\nid = \"com.example.my-app\""
      ),
      "{cargo}"
    );
    assert!(
      files
        .iter()
        .any(|(f, c)| *f == "icon.svg" && c.starts_with("<svg"))
    );
    let main = file(&files, "src/main.rs");
    assert!(main.contains(r#"dovetail::run("my-app""#));
    assert!(main.contains("dovetail::set_identity(dovetail::identity!());"));
    assert!(main.contains("tr!(\"clicked\", count = count.get())"));
    assert!(main.contains("dovetail::locale::messages!();"));
    assert!(files.iter().any(
      |(f, c)| *f == "messages/en.ftl" && c.contains("click-me = Click me")
    ));
    // A test and a self-test come with it, and what they need: the testing
    // package, next to dovetail-ui, with its real windows. The self-test is
    // part of the program, so the package is not a dev-dependency.
    assert!(!cargo.contains("[dev-dependencies]"), "{cargo}");
    assert!(main.contains("fn clicking_the_button_counts()"));
    assert!(main.contains("self_test::run();"));
    assert!(main.contains(r#"t.open("my-app", "#), "{main}");
    // A path in this system's own form.
    let root = Path::new("src").join("dovetail");
    let native = super::files("my-app", &Source::Clone(root.clone()));
    let cargo = file(&native, "Cargo.toml");
    let testing = toml_path(&root.join("crates").join("dovetail-testing"));
    assert!(
      cargo.contains(&format!(
        "dovetail-testing = {{ path = {testing}, features = [\"windows\"] }}"
      )),
      "{cargo}"
    );
  }

  #[test]
  fn a_released_command_depends_on_its_tag_then_on_crates_io() {
    let git = files("my-app", &Source::Git { tag: "v0.1.0".into() });
    let cargo = file(&git, "Cargo.toml");
    let repo = toml_string(release::REPOSITORY);
    assert!(
      cargo.contains(&format!(
        "\ndovetail = {{ package = \"dovetail-ui\", git = {repo}, tag = \"v0.1.0\" }}\n"
      )),
      "{cargo}"
    );
    assert!(
      cargo.contains(&format!(
        "\ndovetail-testing = {{ git = {repo}, tag = \"v0.1.0\", features = [\"windows\"] }}\n"
      )),
      "{cargo}"
    );
    assert!(!cargo.contains("path ="), "{cargo}");

    let published =
      files("my-app", &Source::CratesIo { version: "0.1.0".into() });
    let cargo = file(&published, "Cargo.toml");
    assert!(
      cargo.contains(
        "\ndovetail = { package = \"dovetail-ui\", version = \"0.1.0\" }\n"
      ),
      "{cargo}"
    );
    assert!(
      cargo.contains(
        "\ndovetail-testing = { version = \"0.1.0\", features = [\"windows\"] }\n"
      ),
      "{cargo}"
    );
    assert!(!cargo.contains("git ="), "{cargo}");
  }

  #[test]
  fn the_project_has_instructions_for_coding_agents() {
    let root = Path::new("src").join("dovetail");
    let made = files("my-app", &Source::Clone(root.clone()));
    let agents = file(&made, "AGENTS.md");
    assert!(agents.starts_with("# AGENTS.md\n"), "{agents}");
    // Every placeholder is filled: the name people see, and the guide.
    assert!(!agents.contains("{title}") && !agents.contains("{guide}"));
    assert!(
      agents.contains("My App is a desktop application"),
      "{agents}"
    );
    let guide = root.join("docs").join("guide").join("README.md");
    assert!(
      agents.contains(&format!("worked example: {}\n", guide.display())),
      "{agents}"
    );
    // The framework's rules for applications, and the commands to run.
    for rule in [
      "`use_state`",
      "signals, not in views",
      "`Window` components",
      "`Settings`",
      "`dovetail::info!`",
      "`CrashReportDialog`",
      "`History`",
      "`theme()`",
      "`use_animated`",
      "`dovetail::render::wgpu`",
      "`TestUi`",
      "`advance`",
      "`--self-test`",
      "cargo fmt\n",
      "cargo clippy --all-targets -- -D warnings\n",
      "cargo test\n",
      "`dovetail dev`",
      "cargo run -- --self-test",
      "`dovetail build --package`",
      "`rust-toolchain.toml`",
      "`rustfmt.toml`",
      "`dovetail::write_whole`",
      "write `tr!(\"save\")` in its place",
    ] {
      assert!(agents.contains(rule), "no {rule} in {agents}");
    }
    // A released command points to the guide online.
    let git = files("my-app", &Source::Git { tag: "v0.1.0".into() });
    assert!(file(&git, "AGENTS.md").contains(&format!(
      "{}/blob/v0.1.0/docs/guide/README.md",
      release::REPOSITORY
    )));
  }

  #[test]
  fn claude_code_reads_the_same_instructions() {
    let made = files("my-app", &Source::Git { tag: "v0.1.0".into() });
    let claude = file(&made, "CLAUDE.md");
    assert!(claude.lines().any(|l| l == "@AGENTS.md"), "{claude}");
  }

  /// The `channel = "..."` line of a `rust-toolchain.toml`.
  fn channel(toolchain: &str) -> &str {
    toolchain
      .lines()
      .find(|l| l.starts_with("channel = "))
      .unwrap_or_else(|| panic!("no channel in {toolchain}"))
  }

  #[test]
  fn the_project_builds_with_the_rust_dovetail_is_tested_with() {
    let made = files("my-app", &Source::Git { tag: "v0.1.0".into() });
    let ours = std::fs::read_to_string(
      Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rust-toolchain.toml"),
    )
    .unwrap();
    assert_eq!(channel(file(&made, "rust-toolchain.toml")), channel(&ours));
  }

  /// The lines of a `rustfmt.toml` that set something.
  fn format_settings(toml: &str) -> Vec<&str> {
    toml
      .lines()
      .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
      .collect()
  }

  /// A new project is laid out as the guide's code is, which readers copy.
  #[test]
  fn the_project_is_formatted_as_the_guide_is() {
    let made = files("my-app", &Source::Git { tag: "v0.1.0".into() });
    let guide = std::fs::read_to_string(
      Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/guide/rustfmt.toml"),
    )
    .unwrap();
    assert_eq!(
      format_settings(file(&made, "rustfmt.toml")),
      format_settings(&guide)
    );
  }

  /// A fresh folder for a test called `name`, empty.
  fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
      .join(format!("dovetail-new-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
  }

  #[test]
  fn a_folder_with_only_git_in_it_is_empty() {
    let dir = scratch("empty");
    assert_eq!(is_empty(&dir.join("missing")), Ok(true));
    assert_eq!(is_empty(&dir), Ok(true));
    std::fs::create_dir(dir.join(".git")).unwrap();
    assert_eq!(is_empty(&dir), Ok(true));
    std::fs::write(dir.join("README.md"), "").unwrap();
    assert_eq!(is_empty(&dir), Ok(false));
    let _ = std::fs::remove_dir_all(&dir);
  }

  #[test]
  fn a_project_made_here_takes_the_folder_s_name() {
    let dir = scratch("here").join("my-garden");
    assert_eq!(folder_name(&dir), Ok("my-garden".to_owned()));
    let error = folder_name(&dir.with_file_name("my garden")).unwrap_err();
    assert!(error.contains("this folder's name cannot name a project"));
    assert!(error.contains("not ` `"), "{error}");
    // Its files go into the folder itself.
    std::fs::create_dir_all(&dir).unwrap();
    let made = files("my-garden", &Source::Git { tag: "v0.1.0".into() });
    write(&dir, &made).unwrap();
    assert!(dir.join("Cargo.toml").is_file());
    assert!(dir.join("messages").join("en.ftl").is_file());
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
  }

  /// `text` without the lines that start with `//!` or `// guide:`.
  fn without_header_and_markers(text: &str) -> String {
    text
      .lines()
      .filter(|l| {
        !l.starts_with("//!") && !l.trim_start().starts_with("// guide:")
      })
      .collect::<Vec<_>>()
      .join("\n")
  }

  /// Chapter 1 of the guide shows the program that `dovetail new garden`
  /// makes. Its copy in the guide's example must stay the same.
  #[test]
  fn the_guide_shows_the_program_that_new_makes() {
    let made = files("garden", &Source::Git { tag: "v0.1.0".into() });
    let chapter = std::fs::read_to_string(
      Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/guide/src/bin/chapter-01.rs"),
    )
    .unwrap();
    let made = without_header_and_markers(file(&made, "src/main.rs"));
    let chapter = without_header_and_markers(&chapter);
    assert_eq!(made.trim(), chapter.trim());
  }

  #[test]
  fn a_path_must_be_a_copy_of_dovetail() {
    let here = std::env::temp_dir()
      .join(format!("dovetail-new-path-{}", std::process::id()));
    std::fs::create_dir_all(&here).unwrap();
    let error = run("my-app", Some(&here.join("not-dovetail"))).unwrap_err();
    assert!(
      error.contains("is not a copy of the Dovetail repository"),
      "{error}"
    );
    let _ = std::fs::remove_dir_all(&here);
  }
}
