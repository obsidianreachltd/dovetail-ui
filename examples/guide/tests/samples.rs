//! Checks that every code sample in the guide, `docs/guide`, is a copy of
//! code that builds (M28).
//!
//! In a chapter, a Rust, TOML, Fluent or SVG code block follows a comment
//! naming its source, relative to `examples/guide`:
//!
//! ```text
//! <!-- sample: src/bin/chapter-05.rs#commands -->
//! ```
//!
//! In the source, the region is marked with `// guide: commands` and
//! `// guide: end` (`# guide: ...` in TOML and Fluent). Without `#name`, the sample
//! is the whole file. A region may stop and start again, to leave out lines
//! the sample does not need, such as the guide's own self-tests. Marker
//! lines inside a region are left out, and the region is moved left as far
//! as it can go.
//!
//! When a sample differs from its source, the test fails and says what it
//! should be. `GUIDE_SAMPLES=write cargo test -p example-guide --test
//! samples` writes the sources into the guide instead.

use std::path::{Path, PathBuf};

/// The folders: `examples/guide` and `docs/guide`.
fn folders() -> (PathBuf, PathBuf) {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let docs = here.join("../../docs/guide");
    (here, docs)
}

/// The text of a marker line, `guide: name`, if `line` is one.
fn marker(line: &str) -> Option<&str> {
    let t = line.trim_start();
    t.strip_prefix("// guide: ")
        .or_else(|| t.strip_prefix("# guide: "))
        .map(str::trim)
}

/// The sample `source` names, from the files in `base`.
fn sample(base: &Path, source: &str) -> Result<String, String> {
    let (file, name) = match source.split_once('#') {
        Some((f, n)) => (f, Some(n)),
        None => (source, None),
    };
    let text = std::fs::read_to_string(base.join(file))
        .map_err(|e| format!("{file} cannot be read: {e}"))?;
    let text = text.replace("\r\n", "\n");
    let mut lines: Vec<&str> = Vec::new();
    match name {
        None => lines.extend(text.lines().filter(|l| marker(l).is_none())),
        Some(name) => {
            // Regions may hold other regions: `depth` counts those open.
            let (mut inside, mut found, mut depth) = (false, false, 0);
            for line in text.lines() {
                match marker(line) {
                    // A region may stop and start again, to leave out
                    // lines the sample does not need.
                    Some(m) if m == name => {
                        if inside {
                            return Err(format!("{file}'s `guide: {name}` starts inside itself"));
                        }
                        inside = true;
                        found = true;
                    }
                    Some("end") if inside && depth > 0 => depth -= 1,
                    Some("end") if inside => inside = false,
                    Some(_) if inside => depth += 1,
                    Some(_) => {}
                    None if inside => lines.push(line),
                    None => {}
                }
            }
            if !found {
                return Err(format!("{file} has no `guide: {name}`"));
            }
            if inside {
                return Err(format!("{file}'s `guide: {name}` has no end"));
            }
        }
    }
    let indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let mut out = String::new();
    for line in lines {
        out.push_str(line.get(indent..).unwrap_or("").trim_end());
        out.push('\n');
    }
    Ok(out.trim_matches('\n').to_owned() + "\n")
}

/// The languages whose blocks must have a source.
const CHECKED: [&str; 4] = ["rust", "toml", "ftl", "svg"];

/// Checks one chapter, and gives its text with every sample from its
/// source.
fn check(base: &Path, chapter: &str, problems: &mut Vec<String>) -> String {
    let mut out = String::new();
    let mut lines = chapter.split_inclusive('\n').peekable();
    let mut last = "";
    while let Some(line) = lines.next() {
        out.push_str(line);
        let Some(lang) = line.trim_end().strip_prefix("```") else {
            if !line.trim().is_empty() {
                last = line;
            }
            continue;
        };
        let lang = lang.split(',').next().unwrap_or("").trim();
        // The block, up to its closing fence.
        let mut block = String::new();
        let mut close = String::new();
        for l in lines.by_ref() {
            if l.trim_end() == "```" {
                close = l.to_owned();
                break;
            }
            block.push_str(l);
        }
        let source = last
            .trim()
            .strip_prefix("<!-- sample: ")
            .and_then(|s| s.strip_suffix("-->"))
            .map(str::trim);
        last = "";
        let want = if !CHECKED.contains(&lang) {
            block.clone()
        } else if let Some(source) = source {
            match sample(base, source) {
                Ok(want) => {
                    if want != block {
                        problems.push(format!("the sample from {source} should be:\n{want}"));
                    }
                    want
                }
                Err(e) => {
                    problems.push(e);
                    block.clone()
                }
            }
        } else {
            problems.push(format!(
                "a {lang} block has no `<!-- sample: ... -->` before it:\n{block}"
            ));
            block.clone()
        };
        out.push_str(&want);
        out.push_str(&close);
    }
    out
}

#[test]
fn every_sample_in_the_guide_is_copied_from_code_that_builds() {
    let (base, docs) = folders();
    let write = std::env::var("GUIDE_SAMPLES").is_ok_and(|v| v == "write");
    let mut chapters: Vec<PathBuf> = std::fs::read_dir(&docs)
        .expect("docs/guide")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    chapters.sort();
    assert!(!chapters.is_empty(), "the guide has chapters");
    let mut all = Vec::new();
    let mut samples = 0;
    for path in &chapters {
        let text = std::fs::read_to_string(path)
            .expect("a chapter")
            .replace("\r\n", "\n");
        samples += text.matches("<!-- sample: ").count();
        let mut problems = Vec::new();
        let fixed = check(&base, &text, &mut problems);
        if write && fixed != text {
            std::fs::write(path, &fixed).expect("the chapter is written");
            problems.retain(|p| !p.starts_with("the sample from"));
        }
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        all.extend(problems.into_iter().map(|p| format!("{name}: {p}")));
    }
    assert!(all.is_empty(), "\n{}", all.join("\n\n"));
    println!("{samples} samples in {} chapters match", chapters.len());
}

#[test]
fn a_region_is_cut_out_and_moved_left() {
    let dir = std::env::temp_dir().join(format!("guide-samples-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("a.rs"),
        "fn a() {\n    // guide: inner\n    let x = 1;\n    // guide: other\n\n    let y = 2;\n    // guide: end\n    // guide: end\n}\n",
    )
    .unwrap();
    assert_eq!(
        sample(&dir, "a.rs#inner").unwrap(),
        "let x = 1;\n\nlet y = 2;\n"
    );
    assert!(
        sample(&dir, "a.rs#missing")
            .unwrap_err()
            .contains("no `guide: missing`")
    );
    assert_eq!(
        sample(&dir, "a.rs").unwrap(),
        "fn a() {\n    let x = 1;\n\n    let y = 2;\n}\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
