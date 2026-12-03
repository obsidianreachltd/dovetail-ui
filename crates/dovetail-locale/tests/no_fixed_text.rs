//! M22 "Done when" item 5: every word Dovetail's packages show is a
//! message, so it can be translated. The test scans their `src` folders,
//! as the theme's test for fixed colours does, for text given as a label,
//! a title, a description or a view's text, and fails on any written in
//! the code. Text with no letters, such as "×" or ":", is allowed.

use std::path::{Path, PathBuf};

/// The packages that show words to users.
const PACKAGES: [&str; 9] = [
  "dovetail-cli",
  "dovetail-commands",
  "dovetail-controls",
  "dovetail-data",
  "dovetail-docking",
  "dovetail-documents",
  "dovetail-package",
  "dovetail-print",
  "dovetail-richtext",
];

/// The ways text reaches the screen or an assistive tool, each followed by
/// a string literal.
const SHOWN: [&str; 17] = [
  "View::text(\"",
  ".label(\"",
  ".description(\"",
  ".title(\"",
  ".placeholder(\"",
  ".tooltip(\"",
  "label: \"",
  "text: \"",
  "title: \"",
  "tooltip: \"",
  "placeholder: \"",
  "value: \"",
  "message: \"",
  "DialogButton::new(\"",
  "Button::new(\"",
  "bar_button(\"",
  "default = \"",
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

/// The text of the string literal at the start of `rest`, up to its
/// closing quote.
fn literal(rest: &str) -> &str {
  let mut escaped = false;
  for (i, c) in rest.char_indices() {
    match c {
      '\\' if !escaped => escaped = true,
      '"' if !escaped => return &rest[..i],
      _ => escaped = false,
    }
  }
  rest
}

/// The words written in the code of `text`, a Rust file: `(line, text)`
/// for each. Tests, at the end of a file after `#[cfg(test)]`, and
/// comments are left out.
fn fixed_text(text: &str) -> Vec<(usize, String)> {
  let mut found = Vec::new();
  for (n, line) in text.lines().enumerate() {
    if line.trim_start().starts_with("#[cfg(test)]") {
      break;
    }
    if line.trim_start().starts_with("//") {
      continue;
    }
    for way in SHOWN {
      let mut rest = line;
      while let Some(at) = rest.find(way) {
        rest = &rest[at + way.len()..];
        let words = literal(rest);
        if words.chars().any(char::is_alphabetic) {
          found.push((n + 1, words.to_owned()));
        }
      }
    }
  }
  found
}

#[test]
fn the_scan_finds_text_written_in_code() {
  let code = "let a = View::text(\"Save\");\n\
              let b = View::text(tr!(\"save\"));\n\
              x.label(\"\");\n\
              // label: \"In a comment\"\n\
              Button { text: \"×\", label: \"Close\" }\n\
              #[prop(into, default = \"Calendar\")] label: String,\n\
              #[cfg(test)]\n\
              let c = View::text(\"In a test\");\n";
  let found: Vec<String> = fixed_text(code)
    .into_iter()
    .map(|(_, t)| t)
    .collect();
  assert_eq!(found, ["Save", "Close", "Calendar"]);
}

#[test]
fn every_word_dovetail_shows_is_a_message() {
  let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
  let mut found = Vec::new();
  let mut files = 0;
  for package in PACKAGES {
    let mut paths = Vec::new();
    rust_files(&crates.join(package).join("src"), &mut paths);
    for path in paths {
      files += 1;
      let text = std::fs::read_to_string(&path).unwrap();
      for (line, words) in fixed_text(&text) {
        found.push(format!("{}:{line}: {words:?}", path.display()));
      }
    }
  }
  assert!(files >= 40, "the sources were found ({files} files)");
  assert!(
    found.is_empty(),
    "{} pieces of text are not messages; move them into messages/en.ftl and use tr!:\n{}",
    found.len(),
    found.join("\n")
  );
}
