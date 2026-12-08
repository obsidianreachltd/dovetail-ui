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

  /// The lines in `[dependencies]` and `[dev-dependencies]` for the
  /// framework and its testing package, each with a comment.
  fn dependencies(&self) -> (String, String) {
    let (comment, ui, testing) = match self {
      Source::Clone(root) => (
        "It comes from\n# your copy of the Dovetail repository, by path.",
        format!(
          "{{ package = \"dovetail-ui\", path = {} }}",
          toml_path(&root.join("crates").join("dovetail-ui"))
        ),
        format!(
          "{{ path = {} }}",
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
          "{{ git = {}, tag = {} }}",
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
        toml_string(version),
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

/// The files of a new project called `name`.
pub(crate) fn files(
  name: &str,
  source: &Source,
) -> Vec<(&'static str, String)> {
  let (dependency, dev_dependency) = source.dependencies();
  let (guide_intro, guide) = source.guide();
  let cargo_toml = format!(
    r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[dependencies]
{dependency}

[dev-dependencies]
# Tests that run the window's components with no window, in `cargo test`.
{dev_dependency}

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
"#,
    // Names are letters, digits, `-` and `_` (`check_name`), so this is a
    // valid Rust string literal too.
    title = toml_string(name),
  );
  vec![
    ("Cargo.toml", cargo_toml),
    ("src/main.rs", main_rs),
    ("messages/en.ftl", MESSAGES.to_owned()),
    (".gitignore", "/target\n".to_owned()),
    ("icon.svg", dovetail::package::DEFAULT_ICON.to_owned()),
  ]
}

/// Makes the project `name`, with the framework from the copy of the
/// repository at `path` if one is given, or else from where this command
/// came from.
pub fn run(
  name: &str,
  path: Option<&Path>,
) -> Result<(), String> {
  check_name(name)?;
  let folder = Path::new(name);
  if folder.exists()
    && folder
      .read_dir()
      .map_err(|e| format!("cannot read `{name}`: {e}"))?
      .next()
      .is_some()
  {
    return Err(format!(
      "the folder `{name}` already exists and is not empty"
    ));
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
  for (file, contents) in files(name, &source) {
    let path = folder.join(file);
    if let Some(parent) = path.parent() {
      std::fs::create_dir_all(parent)
        .map_err(|e| format!("cannot create `{}`: {e}", parent.display()))?;
    }
    std::fs::write(&path, contents)
      .map_err(|e| format!("cannot write `{}`: {e}", path.display()))?;
  }
  println!("Created `{name}`. To run it:\n\n    cd {name}\n    dovetail dev\n");
  if !matches!(source, Source::Clone(_)) && which("cargo").is_none() {
    println!(
      "Dovetail needs Rust to build it. Install it from https://rustup.rs first.\n"
    );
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
    // A test comes with it, and what it needs: the testing package, next
    // to dovetail-ui.
    assert!(cargo.contains("\n[dev-dependencies]\n"), "{cargo}");
    assert!(main.contains("fn clicking_the_button_counts()"));
    // A path in this system's own form.
    let root = Path::new("src").join("dovetail");
    let native = super::files("my-app", &Source::Clone(root.clone()));
    let cargo = file(&native, "Cargo.toml");
    let testing = toml_path(&root.join("crates").join("dovetail-testing"));
    assert!(
      cargo.contains(&format!("dovetail-testing = {{ path = {testing} }}")),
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
        "\ndovetail-testing = {{ git = {repo}, tag = \"v0.1.0\" }}\n"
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
      cargo.contains("\ndovetail-testing = \"0.1.0\"\n"),
      "{cargo}"
    );
    assert!(!cargo.contains("git ="), "{cargo}");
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
