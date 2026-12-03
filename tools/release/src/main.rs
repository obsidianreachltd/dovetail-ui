//! Builds the `dovetail` command for a release and puts it in an archive
//! for downloading (M31, D0039). The release workflow runs it on each
//! system, and so can a developer:
//!
//! ```sh
//! cargo run -p release -- [--target <target>] [--out <folder>] [--quick]
//! ```
//!
//! - `--target`: the Rust target, or `universal-apple-darwin` for one
//!   macOS program for both processors, which is the default on macOS.
//!   Otherwise this system's own target.
//! - `--out`: where the archive goes, `target/dovetail/release` unless
//!   given.
//! - `--quick`: an ordinary release build, without the size settings, for
//!   checks in CI that do not publish.
//!
//! The archive is `dovetail-<version>-<target>.zip` on Windows and
//! `.tar.gz` elsewhere. It holds one folder of the same name, with
//! `dovetail`, `dovetail-installer`, the licences and a `README.txt`. It
//! is made with the system's `tar`, which on Windows also writes ZIP files.
//!
//! Set `DOVETAIL_RELEASE` to the tag, and `DOVETAIL_RELEASE_SOURCE`, for a
//! real release: the command reads them while it compiles. On macOS the
//! programs are signed ad hoc, or with `DOVETAIL_SIGN_IDENTITY` when it is
//! set. With `DOVETAIL_NOTARY_PROFILE` as well, a `notarytool` keychain
//! profile, they are notarised; `DOVETAIL_NOTARY_KEYCHAIN` names the
//! keychain that holds the profile, if it is not one that is searched.
//! `tools/release/mac-signing.sh` sets all three on the release's runner.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The programs in the archive, from `dovetail-cli`.
const PROGRAMS: [&str; 2] = ["dovetail", "dovetail-installer"];

/// The files from the repository's root that go in the archive.
const LICENCES: [&str; 3] = [
  "LICENSE-MIT",
  "LICENSE-APACHE",
  "NOTICE",
];

/// The macOS targets a universal program is made from.
const APPLE: [&str; 2] = [
  "aarch64-apple-darwin",
  "x86_64-apple-darwin",
];

#[derive(Debug, Default, PartialEq, Eq)]
struct Options {
  target: Option<String>,
  out: Option<PathBuf>,
  quick: bool,
}

fn parse(args: &[String]) -> Result<Options, String> {
  let mut options = Options::default();
  let mut args = args.iter();
  while let Some(arg) = args.next() {
    match arg.as_str() {
      "--target" => {
        options.target = Some(
          args
            .next()
            .ok_or("`--target` needs a Rust target")?
            .clone(),
        );
      },
      "--out" => {
        options.out = Some(
          args
            .next()
            .ok_or("`--out` needs a folder")?
            .into(),
        );
      },
      "--quick" => options.quick = true,
      other => return Err(format!("unknown option `{other}`")),
    }
  }
  Ok(options)
}

/// The repository's root.
fn root() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Runs `command`, and says what failed if it does.
fn run(command: &mut Command) -> Result<String, String> {
  let out = command
    .output()
    .map_err(|e| format!("cannot run {command:?}: {e}"))?;
  if !out.status.success() {
    return Err(format!(
      "{command:?} failed:\n{}{}",
      String::from_utf8_lossy(&out.stdout),
      String::from_utf8_lossy(&out.stderr)
    ));
  }
  Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// This system's Rust target, from `rustc -vV`.
fn host() -> Result<String, String> {
  let text = run(Command::new("rustc").arg("-vV"))?;
  text
    .lines()
    .find_map(|l| l.strip_prefix("host: "))
    .map(str::to_owned)
    .ok_or_else(|| "`rustc -vV` names no host".to_owned())
}

/// The target to release for: the one given, or this system's, or a
/// universal program on macOS.
fn target_for(
  given: Option<&str>,
  host: &str,
) -> String {
  match given {
    Some(target) => target.to_owned(),
    None if host.ends_with("apple-darwin") => "universal-apple-darwin".into(),
    None => host.to_owned(),
  }
}

/// The archive's name, without its extension, and its extension.
fn archive_name(
  version: &str,
  target: &str,
) -> (String, &'static str) {
  let ext = if target.contains("windows") {
    "zip"
  } else {
    "tar.gz"
  };
  (format!("dovetail-{version}-{target}"), ext)
}

/// The settings for a release build of `program`: small, and for the
/// installer as small as M27 builds it.
fn size_settings(program: &str) -> Vec<&'static str> {
  let mut settings = vec![
    "profile.release.lto=\"fat\"",
    "profile.release.codegen-units=1",
    "profile.release.strip=true",
  ];
  if program == "dovetail-installer" {
    settings.extend([
      "profile.release.opt-level=\"z\"",
      "profile.release.panic=\"abort\"",
    ]);
  }
  settings
}

/// Builds `program` for `target` (or this system), and gives its path.
fn build(
  program: &str,
  target: Option<&str>,
  quick: bool,
) -> Result<PathBuf, String> {
  let root = root();
  // Each program's size settings in a folder of their own, so the usual
  // builds are left as they were. The installer's is the folder M27's
  // `dovetail build --package` builds it in, with the same settings.
  let target_dir = match (quick, program) {
    (true, _) => root.join("target"),
    (false, "dovetail-installer") => root.join("target/dovetail/installer"),
    (false, _) => root.join("target/dovetail/release-build"),
  };
  let mut cargo = Command::new("cargo");
  cargo
    .current_dir(&root)
    .args([
      "build",
      "--release",
      "-p",
      "dovetail-cli",
      "--bin",
      program,
    ])
    .arg("--target-dir")
    .arg(&target_dir);
  if let Some(target) = target {
    cargo.args(["--target", target]);
  }
  if !quick {
    for setting in size_settings(program) {
      cargo.args(["--config", setting]);
    }
  }
  println!("Building {program} for {}", target.unwrap_or("this system"));
  let status = cargo
    .status()
    .map_err(|e| format!("cannot run cargo: {e}"))?;
  if !status.success() {
    return Err(format!("building {program} failed"));
  }
  let mut path = target_dir;
  if let Some(target) = target {
    path.push(target);
  }
  path.push("release");
  path.push(program_file(program, target.unwrap_or("")));
  Ok(path)
}

/// `program`'s file name on `target`.
fn program_file(
  program: &str,
  target: &str,
) -> String {
  let windows =
    target.contains("windows") || (target.is_empty() && cfg!(windows));
  if windows {
    format!("{program}.exe")
  } else {
    program.to_owned()
  }
}

/// Builds `program` for `target`, joining the two macOS programs into one
/// for `universal-apple-darwin`, and gives its path.
fn build_for(
  program: &str,
  target: &str,
  host: &str,
  quick: bool,
  work: &Path,
) -> Result<PathBuf, String> {
  if target == "universal-apple-darwin" {
    let parts = APPLE
      .iter()
      .map(|t| build(program, Some(t), quick))
      .collect::<Result<Vec<_>, _>>()?;
    let joined = work.join(program);
    run(
      Command::new("lipo")
        .arg("-create")
        .arg("-output")
        .arg(&joined)
        .args(&parts),
    )?;
    return Ok(joined);
  }
  // This system's own target is built without `--target`, so it shares
  // the cache of the usual builds.
  build(program, (target != host).then_some(target), quick)
}

/// Signs a macOS program: with `DOVETAIL_SIGN_IDENTITY` if it is set, or
/// ad hoc, which Apple Silicon needs to run it. Gives what was done.
fn sign_mac(program: &Path) -> Result<&'static str, String> {
  let identity = std::env::var("DOVETAIL_SIGN_IDENTITY")
    .ok()
    .filter(|i| !i.is_empty());
  let mut sign = Command::new("codesign");
  sign.args(["--force", "--options", "runtime"]);
  match &identity {
    Some(who) => sign.args(["--timestamp", "--sign", who]),
    None => sign.args(["--sign", "-"]),
  };
  run(sign.arg(program))?;
  run(
    Command::new("codesign")
      .args(["--verify", "--strict"])
      .arg(program),
  )?;
  Ok(match identity {
    Some(_) => "signed with the developer's identity",
    None => "signed ad hoc (DOVETAIL_SIGN_IDENTITY is not set)",
  })
}

/// What `notarytool submit --output-format json` says: the submission's
/// id and its status, such as `Accepted` or `Invalid`.
fn notary_result(json: &str) -> Option<(String, String)> {
  // A small reader for the two string fields, so the tool needs no JSON
  // library.
  let field = |name: &str| {
    let key = format!("\"{name}\"");
    let after = &json[json.find(&key)? + key.len()..];
    let after = after.trim_start().strip_prefix(':')?.trim_start();
    let value = after.strip_prefix('"')?;
    Some(value[..value.find('"')?].to_owned())
  };
  Some((field("id")?, field("status")?))
}

/// Notarises the signed macOS programs, when `DOVETAIL_SIGN_IDENTITY` and
/// `DOVETAIL_NOTARY_PROFILE` are set: sends them to Apple in a ZIP and
/// waits for the answer. A bare program cannot be stapled, so Gatekeeper
/// looks the ticket up online. Gives what was done.
fn notarise_mac(
  programs: &[PathBuf],
  work: &Path,
) -> Result<String, String> {
  let set = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
  let (Some(_), Some(profile)) = (
    set("DOVETAIL_SIGN_IDENTITY"),
    set("DOVETAIL_NOTARY_PROFILE"),
  ) else {
    return Ok(
      "not notarised (it needs DOVETAIL_SIGN_IDENTITY and DOVETAIL_NOTARY_PROFILE)".into(),
    );
  };
  let folder = work.join("notarise");
  let _ = std::fs::remove_dir_all(&folder);
  std::fs::create_dir_all(&folder)
    .map_err(|e| format!("{}: {e}", folder.display()))?;
  for program in programs {
    let file = program
      .file_name()
      .ok_or("a program has no name")?;
    std::fs::copy(program, folder.join(file))
      .map_err(|e| format!("{}: {e}", program.display()))?;
  }
  let zip = work.join("notarise.zip");
  let _ = std::fs::remove_file(&zip);
  run(
    Command::new("ditto")
      .args(["-c", "-k", "--keepParent"])
      .arg(&folder)
      .arg(&zip),
  )?;
  let mut submit = Command::new("xcrun");
  submit
    .args(["notarytool", "submit"])
    .arg(&zip)
    .args([
      "--keychain-profile",
      &profile,
      "--wait",
      "--output-format",
      "json",
    ]);
  // The release workflow keeps the profile in a keychain of its own.
  if let Some(keychain) = set("DOVETAIL_NOTARY_KEYCHAIN") {
    submit.args(["--keychain", &keychain]);
  }
  println!("Sending the programs to Apple to be notarised");
  let answer = run(&mut submit)?;
  let (id, status) = notary_result(&answer).ok_or_else(|| {
    format!("notarytool's answer is not understood:\n{answer}")
  })?;
  if status != "Accepted" {
    // Apple's log says what is wrong with each program.
    let mut log = Command::new("xcrun");
    log.args([
      "notarytool",
      "log",
      &id,
      "--keychain-profile",
      &profile,
    ]);
    if let Some(keychain) = set("DOVETAIL_NOTARY_KEYCHAIN") {
      log.args(["--keychain", &keychain]);
    }
    let log = run(&mut log).unwrap_or_else(|e| e);
    return Err(format!(
      "Apple did not notarise the programs ({status}, submission {id}):\n{log}"
    ));
  }
  Ok(format!("notarised (submission {id})"))
}

/// The `README.txt` in the archive.
fn readme(
  version: &str,
  target: &str,
) -> String {
  let install = if target.contains("windows") {
    "Put dovetail.exe and dovetail-installer.exe in a folder on your PATH,\r\n\
     or install with the one-line install in PowerShell instead:\r\n\r\n    \
     irm https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.ps1 | iex\r\n"
  } else {
    "Put dovetail and dovetail-installer in a folder on your PATH, or\n\
     install with the one-line install instead:\n\n    \
     curl -fsSL https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.sh | sh\n"
  };
  let newline = if target.contains("windows") {
    "\r\n"
  } else {
    "\n"
  };
  format!(
    "dovetail {version} for {target}{newline}\
     The command for Dovetail UI applications: new, dev, build and update.{newline}{newline}\
     {install}{newline}\
     Dovetail needs Rust, from https://rustup.rs. Then:{newline}{newline}    \
     dovetail new my-app{newline}    cd my-app{newline}    dovetail dev{newline}{newline}\
     The guide: https://github.com/obsidianreachltd/dovetail-ui/tree/v{version}/docs/guide{newline}\
     Licensed under MIT OR Apache-2.0: see LICENSE-MIT, LICENSE-APACHE and NOTICE.{newline}"
  )
}

/// Puts the archive's folder together in `work`, and makes the archive in
/// `out`. Gives its path.
fn make_archive(
  programs: &[PathBuf],
  version: &str,
  target: &str,
  work: &Path,
  out: &Path,
) -> Result<PathBuf, String> {
  let (name, ext) = archive_name(version, target);
  let folder = work.join(&name);
  let _ = std::fs::remove_dir_all(&folder);
  std::fs::create_dir_all(&folder)
    .map_err(|e| format!("{}: {e}", folder.display()))?;
  for program in programs {
    let file = program
      .file_name()
      .ok_or("a program has no name")?;
    std::fs::copy(program, folder.join(file))
      .map_err(|e| format!("{}: {e}", program.display()))?;
  }
  for licence in LICENCES {
    std::fs::copy(root().join(licence), folder.join(licence))
      .map_err(|e| format!("{licence}: {e}"))?;
  }
  std::fs::write(folder.join("README.txt"), readme(version, target))
    .map_err(|e| format!("README.txt: {e}"))?;
  std::fs::create_dir_all(out)
    .map_err(|e| format!("{}: {e}", out.display()))?;
  let archive = std::path::absolute(out.join(format!("{name}.{ext}")))
    .map_err(|e| format!("{}: {e}", out.display()))?;
  let _ = std::fs::remove_file(&archive);
  let mut tar = Command::new("tar");
  tar.current_dir(work);
  if ext == "zip" {
    // Windows' `tar` is bsdtar, which writes ZIP files too.
    tar.args(["--format", "zip", "-cf"]);
  } else {
    tar.arg("-czf");
  }
  run(tar.arg(&archive).arg(&name))?;
  Ok(archive)
}

/// The names in `archive`, as `tar` lists them.
fn list(archive: &Path) -> Result<Vec<String>, String> {
  Ok(
    run(Command::new("tar").arg("-tf").arg(archive))?
      .lines()
      .map(|l| l.trim_end_matches('/').to_owned())
      .filter(|l| !l.is_empty())
      .collect(),
  )
}

fn size(path: &Path) -> String {
  let bytes = std::fs::metadata(path)
    .map(|m| m.len())
    .unwrap_or(0);
  #[expect(clippy::cast_precision_loss, reason = "only shown")]
  let mb = bytes as f64 / 1_048_576.0;
  format!("{mb:.1} MB")
}

fn release(options: &Options) -> Result<PathBuf, String> {
  let version = env!("CARGO_PKG_VERSION");
  let host = host()?;
  let target = target_for(options.target.as_deref(), &host);
  let work = root()
    .join("target/dovetail/release-work")
    .join(&target);
  std::fs::create_dir_all(&work)
    .map_err(|e| format!("{}: {e}", work.display()))?;
  match std::env::var("DOVETAIL_RELEASE") {
    Ok(tag) if !tag.is_empty() => println!("Releasing {tag}"),
    _ => println!(
      "DOVETAIL_RELEASE is not set, so this is a build from source, not a release"
    ),
  }
  let mut programs = Vec::new();
  for program in PROGRAMS {
    let built = build_for(program, &target, &host, options.quick, &work)?;
    if target.ends_with("apple-darwin") {
      println!("{program}: {}", sign_mac(&built)?);
    }
    println!("{program}: {}", size(&built));
    programs.push(built);
  }
  if target.ends_with("apple-darwin") {
    println!("{}", notarise_mac(&programs, &work)?);
  }
  let out = options
    .out
    .clone()
    .unwrap_or_else(|| root().join("target/dovetail/release"));
  let archive = make_archive(&programs, version, &target, &work, &out)?;
  // Read back, so a broken archive is never published.
  let names = list(&archive)?;
  let (folder, _) = archive_name(version, &target);
  for file in PROGRAMS
    .iter()
    .map(|p| program_file(p, &target))
    .chain(LICENCES.iter().map(|l| (*l).to_owned()))
    .chain(["README.txt".to_owned()])
  {
    let want = format!("{folder}/{file}");
    if !names.contains(&want) {
      return Err(format!("{} has no {want}", archive.display()));
    }
  }
  Ok(archive)
}

fn main() -> ExitCode {
  let args: Vec<String> = std::env::args().skip(1).collect();
  let options = match parse(&args) {
    Ok(options) => options,
    Err(message) => {
      eprintln!(
        "release: {message}\nUsage: cargo run -p release -- [--target <target>] [--out <folder>] [--quick]"
      );
      return ExitCode::FAILURE;
    },
  };
  match release(&options) {
    Ok(archive) => {
      println!("Made {} ({})", archive.display(), size(&archive));
      ExitCode::SUCCESS
    },
    Err(message) => {
      eprintln!("release: {message}");
      ExitCode::FAILURE
    },
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn options_are_read() {
    let args = |w: &[&str]| {
      w.iter()
        .map(|s| (*s).to_owned())
        .collect::<Vec<_>>()
    };
    assert_eq!(parse(&args(&[])), Ok(Options::default()));
    assert_eq!(
      parse(&args(&[
        "--target",
        "aarch64-pc-windows-msvc",
        "--out",
        "dist",
        "--quick"
      ])),
      Ok(Options {
        target: Some("aarch64-pc-windows-msvc".into()),
        out: Some("dist".into()),
        quick: true,
      })
    );
    assert!(parse(&args(&["--target"])).is_err());
    assert!(parse(&args(&["--fast"])).is_err());
  }

  #[test]
  fn macos_is_one_program_for_both_processors_unless_asked() {
    assert_eq!(
      target_for(None, "aarch64-apple-darwin"),
      "universal-apple-darwin"
    );
    assert_eq!(
      target_for(Some("x86_64-apple-darwin"), "aarch64-apple-darwin"),
      "x86_64-apple-darwin"
    );
    assert_eq!(
      target_for(None, "x86_64-unknown-linux-gnu"),
      "x86_64-unknown-linux-gnu"
    );
  }

  #[test]
  fn archives_are_named_for_their_version_and_target() {
    assert_eq!(
      archive_name("0.1.0", "x86_64-pc-windows-msvc"),
      ("dovetail-0.1.0-x86_64-pc-windows-msvc".into(), "zip")
    );
    assert_eq!(
      archive_name("0.1.0", "universal-apple-darwin"),
      ("dovetail-0.1.0-universal-apple-darwin".into(), "tar.gz")
    );
    assert_eq!(
      program_file("dovetail", "aarch64-pc-windows-msvc"),
      "dovetail.exe"
    );
    assert_eq!(
      program_file("dovetail", "aarch64-unknown-linux-gnu"),
      "dovetail"
    );
  }

  #[test]
  fn only_the_installer_is_built_for_size_above_speed() {
    assert!(
      !size_settings("dovetail")
        .iter()
        .any(|s| s.contains("opt-level"))
    );
    assert!(
      size_settings("dovetail-installer")
        .contains(&"profile.release.opt-level=\"z\"")
    );
  }

  #[test]
  fn the_readme_says_how_to_start() {
    let text = readme("0.1.0", "x86_64-unknown-linux-gnu");
    assert!(text.contains("install.sh | sh"));
    assert!(text.contains("dovetail new my-app"));
    assert!(text.contains("/tree/v0.1.0/docs/guide"));
    assert!(
      readme("0.1.0", "x86_64-pc-windows-msvc").contains("install.ps1 | iex")
    );
  }

  #[test]
  fn notarytool_answers_are_read() {
    let answer = r#"{"message": "Processing complete", "id": "2efe2717-52ef-43a5-96dc-0797e4ca1041", "status" : "Accepted"}"#;
    assert_eq!(
      notary_result(answer),
      Some((
        "2efe2717-52ef-43a5-96dc-0797e4ca1041".into(),
        "Accepted".into()
      ))
    );
    assert_eq!(
      notary_result(r#"{"id":"1","status":"Invalid"}"#),
      Some(("1".into(), "Invalid".into()))
    );
    assert_eq!(notary_result("Error: no profile"), None);
  }

  #[test]
  fn without_a_profile_nothing_is_notarised() {
    if std::env::var_os("DOVETAIL_NOTARY_PROFILE").is_none() {
      let said = notarise_mac(&[], Path::new("unused")).unwrap();
      assert!(said.starts_with("not notarised"), "{said}");
    }
  }

  /// An archive of stand-in programs, made and read back with the system's
  /// `tar`, in this system's format.
  #[test]
  fn an_archive_holds_one_folder_with_everything() {
    let target = if cfg!(windows) {
      "x86_64-pc-windows-msvc"
    } else {
      "x86_64-unknown-linux-gnu"
    };
    let work = std::env::temp_dir()
      .join(format!("dovetail-release-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).unwrap();
    let programs: Vec<PathBuf> = PROGRAMS
      .iter()
      .map(|p| {
        let path = work.join(program_file(p, target));
        std::fs::write(&path, p.as_bytes()).unwrap();
        path
      })
      .collect();
    let built = work.join("built");
    std::fs::create_dir_all(&built).unwrap();
    let moved: Vec<PathBuf> = programs
      .iter()
      .map(|p| {
        let to = built.join(p.file_name().unwrap());
        std::fs::rename(p, &to).unwrap();
        to
      })
      .collect();
    let archive =
      make_archive(&moved, "0.1.0", target, &work, &work.join("out")).unwrap();
    let names = list(&archive).unwrap();
    let folder = format!("dovetail-0.1.0-{target}");
    for file in [
      program_file("dovetail", target),
      program_file("dovetail-installer", target),
      "LICENSE-MIT".into(),
      "LICENSE-APACHE".into(),
      "NOTICE".into(),
      "README.txt".into(),
    ] {
      assert!(names.contains(&format!("{folder}/{file}")), "{names:?}");
    }
    assert!(names.iter().all(|n| n.starts_with(&folder)), "{names:?}");
    let _ = std::fs::remove_dir_all(&work);
  }
}
