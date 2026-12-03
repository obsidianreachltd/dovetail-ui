//! `dovetail new <name>`: creates a small working project.

use std::path::{Path, PathBuf};

/// Where the `dovetail-ui` crate is, relative to this crate. New projects
/// depend on it by path until the crates are published (R01, the first release).
fn dovetail_ui_path() -> PathBuf {
  let here = Path::new(env!("CARGO_MANIFEST_DIR"));
  let path = here.join("..").join("dovetail-ui");
  let path = path.canonicalize().unwrap_or(path);
  // On Windows, `canonicalize` gives a `\\?\C:\...` path; Cargo wants the
  // ordinary form.
  match path
    .to_str()
    .and_then(|p| p.strip_prefix(r"\\?\"))
  {
    Some(plain) => PathBuf::from(plain),
    None => path,
  }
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

/// The guide's contents, in the copy of the repository that `dovetail_ui`
/// is in: `docs/guide/README.md`, two folders above it.
fn guide_path(dovetail_ui: &Path) -> PathBuf {
  let root = dovetail_ui
    .parent()
    .and_then(Path::parent)
    .unwrap_or(dovetail_ui);
  root.join("docs").join("guide").join("README.md")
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
  dovetail_ui: &Path,
) -> Vec<(&'static str, String)> {
  let cargo_toml = format!(
    r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[dependencies]
# The Dovetail UI framework, used in code as `dovetail`. It comes from the
# Dovetail source by path until the crates are published.
dovetail = {{ package = "dovetail-ui", path = {path} }}

[dev-dependencies]
# Tests that run the window's components with no window, in `cargo test`.
dovetail-testing = {{ path = {testing} }}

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
    path = toml_string(&dovetail_ui.display().to_string()),
    testing = toml_string(
      &dovetail_ui
        .with_file_name("dovetail-testing")
        .display()
        .to_string()
    ),
  );
  let main_rs = format!(
    r#"//! Made with Dovetail UI. The guide, in your copy of Dovetail, explains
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
    guide = guide_path(dovetail_ui).display(),
  );
  vec![
    ("Cargo.toml", cargo_toml),
    ("src/main.rs", main_rs),
    ("messages/en.ftl", MESSAGES.to_owned()),
    (".gitignore", "/target\n".to_owned()),
    ("icon.svg", dovetail::package::DEFAULT_ICON.to_owned()),
  ]
}

pub fn run(name: &str) -> Result<(), String> {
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
  let dovetail_ui = dovetail_ui_path();
  if !dovetail_ui.join("Cargo.toml").exists() {
    return Err(format!(
      "cannot find the Dovetail source at `{}`; this `dovetail` was built from somewhere that has moved",
      dovetail_ui.display()
    ));
  }
  for (file, contents) in files(name, &dovetail_ui) {
    let path = folder.join(file);
    if let Some(parent) = path.parent() {
      std::fs::create_dir_all(parent)
        .map_err(|e| format!("cannot create `{}`: {e}", parent.display()))?;
    }
    std::fs::write(&path, contents)
      .map_err(|e| format!("cannot write `{}`: {e}", path.display()))?;
  }
  println!("Created `{name}`. To run it:\n\n    cd {name}\n    dovetail dev\n");
  Ok(())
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

  #[test]
  fn the_program_points_to_the_guide() {
    let ui = Path::new("src")
      .join("dovetail")
      .join("crates")
      .join("dovetail-ui");
    let files = files("my-app", &ui);
    let main = &files
      .iter()
      .find(|(f, _)| *f == "src/main.rs")
      .unwrap()
      .1;
    let guide = Path::new("src")
      .join("dovetail")
      .join("docs")
      .join("guide")
      .join("README.md");
    assert!(
      main.contains(&format!(
        "//! {}
",
        guide.display()
      )),
      "{main}"
    );
    // The guide is where the path says, in this repository.
    assert!(guide_path(&dovetail_ui_path()).exists());
  }

  #[test]
  fn the_project_depends_on_dovetail_by_path_and_stands_alone() {
    let files =
      files("my-app", Path::new(r"C:\src\dovetail\crates\dovetail-ui"));
    let cargo = &files
      .iter()
      .find(|(f, _)| *f == "Cargo.toml")
      .unwrap()
      .1;
    assert!(cargo.contains(r#"name = "my-app""#));
    assert!(
      cargo.contains(r#"path = "C:\\src\\dovetail\\crates\\dovetail-ui""#),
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
    let main = &files
      .iter()
      .find(|(f, _)| *f == "src/main.rs")
      .unwrap()
      .1;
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
    // A path in this system's own form, as `dovetail new` is given: a
    // Windows path is one file name on Linux and macOS.
    let crates = Path::new("src").join("dovetail").join("crates");
    let native = super::files("my-app", &crates.join("dovetail-ui"));
    let cargo = &native
      .iter()
      .find(|(f, _)| *f == "Cargo.toml")
      .unwrap()
      .1;
    let testing = toml_string(
      &crates
        .join("dovetail-testing")
        .display()
        .to_string(),
    );
    assert!(
      cargo.contains(&format!("dovetail-testing = {{ path = {testing} }}")),
      "{cargo}"
    );
  }
}
