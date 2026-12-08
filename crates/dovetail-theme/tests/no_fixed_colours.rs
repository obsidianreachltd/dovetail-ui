//! M14 "Done when" item 2: no fixed colours are left in the control
//! packages. Every colour they draw comes from the theme. Transparent is
//! not a colour choice, so it is allowed.
//!
//! M35 adds fixed corners and heights: every radius comes from the
//! theme's shapes, and every height above 2 pixels from its sizes, so
//! density and a theme's shapes reach every control. Lines of 1 or 2
//! pixels, and heights worked out from other values, are allowed.

use std::path::{Path, PathBuf};

const PACKAGES: [&str; 5] = [
  "dovetail-controls",
  "dovetail-commands",
  "dovetail-docking",
  "dovetail-documents",
  "dovetail-print",
];

/// Ways of writing a fixed colour.
const FIXED: [&str; 6] = [
  "Color::hex(",
  "Color::rgb(",
  "Color::WHITE",
  "Color::BLACK",
  "Color { r:",
  "const ACCENT",
];

fn rust_files(
  dir: &Path,
  out: &mut Vec<PathBuf>,
) {
  for entry in std::fs::read_dir(dir)
    .expect("a source folder")
    .flatten()
  {
    let path = entry.path();
    if path.is_dir() {
      rust_files(&path, out);
    } else if path.extension().is_some_and(|e| e == "rs") {
      out.push(path);
    }
  }
}

/// The control packages' source lines, without comments, with where each
/// is.
fn source_lines() -> Vec<(String, String)> {
  let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
  let mut lines = Vec::new();
  for package in PACKAGES {
    let mut paths = Vec::new();
    rust_files(&crates.join(package).join("src"), &mut paths);
    for path in paths {
      let text = std::fs::read_to_string(&path).unwrap();
      for (n, line) in text.lines().enumerate() {
        let code = line.split("//").next().unwrap_or("").to_string();
        lines.push((
          format!("{}:{}: {}", path.display(), n + 1, line.trim()),
          code,
        ));
      }
    }
  }
  lines
}

/// The number written right after `after` in `code`, past spaces and an
/// opening bracket, if there is one.
fn number_after(
  code: &str,
  after: &str,
) -> Option<f32> {
  let at = code.find(after)? + after.len();
  let rest = code[at..]
    .trim_start()
    .trim_start_matches('(')
    .trim_start();
  let digits: String = rest
    .chars()
    .take_while(|c| c.is_ascii_digit() || *c == '.')
    .collect();
  let digits = digits.trim_end_matches('.');
  // A number followed by `*` or `/` is worked out, not fixed.
  let next = rest[digits.len()..].trim_start();
  if next.starts_with(['*', '/', '+', '-']) {
    return None;
  }
  digits.parse().ok()
}

#[test]
fn control_packages_take_corners_and_heights_from_the_theme() {
  let lines = source_lines();
  let mut found = Vec::new();
  for (place, code) in &lines {
    let radius = ["radius:", "Corners::all(", "radius("]
      .iter()
      .any(|k| number_after(code, k).is_some_and(|n| n > 0.0));
    let height = ["height: Length::Fixed(", "min_height:"]
      .iter()
      .any(|k| number_after(code, k).is_some_and(|n| n > 2.0));
    if radius || height {
      found.push(place.clone());
    }
  }
  assert!(lines.len() > 1000, "the sources were found");
  assert!(
    found.is_empty(),
    "fixed corners or heights:
{}",
    found.join(
      "
"
    )
  );
}

#[test]
fn the_scan_finds_fixed_corners_and_heights() {
  assert_eq!(number_after("radius: 4.0.into(),", "radius:"), Some(4.0));
  assert_eq!(number_after("radius: (8.0 / 2.0).into(),", "radius:"), None);
  assert_eq!(
    number_after("radius: t.shapes.small.into(),", "radius:"),
    None
  );
  assert_eq!(
    number_after("height: Length::Fixed(22.0),", "height: Length::Fixed("),
    Some(22.0)
  );
  assert_eq!(number_after("min_height: 60.0,", "min_height:"), Some(60.0));
}

#[test]
fn control_packages_take_every_colour_from_the_theme() {
  let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
  let mut found = Vec::new();
  let mut files = 0;
  for package in PACKAGES {
    let mut paths = Vec::new();
    rust_files(&crates.join(package).join("src"), &mut paths);
    for path in paths {
      files += 1;
      let text = std::fs::read_to_string(&path).unwrap();
      for (n, line) in text.lines().enumerate() {
        let code = line.split("//").next().unwrap_or("");
        for fixed in FIXED {
          if code.contains(fixed) {
            found.push(format!(
              "{}:{}: {}",
              path.display(),
              n + 1,
              line.trim()
            ));
          }
        }
      }
    }
  }
  assert!(files >= 10, "the sources were found ({files} files)");
  assert!(found.is_empty(), "fixed colours:\n{}", found.join("\n"));
}
