//! Unicode's line break conformance test (LineBreakTest.txt, M26): a
//! sample committed in `tests/data` by `tools/ucd-gen`, and every case
//! when the whole file is in `tools/ucd/data/<version>/`.

use dovetail_text::{UNICODE_VERSION, line_breaks};

/// The cases in `data` that fail, and how many there are.
fn run(data: &str) -> (usize, Vec<String>) {
  let mut cases = 0;
  let mut failures = Vec::new();
  for line in data.lines() {
    let line = line.split('#').next().unwrap_or("").trim();
    if line.is_empty() {
      continue;
    }
    // "× 0020 ÷ 0041 ÷": ÷ is a place a line may end, × is not.
    let mut text = String::new();
    let mut expected = Vec::new();
    for token in line.split_whitespace() {
      match token {
        "÷" if !text.is_empty() => expected.push(text.len()),
        "÷" | "×" => {},
        hex => text.push(
          char::from_u32(u32::from_str_radix(hex, 16).expect("hex"))
            .expect("char"),
        ),
      }
    }
    cases += 1;
    let found: Vec<usize> = line_breaks(&text)
      .into_iter()
      .map(|(at, _)| at)
      .collect();
    if found != expected {
      failures
        .push(format!("{line}\n  expected {expected:?}, found {found:?}"));
    }
  }
  (cases, failures)
}

fn check(
  data: &str,
  least: usize,
) {
  let (cases, failures) = run(data);
  assert!(cases > least, "only {cases} cases read");
  assert!(
    failures.is_empty(),
    "{} of {cases} cases fail (Unicode {UNICODE_VERSION}):\n{}",
    failures.len(),
    failures[..failures.len().min(12)].join("\n")
  );
}

#[test]
fn every_sampled_line_break_case_passes() {
  check(include_str!("data/line_break_test_sample.txt"), 1000);
}

#[test]
fn every_line_break_case_passes_when_the_file_is_there() {
  let path = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tools/ucd/data/17.0.0/LineBreakTest.txt"
  );
  if let Ok(data) = std::fs::read_to_string(path) {
    check(&data, 19_000);
  }
}

#[test]
fn breaks_are_after_spaces_and_must_be_after_line_ends() {
  let found = line_breaks("Hello, world.\nNext");
  assert_eq!(found, [(7, false), (14, true), (18, true)]);
  assert_eq!(line_breaks(""), []);
  // A hyphen lets a line end after it; a number keeps together.
  assert_eq!(
    line_breaks("well-known 3.14"),
    [(5, false), (11, false), (15, true)]
  );
}
