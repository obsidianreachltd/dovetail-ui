//! Dovetail's own rich text format (M26): every style the model has, as
//! lines of text.
//!
//! ```text
//! dovetail-rich-text 1
//! p heading 1 centre
//! r b i\tThe title
//! p bullet 0 start
//! r link=https://example.com\tA link
//! ```
//!
//! The first line names the format and its version. Each `p` line starts a
//! paragraph: its block (`body`, `heading N`, `bullet N` or `number N`) and
//! its alignment. Each `r` line is a run of that paragraph: its style, a
//! tab, and its text. In text and links, `\` escapes a backslash, a tab
//! (`\t`) and a line break (`\n`).

use std::rc::Rc;

use dovetail::{FontFamily, TextAlign};
use dovetail_theme::color::{parse_hex, to_hex};

use crate::model::{
  Block, Paragraph, ParagraphFormat, RichDocument, Run, RunStyle,
};

/// The first line of the format.
const HEADER: &str = "dovetail-rich-text 1";

/// Why text could not be read as a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RichTextReadError {
  /// The line it went wrong on, from 1.
  pub line: usize,
  /// What was wrong.
  pub reason: String,
}

impl std::fmt::Display for RichTextReadError {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    write!(f, "line {}: {}", self.line, self.reason)
  }
}

impl std::error::Error for RichTextReadError {}

fn escape(text: &str) -> String {
  let mut out = String::with_capacity(text.len());
  for c in text.chars() {
    match c {
      '\\' => out.push_str("\\\\"),
      '\t' => out.push_str("\\t"),
      '\n' => out.push_str("\\n"),
      c => out.push(c),
    }
  }
  out
}

fn unescape(text: &str) -> String {
  let mut out = String::with_capacity(text.len());
  let mut chars = text.chars();
  while let Some(c) = chars.next() {
    if c == '\\' {
      match chars.next() {
        Some('t') => out.push('\t'),
        Some('n') => out.push('\n'),
        Some(other) => out.push(other),
        None => {},
      }
    } else {
      out.push(c);
    }
  }
  out
}

fn align_name(a: TextAlign) -> &'static str {
  match a {
    TextAlign::Start => "start",
    TextAlign::End => "end",
    TextAlign::Left => "left",
    TextAlign::Centre => "centre",
    TextAlign::Right => "right",
  }
}

/// Writes `doc` in Dovetail's own format.
pub(crate) fn to_native(doc: &RichDocument) -> String {
  let mut out = String::from(HEADER);
  out.push('\n');
  for p in doc.paragraphs() {
    let block = match p.format.block {
      Block::Body => "body".to_owned(),
      Block::Heading(n) => format!("heading {n}"),
      Block::Bullet(d) => format!("bullet {d}"),
      Block::Numbered(d) => format!("number {d}"),
    };
    out.push_str(&format!("p {block} {}\n", align_name(p.format.align)));
    for run in &p.runs {
      let s = &run.style;
      let mut parts: Vec<String> = vec!["r".into()];
      for (on, name) in [
        (s.bold, "b"),
        (s.italic, "i"),
        (s.underline, "u"),
        (s.strikethrough, "s"),
      ] {
        if on {
          parts.push(name.into());
        }
      }
      if let Some(size) = s.size {
        parts.push(format!("size={size}"));
      }
      if let Some(c) = s.color {
        parts.push(format!("color={}", to_hex(c)));
      }
      if let Some(c) = s.background {
        parts.push(format!("bg={}", to_hex(c)));
      }
      match s.family {
        Some(FontFamily::Serif) => parts.push("family=serif".into()),
        Some(FontFamily::Monospace) => parts.push("family=mono".into()),
        Some(FontFamily::SansSerif) => parts.push("family=sans".into()),
        None => {},
      }
      if let Some(link) = &s.link {
        // Spaces end a part, so links have theirs escaped.
        parts.push(format!("link={}", escape(link).replace(' ', "%20")));
      }
      out.push_str(&parts.join(" "));
      out.push('\t');
      out.push_str(&escape(&run.text));
      out.push('\n');
    }
  }
  out
}

/// Reads a document in Dovetail's own format.
///
/// # Errors
///
/// [`RichTextReadError`], with the line, when the text is not a document in this
/// format, or has a line that cannot be read.
pub(crate) fn from_native(
  text: &str
) -> Result<RichDocument, RichTextReadError> {
  let mut lines = text.lines().enumerate();
  let err = |line: usize, reason: &str| RichTextReadError {
    line: line + 1,
    reason: reason.to_owned(),
  };
  match lines.next() {
    Some((_, first)) if first.trim_end() == HEADER => {},
    _ => return Err(err(0, "not a Dovetail rich text file")),
  }
  let mut paragraphs: Vec<Paragraph> = Vec::new();
  for (n, line) in lines {
    if line.is_empty() {
      continue;
    }
    if let Some(rest) = line.strip_prefix("p ") {
      let words: Vec<&str> = rest.split_whitespace().collect();
      let number = |i: usize| -> Result<u8, RichTextReadError> {
        words
          .get(i)
          .and_then(|w| w.parse().ok())
          .ok_or_else(|| err(n, "a number was expected"))
      };
      let (block, next) = match words.first().copied() {
        Some("body") => (Block::Body, 1),
        Some("heading") => (Block::Heading(number(1)?.clamp(1, 6)), 2),
        Some("bullet") => (Block::Bullet(number(1)?), 2),
        Some("number") => (Block::Numbered(number(1)?), 2),
        _ => return Err(err(n, "an unknown block")),
      };
      let align = match words.get(next).copied().unwrap_or("start") {
        "start" => TextAlign::Start,
        "end" => TextAlign::End,
        "left" => TextAlign::Left,
        "centre" => TextAlign::Centre,
        "right" => TextAlign::Right,
        _ => return Err(err(n, "an unknown alignment")),
      };
      paragraphs.push(Paragraph {
        format: ParagraphFormat { block, align },
        runs: Vec::new(),
      });
    } else if let Some(rest) = line.strip_prefix('r') {
      let Some(p) = paragraphs.last_mut() else {
        return Err(err(n, "a run before any paragraph"));
      };
      let (attrs, body) = rest
        .split_once('\t')
        .ok_or_else(|| err(n, "a run with no tab before its text"))?;
      let mut style = RunStyle::default();
      for a in attrs.split_whitespace() {
        match a.split_once('=') {
          None => match a {
            "b" => style.bold = true,
            "i" => style.italic = true,
            "u" => style.underline = true,
            "s" => style.strikethrough = true,
            _ => return Err(err(n, "an unknown style")),
          },
          Some(("size", v)) => {
            style.size = Some(
              v.parse()
                .map_err(|_| err(n, "a size is not a number"))?,
            );
          },
          Some(("color", v)) => {
            style.color =
              Some(parse_hex(v).ok_or_else(|| err(n, "not a colour"))?);
          },
          Some(("bg", v)) => {
            style.background =
              Some(parse_hex(v).ok_or_else(|| err(n, "not a colour"))?);
          },
          Some(("family", v)) => {
            style.family = Some(match v {
              "serif" => FontFamily::Serif,
              "mono" => FontFamily::Monospace,
              "sans" => FontFamily::SansSerif,
              _ => return Err(err(n, "an unknown family")),
            });
          },
          Some(("link", v)) => {
            style.link = Some(Rc::from(unescape(&v.replace("%20", " "))));
          },
          _ => return Err(err(n, "an unknown style")),
        }
      }
      p.runs.push(Run {
        text: unescape(body).replace('\n', " "),
        style,
      });
    } else {
      return Err(err(n, "a line that is neither a paragraph nor a run"));
    }
  }
  if paragraphs.is_empty() {
    paragraphs.push(Paragraph::default());
  }
  for p in &mut paragraphs {
    if p.runs.is_empty() {
      p.runs.push(Run::default());
    }
  }
  Ok(RichDocument { paragraphs })
}

#[cfg(test)]
mod tests {
  use dovetail::Color;

  use super::*;

  #[test]
  fn every_style_goes_out_and_back() {
    let mut d = RichDocument::plain("Title\nsome bold\ttab and a link\nitem");
    d.reformat(0..1, |f| {
      f.block = Block::Heading(2);
      f.align = TextAlign::Centre;
    });
    d.reformat(31..32, |f| f.block = Block::Numbered(1));
    d.restyle(11..15, |s| {
      s.bold = true;
      s.italic = true;
      s.size = Some(18.5);
      s.color = Some(Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 });
      s.family = Some(FontFamily::Monospace);
    });
    d.restyle(26..30, |s| {
      s.link = Some(Rc::from("https://example.com/a b\\c"));
      s.underline = true;
      // Two hex digits hold 128/255 exactly.
      s.background = Some(Color { r: 0.0, g: 0.0, b: 1.0, a: 128.0 / 255.0 });
    });
    let text = to_native(&d);
    assert!(text.starts_with("dovetail-rich-text 1\np heading 2 centre\n"));
    let back = from_native(&text).expect("it reads back");
    assert_eq!(back, d);
  }

  #[test]
  fn broken_files_say_where() {
    assert_eq!(from_native("hello").unwrap_err().line, 1);
    let e =
      from_native("dovetail-rich-text 1\np body start\nr q\tx").unwrap_err();
    assert_eq!((e.line, e.reason.as_str()), (3, "an unknown style"));
    assert!(
      from_native("dovetail-rich-text 1\n")
        .unwrap()
        .is_empty()
    );
  }
}
