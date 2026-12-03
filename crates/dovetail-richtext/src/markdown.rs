//! Markdown in and out (M26), for the styles Markdown has: headings, bold,
//! italic, strikethrough, code, links, and lists with bullets or numbers.
//!
//! Underline, colours, sizes and alignment have no Markdown, so they are
//! left out when writing. Reading takes CommonMark's common forms: `#`
//! headings, `-`, `*` and `+` bullets, `1.` and `1)` numbers, two spaces
//! for each level of a list, `**` and `__` for bold, `*` and `_` for
//! italic, `~~` for strikethrough, backticks for code, `[text](url)` and
//! `<url>` for links, and `\` before a character to keep it as it is.

use std::rc::Rc;

use dovetail::FontFamily;

use crate::model::{
  Block, Paragraph, ParagraphFormat, RichDocument, Run, RunStyle,
};

/// Characters that mean something in Markdown text.
const SPECIAL: &[char] = &[
  '\\', '*', '_', '[', ']', '`', '~', '<', '>',
];

fn escape(text: &str) -> String {
  let mut out = String::with_capacity(text.len());
  for c in text.chars() {
    if SPECIAL.contains(&c) {
      out.push('\\');
    }
    out.push(c);
  }
  out
}

/// One of the marks that open and close a style.
#[derive(Clone, Debug, PartialEq)]
enum Mark {
  Link(Rc<str>),
  Bold,
  Italic,
  Strike,
  Code,
}

fn marks_of(style: &RunStyle) -> Vec<Mark> {
  let mut m = Vec::new();
  if let Some(l) = &style.link {
    m.push(Mark::Link(l.clone()));
  }
  if style.bold {
    m.push(Mark::Bold);
  }
  if style.italic {
    m.push(Mark::Italic);
  }
  if style.strikethrough {
    m.push(Mark::Strike);
  }
  if style.family == Some(FontFamily::Monospace) {
    m.push(Mark::Code);
  }
  m
}

fn open(mark: &Mark) -> &'static str {
  match mark {
    Mark::Link(_) => "[",
    Mark::Bold => "**",
    Mark::Italic => "*",
    Mark::Strike => "~~",
    Mark::Code => "`",
  }
}

fn close(mark: &Mark) -> String {
  match mark {
    Mark::Link(url) => format!("]({})", url.replace(' ', "%20")),
    other => open(other).to_owned(),
  }
}

/// A paragraph's runs as Markdown text.
fn inline(p: &Paragraph) -> String {
  let mut out = String::new();
  let mut stack: Vec<Mark> = Vec::new();
  let runs: Vec<&Run> = p
    .runs
    .iter()
    .filter(|r| !r.text.is_empty())
    .collect();
  // Closes marks from the inside out until every one left is in `keep`.
  let close_to = |out: &mut String, stack: &mut Vec<Mark>, keep: &[Mark]| {
    while let Some(top) = stack.last() {
      if stack.iter().all(|m| keep.contains(m)) {
        break;
      }
      out.push_str(&close(top));
      stack.pop();
    }
  };
  for (k, run) in runs.iter().enumerate() {
    let want = marks_of(&run.style);
    close_to(&mut out, &mut stack, &want);
    // Spaces go outside marks being opened or closed, where Markdown
    // wants them.
    let text = run.text.as_str();
    let core = text.trim_start();
    out.push_str(&text[..text.len() - core.len()]);
    for m in &want {
      if !stack.contains(m) {
        out.push_str(open(m));
        stack.push(m.clone());
      }
    }
    let inner = core.trim_end();
    if stack.last() == Some(&Mark::Code) {
      out.push_str(&inner.replace('`', "'"));
    } else {
      out.push_str(&escape(inner));
    }
    let trailing = &core[inner.len()..];
    if !trailing.is_empty() {
      let next = runs
        .get(k + 1)
        .map(|r| marks_of(&r.style))
        .unwrap_or_default();
      close_to(&mut out, &mut stack, &next);
      out.push_str(trailing);
    }
  }
  while let Some(top) = stack.pop() {
    out.push_str(&close(&top));
  }
  out
}

/// Writes `doc` as Markdown.
pub(crate) fn to_markdown(doc: &RichDocument) -> String {
  let mut out = String::new();
  let mut numbers: Vec<u32> = Vec::new();
  let mut was_list = false;
  for (i, p) in doc.paragraphs().iter().enumerate() {
    let block = p.format.block;
    let is_list = block.depth().is_some();
    if i > 0 {
      out.push('\n');
      if !(is_list && was_list) {
        out.push('\n');
      }
    }
    let text = inline(p);
    match block {
      Block::Body => {
        numbers.clear();
        // A line that would read as a list or heading is escaped.
        let starts_block = text.starts_with('#')
          || text.starts_with("- ")
          || text.starts_with("+ ")
          || text.split_once(". ").is_some_and(|(n, _)| {
            !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
          });
        if starts_block {
          out.push('\\');
        }
        out.push_str(&text);
      },
      Block::Heading(n) => {
        numbers.clear();
        out.push_str(&"#".repeat(usize::from(n.clamp(1, 6))));
        out.push(' ');
        out.push_str(&text);
      },
      Block::Bullet(d) => {
        numbers.truncate(usize::from(d));
        out.push_str(&"  ".repeat(usize::from(d)));
        out.push_str("- ");
        out.push_str(&text);
      },
      Block::Numbered(d) => {
        let d = usize::from(d);
        numbers.resize(d + 1, 0);
        numbers.truncate(d + 1);
        numbers[d] += 1;
        out.push_str(&"   ".repeat(d));
        out.push_str(&format!("{}. ", numbers[d]));
        out.push_str(&text);
      },
    }
    was_list = is_list;
  }
  out.push('\n');
  out
}

/// A line's block, and the text after its marker.
fn block_of(line: &str) -> (Block, &str) {
  let indent = line.len() - line.trim_start_matches(' ').len();
  let rest = line.trim_start_matches(' ');
  let hashes = rest.len() - rest.trim_start_matches('#').len();
  if (1..=6).contains(&hashes) && rest[hashes..].starts_with(' ') {
    return (Block::Heading(hashes as u8), rest[hashes + 1..].trim());
  }
  for bullet in ["- ", "* ", "+ "] {
    if let Some(text) = rest.strip_prefix(bullet) {
      return (Block::Bullet((indent / 2).min(8) as u8), text);
    }
  }
  let digits = rest.len()
    - rest
      .trim_start_matches(|c: char| c.is_ascii_digit())
      .len();
  if digits > 0 && digits <= 9 {
    let after = &rest[digits..];
    if let Some(text) = after
      .strip_prefix(". ")
      .or_else(|| after.strip_prefix(") "))
    {
      // Numbered items nest under their parent's text, which starts three
      // spaces in.
      return (
        Block::Numbered((indent / 3).max(indent / 2).min(8) as u8),
        text,
      );
    }
  }
  (Block::Body, rest)
}

/// Reads Markdown into a document.
pub(crate) fn from_markdown(text: &str) -> RichDocument {
  let mut paragraphs: Vec<Paragraph> = Vec::new();
  // The block and text of the paragraph being read.
  let mut current: Option<(Block, String)> = None;
  let finish = |current: &mut Option<(Block, String)>,
                out: &mut Vec<Paragraph>| {
    if let Some((block, text)) = current.take() {
      out.push(Paragraph {
        format: ParagraphFormat { block, ..ParagraphFormat::default() },
        runs: parse_inline(&text, &RunStyle::default()),
      });
    }
  };
  for line in text.lines() {
    if line.trim().is_empty() {
      finish(&mut current, &mut paragraphs);
      continue;
    }
    let (block, rest) = block_of(line);
    match (&mut current, block) {
      // A line of plain text goes on with the paragraph before it.
      (Some((_, text)), Block::Body) => {
        text.push(' ');
        text.push_str(rest.trim());
      },
      _ => {
        finish(&mut current, &mut paragraphs);
        current = Some((block, rest.trim().to_owned()));
      },
    }
    if matches!(block, Block::Heading(_)) {
      finish(&mut current, &mut paragraphs);
    }
  }
  finish(&mut current, &mut paragraphs);
  for p in &mut paragraphs {
    if p.runs.is_empty() {
      p.runs.push(Run::default());
    }
  }
  if paragraphs.is_empty() {
    paragraphs.push(Paragraph::default());
  }
  RichDocument { paragraphs }
}

/// Where a closing mark of `n` of `c` is in `s`, from byte `from`: the
/// last `n` of a run of at least `n`, not after a space. Returns where the
/// closing mark starts.
fn closing(
  s: &str,
  from: usize,
  c: char,
  n: usize,
) -> Option<usize> {
  let bytes = s.as_bytes();
  let mut i = from;
  while i < bytes.len() {
    if bytes[i] == b'\\' {
      i += 2;
      continue;
    }
    if bytes[i] == c as u8 {
      let run = bytes[i..]
        .iter()
        .take_while(|&&b| b == c as u8)
        .count();
      let before_space = i > 0 && bytes[i - 1] == b' ';
      if run >= n && i > from && !before_space {
        return Some(i + run - n);
      }
      i += run;
      continue;
    }
    i += 1;
  }
  None
}

/// Markdown text within a paragraph as runs.
fn parse_inline(
  s: &str,
  style: &RunStyle,
) -> Vec<Run> {
  let mut runs: Vec<Run> = Vec::new();
  let mut text = String::new();
  let push_text = |runs: &mut Vec<Run>, text: &mut String| {
    if !text.is_empty() {
      runs.push(Run {
        text: std::mem::take(text),
        style: style.clone(),
      });
    }
  };
  let mut i = 0;
  while i < s.len() {
    let rest = &s[i..];
    let c = rest.chars().next().unwrap_or(' ');
    if c == '\\' {
      if let Some(next) = rest[1..].chars().next() {
        text.push(next);
        i += 1 + next.len_utf8();
      } else {
        text.push('\\');
        i += 1;
      }
      continue;
    }
    // Strong, emphasis and strikethrough.
    let delim = [
      ("**", 2),
      ("__", 2),
      ("~~", 2),
      ("*", 1),
      ("_", 1),
    ]
    .iter()
    .find(|(d, _)| rest.starts_with(d));
    if let Some(&(d, n)) = delim {
      let ch = d.chars().next().unwrap_or('*');
      // Not before a space: that is no opening mark.
      let opens = rest[n..]
        .chars()
        .next()
        .is_some_and(|x| !x.is_whitespace());
      if opens && let Some(end) = closing(s, i + n, ch, n) {
        push_text(&mut runs, &mut text);
        let mut inner = style.clone();
        match (ch, n) {
          ('~', _) => inner.strikethrough = true,
          (_, 2) => inner.bold = true,
          _ => inner.italic = true,
        }
        runs.extend(parse_inline(&s[i + n..end], &inner));
        i = end + n;
        continue;
      }
    }
    if c == '`'
      && let Some(len) = rest[1..].find('`')
    {
      push_text(&mut runs, &mut text);
      runs.push(Run {
        text: rest[1..1 + len].to_owned(),
        style: RunStyle {
          family: Some(FontFamily::Monospace),
          ..style.clone()
        },
      });
      i += len + 2;
      continue;
    }
    if c == '['
      && let Some(mid) = find_unescaped(rest, "](")
      && let Some(end) = rest[mid + 2..].find(')')
    {
      push_text(&mut runs, &mut text);
      let url = rest[mid + 2..mid + 2 + end]
        .trim()
        .replace("%20", " ");
      let inner = RunStyle {
        link: Some(Rc::from(url)),
        ..style.clone()
      };
      runs.extend(parse_inline(&rest[1..mid], &inner));
      i += mid + 3 + end;
      continue;
    }
    if c == '<'
      && let Some(end) = rest.find('>')
      && (rest[1..end].starts_with("http://")
        || rest[1..end].starts_with("https://")
        || rest[1..end].starts_with("mailto:"))
    {
      push_text(&mut runs, &mut text);
      let url = &rest[1..end];
      runs.push(Run {
        text: url.to_owned(),
        style: RunStyle {
          link: Some(Rc::from(url)),
          ..style.clone()
        },
      });
      i += end + 1;
      continue;
    }
    text.push(c);
    i += c.len_utf8();
  }
  push_text(&mut runs, &mut text);
  // Join runs of the same style.
  let mut out: Vec<Run> = Vec::new();
  for r in runs {
    match out.last_mut() {
      Some(last) if last.style == r.style => last.text.push_str(&r.text),
      _ => out.push(r),
    }
  }
  out
}

/// Where `pattern` is in `s` without a backslash before it.
fn find_unescaped(
  s: &str,
  pattern: &str,
) -> Option<usize> {
  let mut from = 0;
  while let Some(at) = s[from..].find(pattern) {
    let at = from + at;
    if at == 0 || s.as_bytes()[at - 1] != b'\\' {
      return Some(at);
    }
    from = at + 1;
  }
  None
}

#[cfg(test)]
mod tests {
  use super::*;

  fn runs(
    d: &RichDocument,
    p: usize,
  ) -> Vec<(String, bool, bool, bool)> {
    d.paragraphs()[p]
      .runs
      .iter()
      .map(|r| {
        (
          r.text.clone(),
          r.style.bold,
          r.style.italic,
          r.style.strikethrough,
        )
      })
      .collect()
  }

  #[test]
  fn markdown_reads_blocks_and_inline_styles() {
    let d = from_markdown(
      "# Title\n\nSome **bold** and *italic*, ~~gone~~\nand on.\n\n- one\n  - two\n1. first\n2. second\n\nSee [the site](https://example.com) or <https://x.org>, `code` and 2\\*3.\n",
    );
    let blocks: Vec<Block> = d
      .paragraphs()
      .iter()
      .map(|p| p.format.block)
      .collect();
    assert_eq!(
      blocks,
      [
        Block::Heading(1),
        Block::Body,
        Block::Bullet(0),
        Block::Bullet(1),
        Block::Numbered(0),
        Block::Numbered(0),
        Block::Body
      ]
    );
    assert_eq!(d.paragraphs()[0].text(), "Title");
    assert_eq!(
      runs(&d, 1),
      [
        ("Some ".into(), false, false, false),
        ("bold".into(), true, false, false),
        (" and ".into(), false, false, false),
        ("italic".into(), false, true, false),
        (", ".into(), false, false, false),
        ("gone".into(), false, false, true),
        (" and on.".into(), false, false, false),
      ]
    );
    let last = &d.paragraphs()[6];
    assert_eq!(last.text(), "See the site or https://x.org, code and 2*3.");
    assert_eq!(
      last.runs[1].style.link.as_deref(),
      Some("https://example.com")
    );
    assert_eq!(last.runs[3].style.link.as_deref(), Some("https://x.org"));
    assert_eq!(last.runs[5].style.family, Some(FontFamily::Monospace));
  }

  #[test]
  fn what_markdown_has_comes_back_the_same() {
    let mut d = RichDocument::plain(
      "Heading\nPlain with bold, bold italic, struck and a link.\nitem one\nitem two\nstep\n2*3 is not italic",
    );
    d.reformat(0..1, |f| f.block = Block::Heading(2));
    d.restyle(19..23, |s| s.bold = true);
    d.restyle(25..36, |s| s.bold = true);
    d.restyle(30..36, |s| s.italic = true);
    d.restyle(38..44, |s| s.strikethrough = true);
    d.restyle(51..55, |s| {
      s.link = Some(Rc::from("https://example.com/a b"))
    });
    d.reformat(57..60, |f| f.block = Block::Bullet(0));
    d.reformat(66..70, |f| f.block = Block::Bullet(1));
    d.reformat(75..76, |f| f.block = Block::Numbered(0));
    let md = to_markdown(&d);
    let back = from_markdown(&md);
    assert_eq!(back, d, "{md}");
    assert!(md.contains("**bold *italic***"), "{md}");
    assert!(md.contains("2\\*3"), "{md}");
  }
}
