//! The `dovetail` command: create, run and build Dovetail UI applications.
//!
//! - `dovetail new <name>` creates a small working project.
//! - `dovetail dev` builds and runs the project, and rebuilds and restarts it
//!   whenever a source file is saved.
//! - `dovetail build [--release]` builds the project and prints where the
//!   program is.
//! - `dovetail build --package` builds it in release mode and packages it
//!   for installing on this system (M27): an installer on Windows, a disk
//!   image on macOS, and a `.tar.gz` (and an AppImage) on Linux.
//! - `dovetail update` installs the latest release over this command (M31).

mod cargo;
mod dev;
mod new;
mod package;
mod release;
mod update;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
Usage: dovetail <command>

Commands:
  new <name>          Create a new application in the folder <name>
                      --path <dovetail>  use the framework from that copy
                                         of the Dovetail repository
  new .               Create it in this empty folder, named after the folder
  dev                 Run the application, and rebuild and restart it on save
  build [--release]   Build the application
  build --package     Build it in release mode and package it for installing:
                      --target <rust-target>  build for that target only
                      --no-sign               leave a macOS bundle unsigned
                                              (macOS refuses its notifications)
  update [<version>]  Install the latest release of dovetail, or that one
                      --check  only say whether there is a newer one
  --version           Show the version, and the release it came from
  --help              Show this help, or after a command, that command's

Run `dev` and `build` inside a project folder (one with a Cargo.toml).
Packaging reads [package.metadata.dovetail] in its Cargo.toml: the name, id,
publisher, icon and file types (see the dovetail-package crate).";

/// A command that has help of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Topic {
  New,
  Dev,
  Build,
  Update,
}

impl Topic {
  /// The command called `name`.
  fn of(name: &str) -> Option<Self> {
    match name {
      "new" => Some(Self::New),
      "dev" => Some(Self::Dev),
      "build" => Some(Self::Build),
      "update" => Some(Self::Update),
      _ => None,
    }
  }

  /// Its help.
  fn help(self) -> &'static str {
    match self {
      Self::New => NEW_HELP,
      Self::Dev => DEV_HELP,
      Self::Build => BUILD_HELP,
      Self::Update => UPDATE_HELP,
    }
  }
}

const NEW_HELP: &str = "\
Create a new application.

Usage: dovetail new <name> [--path <dovetail>]
       dovetail new .      [--path <dovetail>]

Arguments:
  <name>             The application's name, and the new folder to make it in.
                     It starts with a letter, and may have letters, digits,
                     `-` and `_`.
  .                  Make it in this empty folder, named after the folder

Options:
  --path <dovetail>  Use the framework from that copy of the Dovetail
                     repository
  -h, --help         Show this help";

const DEV_HELP: &str = "\
Run the application, and rebuild and restart it whenever a file is saved.

Usage: dovetail dev

Run it inside a project folder (one with a Cargo.toml). It watches src,
assets, messages and Cargo.toml.

Options:
  -h, --help  Show this help";

const BUILD_HELP: &str = "\
Build the application, or package it for installing.

Usage: dovetail build [--release]
       dovetail build --package [--target <rust-target>] [--no-sign]

Run it inside a project folder (one with a Cargo.toml).

Options:
  -r, --release           Build in release mode: slower to build, faster to
                          run
  --package               Build in release mode and package it for installing
                          on this system
  --target <rust-target>  With --package, build for that target only
  --no-sign               With --package, leave a macOS bundle unsigned (macOS
                          refuses its notifications)
  -h, --help              Show this help

Packaging reads [package.metadata.dovetail] in Cargo.toml: the name, id,
publisher, icon and file types.";

const UPDATE_HELP: &str = "\
Install the latest release of dovetail over this one.

Usage: dovetail update [<version>] [--check]

Arguments:
  <version>   The release to install, such as 0.2.0, instead of the latest

Options:
  --check     Only say whether there is a newer release, and install nothing
  -h, --help  Show this help";

/// What the user asked for.
#[derive(Debug, PartialEq, Eq)]
enum Command {
  New {
    name: String,
    path: Option<PathBuf>,
  },
  Dev,
  Build {
    release: bool,
  },
  Package(package::Options),
  Update(update::Options),
  Version,
  /// Help for one command, or for `dovetail` itself.
  Help(Option<Topic>),
}

/// Turns the arguments (without the program name) into a command.
fn parse(args: &[String]) -> Result<Command, String> {
  let words: Vec<&str> = args.iter().map(String::as_str).collect();
  match words.as_slice() {
    [] | ["--help" | "-h" | "help"] => Ok(Command::Help(None)),
    ["--help" | "-h" | "help", name] => match Topic::of(name) {
      Some(topic) => Ok(Command::Help(Some(topic))),
      None => Err(format!("`{name}` is not a dovetail command")),
    },
    // Wherever it comes, help is all that the command does.
    [name, rest @ ..]
      if Topic::of(name).is_some()
        && rest.iter().any(|w| ["--help", "-h"].contains(w)) =>
    {
      Ok(Command::Help(Topic::of(name)))
    },
    ["--version" | "-V"] => Ok(Command::Version),
    ["new", name] if !name.starts_with('-') => Ok(Command::New {
      name: (*name).to_owned(),
      path: None,
    }),
    ["new", name, "--path", path] | ["new", "--path", path, name]
      if !name.starts_with('-') && !path.starts_with('-') =>
    {
      Ok(Command::New {
        name: (*name).to_owned(),
        path: Some(PathBuf::from(path)),
      })
    },
    ["new", .., "--path"] => Err(
      "`--path` needs a copy of the Dovetail repository, for example `--path ../dovetail-ui`"
        .to_owned(),
    ),
    ["new"] => {
      Err("`new` needs a name, for example `dovetail new my-app`".to_owned())
    },
    ["dev"] => Ok(Command::Dev),
    ["update", rest @ ..] => {
      let mut options = update::Options::default();
      for word in rest {
        match *word {
          "--check" => options.check = true,
          version
            if !version.starts_with('-') && options.version.is_none() =>
          {
            options.version = Some(version.to_owned())
          },
          other => return Err(format!("`update` does not take `{other}`")),
        }
      }
      Ok(Command::Update(options))
    },
    ["build"] => Ok(Command::Build { release: false }),
    ["build", "--release" | "-r"] => Ok(Command::Build { release: true }),
    ["build", "--package", rest @ ..] => {
      let mut options = package::Options::default();
      let mut rest = rest.iter();
      while let Some(word) = rest.next() {
        match *word {
          "--target" => match rest.next() {
            Some(t) if !t.starts_with('-') => {
              options.target = Some((*t).to_owned())
            },
            _ => {
              return Err(
                "`--target` needs a Rust target, such as x86_64-apple-darwin"
                  .into(),
              );
            },
          },
          "--no-sign" => options.no_sign = true,
          "--release" | "-r" => {},
          other => {
            return Err(format!("`build --package` does not take `{other}`"));
          },
        }
      }
      Ok(Command::Package(options))
    },
    [command, rest @ ..] if ["new", "dev", "build"].contains(command) => {
      Err(format!("`{command}` does not take `{}`", rest.join(" ")))
    },
    [other, ..] => Err(format!("`{other}` is not a dovetail command")),
  }
}

fn main() -> ExitCode {
  let args: Vec<String> = std::env::args().skip(1).collect();
  let command = match parse(&args) {
    Ok(command) => command,
    Err(message) => {
      eprintln!("dovetail: {message}\n\n{USAGE}");
      return ExitCode::FAILURE;
    },
  };
  let result = match command {
    Command::Help(topic) => {
      println!("{}", topic.map_or(USAGE, Topic::help));
      Ok(())
    },
    Command::Version => {
      println!("{}", release::version_text());
      Ok(())
    },
    Command::New { name, path } => new::run(&name, path.as_deref()),
    Command::Update(options) => update::run(&options),
    Command::Build { release } => cargo::build_command(release),
    Command::Package(options) => package::run(&options),
    Command::Dev => dev::run(),
  };
  match result {
    Ok(()) => ExitCode::SUCCESS,
    Err(message) => {
      eprintln!("dovetail: {message}");
      ExitCode::FAILURE
    },
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
  }

  #[test]
  fn commands_are_recognised() {
    assert_eq!(parse(&args(&[])), Ok(Command::Help(None)));
    assert_eq!(parse(&args(&["--version"])), Ok(Command::Version));
    assert_eq!(
      parse(&args(&["new", "my-app"])),
      Ok(Command::New { name: "my-app".into(), path: None })
    );
    for words in [
      [
        "new",
        "my-app",
        "--path",
        "../dovetail-ui",
      ],
      [
        "new",
        "--path",
        "../dovetail-ui",
        "my-app",
      ],
    ] {
      assert_eq!(
        parse(&args(&words)),
        Ok(Command::New {
          name: "my-app".into(),
          path: Some("../dovetail-ui".into())
        })
      );
    }
    assert_eq!(
      parse(&args(&["update"])),
      Ok(Command::Update(update::Options::default()))
    );
    assert_eq!(
      parse(&args(&["update", "0.2.0", "--check"])),
      Ok(Command::Update(update::Options {
        check: true,
        version: Some("0.2.0".into())
      }))
    );
    assert_eq!(parse(&args(&["dev"])), Ok(Command::Dev));
    assert_eq!(
      parse(&args(&["build"])),
      Ok(Command::Build { release: false })
    );
    assert_eq!(
      parse(&args(&["build", "--release"])),
      Ok(Command::Build { release: true })
    );
    assert_eq!(
      parse(&args(&[
        "build",
        "--package",
        "--target",
        "x86_64-apple-darwin",
        "--no-sign"
      ])),
      Ok(Command::Package(package::Options {
        target: Some("x86_64-apple-darwin".into()),
        no_sign: true,
      }))
    );
  }

  #[test]
  fn every_command_has_help() {
    for words in [["--help"], ["-h"], ["help"]] {
      assert_eq!(parse(&args(&words)), Ok(Command::Help(None)));
    }
    for (name, topic) in [
      ("new", Topic::New),
      ("dev", Topic::Dev),
      ("build", Topic::Build),
      ("update", Topic::Update),
    ] {
      let help = Ok(Command::Help(Some(topic)));
      assert_eq!(parse(&args(&[name, "--help"])), help);
      assert_eq!(parse(&args(&[name, "-h"])), help);
      assert_eq!(parse(&args(&["help", name])), help);
      let usage = format!("Usage: dovetail {name}");
      assert!(topic.help().contains(&usage), "{name}");
      assert!(USAGE.contains(&format!("\n  {name} ")), "{name}");
    }
    // After other words, it still only shows help.
    for words in [
      vec!["new", "my-app", "--help"],
      vec![
        "new",
        "my-app",
        "--path",
        "../dovetail-ui",
        "-h",
      ],
      vec![
        "build",
        "--package",
        "--target",
        "--help",
      ],
      vec!["update", "--check", "--help"],
    ] {
      assert!(
        matches!(parse(&args(&words)), Ok(Command::Help(Some(_)))),
        "{words:?}"
      );
    }
    assert!(
      parse(&args(&["run", "--help"]))
        .unwrap_err()
        .contains("not a dovetail command")
    );
  }

  #[test]
  fn mistakes_get_clear_messages() {
    assert!(
      parse(&args(&["new"]))
        .unwrap_err()
        .contains("needs a name")
    );
    assert!(
      parse(&args(&["build", "--fast"]))
        .unwrap_err()
        .contains("does not take `--fast`")
    );
    assert!(
      parse(&args(&["run"]))
        .unwrap_err()
        .contains("not a dovetail command")
    );
    assert!(parse(&args(&["new", "--release"])).is_err());
    assert!(
      parse(&args(&["new", "my-app", "--path"]))
        .unwrap_err()
        .contains("needs a copy of the Dovetail repository")
    );
    assert!(
      parse(&args(&["update", "0.2.0", "0.3.0"]))
        .unwrap_err()
        .contains("does not take `0.3.0`")
    );
    assert!(
      parse(&args(&["build", "--package", "--target"]))
        .unwrap_err()
        .contains("needs a Rust target")
    );
    assert!(
      parse(&args(&["build", "--package", "--fast"]))
        .unwrap_err()
        .contains("does not take `--fast`")
    );
  }
}
