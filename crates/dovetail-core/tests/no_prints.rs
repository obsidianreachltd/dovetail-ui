//! M29: the framework's packages write what they have to say to the log
//! (D0045), not straight to `stdout` or `stderr`, so an installed
//! application keeps it in its log's file.
//!
//! The command-line tool prints to its user, and the testing package to
//! the test's output, so both are left out. So are the log's own sinks,
//! and test modules.

use std::path::{Path, PathBuf};

/// Packages that print on purpose.
const LEFT_OUT: [&str; 2] = ["dovetail-cli", "dovetail-testing"];

/// The log's sinks, which write to `stderr` when asked to.
const SINKS: [&str; 2] = ["log.rs", "log_file.rs"];

/// Ways of printing.
const PRINTS: [&str; 5] = [
  "println!(",
  "eprintln!(",
  "print!(",
  "eprint!(",
  "dbg!(",
];

fn rust_files(
  dir: &Path,
  out: &mut Vec<PathBuf>,
) {
  let Ok(entries) = std::fs::read_dir(dir) else {
    return;
  };
  for entry in entries.flatten() {
    let path = entry.path();
    if path.is_dir() {
      rust_files(&path, out);
    } else if path.extension().is_some_and(|e| e == "rs") {
      out.push(path);
    }
  }
}

/// A file's text up to its test module, if it has one.
fn without_tests(text: &str) -> &str {
  let mut at = 0;
  for line in text.split_inclusive('\n') {
    if line.trim() == "#[cfg(test)]" {
      let rest = text[at + line.len()..].trim_start();
      if rest.starts_with("mod ") {
        return &text[..at];
      }
    }
    at += line.len();
  }
  text
}

/// Each line that prints, with where it is.
fn prints_in(
  path: &Path,
  text: &str,
) -> Vec<String> {
  without_tests(text)
    .lines()
    .enumerate()
    .filter(|(_, line)| {
      let code = line.split("//").next().unwrap_or("");
      PRINTS.iter().any(|p| code.contains(p))
    })
    .map(|(n, line)| format!("{}:{}: {}", path.display(), n + 1, line.trim()))
    .collect()
}

#[test]
fn the_framework_logs_and_does_not_print() {
  let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
  let mut found = Vec::new();
  let mut files = 0;
  for entry in std::fs::read_dir(&crates).unwrap().flatten() {
    let name = entry.file_name().to_string_lossy().into_owned();
    if LEFT_OUT.contains(&name.as_str()) {
      continue;
    }
    let mut paths = Vec::new();
    rust_files(&entry.path().join("src"), &mut paths);
    for path in paths {
      let sink = path
        .parent()
        .is_some_and(|p| p.ends_with("dovetail-core/src"))
        && SINKS.iter().any(|s| path.ends_with(s));
      if sink {
        continue;
      }
      files += 1;
      found.extend(prints_in(&path, &std::fs::read_to_string(&path).unwrap()));
    }
  }
  assert!(files > 200, "the sources were found: {files} files");
  assert!(
    found.is_empty(),
    "these print; log with `dovetail_core::warning!` and the others \
     instead:\n{}",
    found.join("\n")
  );
}

#[test]
fn the_scan_finds_prints_outside_tests_and_comments() {
  let text = "fn a() {\n  eprintln!(\"x\");\n  // println!(\"y\");\n  \
              let s = 1; // print!(\"z\")\n}\n\n#[cfg(test)]\nmod tests {\n  \
              fn b() { println!(\"in a test\"); }\n}\n";
  assert_eq!(
    prints_in(Path::new("a.rs"), text),
    ["a.rs:2: eprintln!(\"x\");"]
  );
  // A `#[cfg(test)]` on something other than a module is not the end.
  let text = "#[cfg(test)]\nfn helper() {}\nfn c() { dbg!(1); }\n";
  assert_eq!(prints_in(Path::new("b.rs"), text).len(), 1);
}
