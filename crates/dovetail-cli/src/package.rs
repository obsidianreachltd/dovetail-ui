//! `dovetail build --package` (M27, D0035): builds the application in
//! release mode and packages it for the system this runs on, with
//! `dovetail-package`.

use std::path::{Path, PathBuf};
use std::process::Command;

use dovetail::package::{self as pkg, Identity};

use crate::cargo;

/// What `--package` was given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Options {
  /// One Rust target to build for, instead of this system's.
  pub(crate) target: Option<String>,
  /// Leave the macOS bundle unsigned.
  pub(crate) no_sign: bool,
}

fn size(path: &Path) -> String {
  let bytes = if path.is_dir() {
    fn total(p: &Path) -> u64 {
      std::fs::read_dir(p)
        .map(|d| {
          d.flatten()
            .map(|e| {
              let p = e.path();
              if p.is_dir() {
                total(&p)
              } else {
                e.metadata().map_or(0, |m| m.len())
              }
            })
            .sum()
        })
        .unwrap_or(0)
    }
    total(path)
  } else {
    std::fs::metadata(path).map_or(0, |m| m.len())
  };
  if bytes >= 1024 * 1024 {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
  } else {
    format!("{} KB", bytes.div_ceil(1024))
  }
}

/// Builds `root`'s program in release mode, for `target` or this system,
/// and gives its path.
fn build(
  root: &Path,
  target: Option<&str>,
) -> Result<PathBuf, String> {
  match cargo::build_for(root, true, target)? {
    cargo::Built::Program(p) => Ok(p),
    cargo::Built::Failed => {
      Err("the build failed; the errors are above".into())
    },
  }
}

/// The Rust targets installed with `rustup`.
fn installed_targets() -> Vec<String> {
  Command::new("rustup")
    .args(["target", "list", "--installed"])
    .output()
    .map(|o| {
      String::from_utf8_lossy(&o.stdout)
        .lines()
        .map(|l| l.trim().to_owned())
        .collect()
    })
    .unwrap_or_default()
}

/// The program for macOS: for both processors, joined with `lipo`, when
/// both Rust targets are installed and no target was asked for.
fn mac_program(
  root: &Path,
  options: &Options,
  out: &Path,
  notes: &mut Vec<String>,
) -> Result<Vec<u8>, String> {
  const BOTH: [&str; 2] = [
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
  ];
  let installed = installed_targets();
  if options.target.is_none()
    && BOTH
      .iter()
      .all(|t| installed.iter().any(|i| i == t))
  {
    let mut parts = Vec::new();
    for t in BOTH {
      parts.push(build(root, Some(t))?);
    }
    let joined = out.join("universal-program");
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    pkg::run_tool(
      Command::new("lipo")
        .arg("-create")
        .arg("-output")
        .arg(&joined)
        .args(&parts),
    )
    .map_err(|e| e.to_string())?;
    notes.push("The program runs on Apple silicon and Intel Macs.".into());
    return std::fs::read(&joined).map_err(|e| e.to_string());
  }
  let program = build(root, options.target.as_deref())?;
  notes.push(
    "The program runs on this Mac's processor only. Install both Rust targets \
     (rustup target add aarch64-apple-darwin x86_64-apple-darwin) for both."
      .into(),
  );
  std::fs::read(&program).map_err(|e| e.to_string())
}

/// The installer program: beside this command when it was installed with
/// it, or built for size from this command's own source.
fn installer_stub() -> Result<Vec<u8>, String> {
  let name = format!("dovetail-installer{}", std::env::consts::EXE_SUFFIX);
  // Beside an installed `dovetail`, not one run from a build folder, whose
  // installer may be an unoptimised build.
  if let Some(beside) = std::env::current_exe()
    .ok()
    .filter(|me| {
      !me
        .ancestors()
        .any(|a| a.file_name().is_some_and(|n| n == "target"))
    })
    .and_then(|me| me.parent().map(|d| d.join(&name)))
    .filter(|p| p.is_file())
  {
    return std::fs::read(&beside)
      .map_err(|e| format!("{}: {e}", beside.display()));
  }
  // A released command has its installer beside it, and no source to
  // build one from (M31).
  if crate::release::tag().is_some() {
    return Err(format!(
      "`{name}` is missing from beside this `dovetail`. Install `dovetail` again with the install line from the README, or run `dovetail update`"
    ));
  }
  let source = Path::new(env!("CARGO_MANIFEST_DIR"));
  println!("Building the installer from {}", source.display());
  let out =
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
      .args([
        "build",
        "--release",
        "--bin",
        "dovetail-installer",
        "--message-format=json",
      ])
      .arg("--manifest-path")
      .arg(source.join("Cargo.toml"))
      // Built for size, in a folder of its own so the usual release build
      // is left as it was: about 4 MB instead of 19.
      .arg("--target-dir")
      .arg(source.join("../../target/dovetail/installer"))
      .args([
        "--config",
        "profile.release.lto=\"fat\"",
        "--config",
        "profile.release.opt-level=\"z\"",
        "--config",
        "profile.release.strip=true",
        "--config",
        "profile.release.codegen-units=1",
        "--config",
        "profile.release.panic=\"abort\"",
      ])
      .output()
      .map_err(|e| format!("cannot start cargo: {e}"))?;
  if !out.status.success() {
    return Err(format!(
      "the installer could not be built:\n{}",
      String::from_utf8_lossy(&out.stderr)
    ));
  }
  let path = String::from_utf8_lossy(&out.stdout)
    .lines()
    .rev()
    .find_map(cargo::executable)
    .ok_or("the installer was built, but cargo did not say where")?;
  std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
}

/// `dovetail build --package`.
pub(crate) fn run(options: &Options) -> Result<(), String> {
  let root = cargo::project_root()?;
  let identity: Identity =
    Identity::read(&root, None).map_err(|e| e.to_string())?;
  println!(
    "Packaging {} {} ({})",
    identity.name, identity.version, identity.id
  );
  let program = build(&root, options.target.as_deref())?;
  // Beside the build: target/<profile>/../dovetail/package.
  let target_dir = program
    .ancestors()
    .find(|p| p.file_name().is_some_and(|n| n == "target"))
    .map_or_else(|| root.join("target"), Path::to_path_buf);
  let out = target_dir.join("dovetail").join("package");
  let _ = std::fs::remove_dir_all(&out);
  std::fs::create_dir_all(&out)
    .map_err(|e| format!("{}: {e}", out.display()))?;
  let packaged = if cfg!(windows) {
    pkg::package_windows(&identity, &program, &installer_stub()?, &out)
      .map_err(|e| e.to_string())?
  } else if cfg!(target_os = "macos") {
    let mut notes = Vec::new();
    let bytes = mac_program(&root, options, &out, &mut notes)?;
    let mut p = pkg::package_macos(
      &identity,
      &bytes,
      &out,
      if options.no_sign {
        pkg::Signing::Unsigned
      } else {
        pkg::Signing::Sign
      },
    )
    .map_err(|e| e.to_string())?;
    p.notes.splice(0..0, notes);
    p
  } else {
    let bytes = std::fs::read(&program).map_err(|e| e.to_string())?;
    pkg::package_linux(&identity, &bytes, &out).map_err(|e| e.to_string())?
  };
  for (i, f) in packaged.files.iter().enumerate() {
    let what = if i == 0 { "Package" } else { "Also" };
    println!("{what}: {} ({})", f.display(), size(f));
  }
  for n in &packaged.notes {
    println!("Note: {n}");
  }
  Ok(())
}
