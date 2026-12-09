//! M05 "Done when" items 1 and 4: a new project builds with no changes, in
//! debug and release. M20 "Done when" item 6: its test passes. It compiles
//! a whole project, including wgpu, so it is ignored by default. M27: it
//! is packaged for installing with `build --package`.
//! `cargo test -p dovetail-cli --test new_project -- --ignored`.
//!
//! The project's target folder is shared between runs, in this workspace's
//! `target/new-project-test`, so only the first run is slow.

use std::path::{Path, PathBuf};
use std::process::Command;

fn dovetail(
  folder: &Path,
  args: &[&str],
) -> std::process::Output {
  Command::new(env!("CARGO_BIN_EXE_dovetail"))
    .current_dir(folder)
    .args(args)
    .env("CARGO_TARGET_DIR", shared_target())
    .output()
    .expect("run dovetail")
}

fn shared_target() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/new-project-test")
}

#[test]
#[ignore = "builds a whole project; slow the first time"]
fn a_new_project_builds_in_debug_and_release_with_no_changes() {
  let parent = std::env::temp_dir()
    .join(format!("dovetail-new-test-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&parent);
  std::fs::create_dir_all(&parent).unwrap();

  let created = dovetail(&parent, &["new", "sample-app"]);
  assert!(
    created.status.success(),
    "{}",
    String::from_utf8_lossy(&created.stderr)
  );
  let project = parent.join("sample-app");
  // It has instructions for coding agents, which point to a guide that is
  // there.
  let agents = std::fs::read_to_string(project.join("AGENTS.md")).unwrap();
  let guide = agents
    .lines()
    .find_map(|l| {
      l.strip_prefix(
        "- The guide explains each part of Dovetail, with a worked example: ",
      )
    })
    .unwrap_or_else(|| panic!("no guide in {agents}"));
  assert!(Path::new(guide).is_file(), "{guide} exists");

  for (args, profile) in [
    (&["build"][..], "debug"),
    (&["build", "--release"][..], "release"),
  ] {
    let built = dovetail(&project, args);
    let stdout = String::from_utf8_lossy(&built.stdout);
    assert!(
      built.status.success(),
      "{args:?} failed:\n{}",
      String::from_utf8_lossy(&built.stderr)
    );
    let program = stdout
      .lines()
      .find_map(|l| l.strip_prefix("Built "))
      .map(PathBuf::from)
      .unwrap_or_else(|| panic!("no `Built` line in {stdout:?}"));
    assert!(program.is_file(), "{} exists", program.display());
    assert!(
      program.to_string_lossy().contains(profile),
      "{} is a {profile} build",
      program.display()
    );
  }

  // The project's own tests pass: its click test (M20), and the one
  // `messages!()` makes for its message files (M22).
  let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
  let tested = Command::new(cargo)
    .current_dir(&project)
    .arg("test")
    .env("CARGO_TARGET_DIR", shared_target())
    .output()
    .expect("run cargo test");
  let out = String::from_utf8_lossy(&tested.stdout);
  assert!(
    tested.status.success()
      && out.contains("test result: ok. 2 passed")
      && out.contains("clicking_the_button_counts ... ok")
      && out.contains("messages_are_read_and_match_english ... ok"),
    "the new project's test:
{out}
{}",
    String::from_utf8_lossy(&tested.stderr)
  );

  // It packages for installing, with the identity `new` gave it (M27).
  let packaged = dovetail(&project, &["build", "--package", "--no-sign"]);
  let stdout = String::from_utf8_lossy(&packaged.stdout);
  assert!(
    packaged.status.success(),
    "build --package failed:
{stdout}
{}",
    String::from_utf8_lossy(&packaged.stderr)
  );
  let package = stdout
    .lines()
    .find_map(|l| l.strip_prefix("Package: "))
    .and_then(|l| l.rsplit_once(" (").map(|(p, _)| PathBuf::from(p)))
    .unwrap_or_else(|| panic!("no `Package` line in {stdout:?}"));
  assert!(package.exists(), "{} exists", package.display());
  assert!(
    package.to_string_lossy().contains("Sample App")
      || package.to_string_lossy().contains("sample-app"),
    "{}",
    package.display()
  );

  let again = dovetail(&parent, &["new", "sample-app"]);
  assert!(!again.status.success());
  assert!(String::from_utf8_lossy(&again.stderr).contains("already exists"));
  std::fs::remove_dir_all(&parent).unwrap();
}
