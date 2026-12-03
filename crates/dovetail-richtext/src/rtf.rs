//! RTF in and out (M26, D0031), as word processors put styled text on the
//! clipboard on Windows and macOS.
//!
//! Writing gives fonts for the three families, a colour table, bold,
//! italic, underline, strikethrough, sizes, colours, alignment, links as
//! `HYPERLINK` fields, and list items with their bullet or number as text.
//! Reading takes the same control words, skips the groups it does not
//! know (pictures, styles, document information), and reads `\'hh` and
//! `\u` characters.

use std::rc::Rc;

use dovetail::{Color, FontFamily, TextAlign};
use dovetail_theme::color::to_byte;

use crate::model::{
  Block, Paragraph, ParagraphFormat, RichDocument, Run, RunStyle,
};
use crate::show::bullet;

/// Text as RTF: special characters escaped, and what is not ASCII as
/// `\u` with a `?` for readers that cannot show it.
fn escape(text: &str) -> String {
  let mut out = String::with_capacity(text.len());
  for c in text.chars() {
    match c {
      '\\' | '{' | '}' => {
        out.push('\\');
        out.push(c);
      },
      '\t' => out.push_str("\\tab "),
      c if c.is_ascii() => out.push(c),
      c => {
        let mut units = [0u16; 2];
        for u in c.encode_utf16(&mut units) {
          out.push_str(&format!("\\u{}?", *u as i16));
        }
      },
    }
  }
  out
}

/// Writes `doc` as RTF.
pub(crate) fn to_rtf(doc: &RichDocument) -> String {
  // The colour table: every colour used, after the default at 0.
  let mut colours: Vec<(u8, u8, u8)> = Vec::new();
  let index_of = |c: Color, colours: &mut Vec<(u8, u8, u8)>| -> usize {
    let key = (to_byte(c.r), to_byte(c.g), to_byte(c.b));
    match colours.iter().position(|&k| k == key) {
      Some(i) => i + 1,
      None => {
        colours.push(key);
        colours.len()
      },
    }
  };
  let mut body = String::new();
  let mut numbers: Vec<u32> = Vec::new();
  for p in doc.paragraphs() {
    body.push_str("\\pard\\plain");
    body.push_str(match p.format.align {
      TextAlign::Centre => "\\qc",
      TextAlign::Right | TextAlign::End => "\\qr",
      TextAlign::Left => "\\ql",
      TextAlign::Start => "",
    });
    let heading_size = match p.format.block {
      Block::Heading(n) => Some(
        [32.0, 26.0, 22.0, 19.0, 17.0, 15.0][usize::from(n.clamp(1, 6)) - 1],
      ),
      _ => None,
    };
    match p.format.block {
      Block::Bullet(d) | Block::Numbered(d) => {
        let d = usize::from(d);
        let mark = if let Block::Numbered(_) = p.format.block {
          numbers.resize(d + 1, 0);
          numbers.truncate(d + 1);
          numbers[d] += 1;
          format!("{}.", numbers[d])
        } else {
          numbers.truncate(d);
          bullet(d as u8).to_owned()
        };
        let indent = 360 * (d + 1);
        body.push_str(&format!(
          "\\fi-360\\li{indent}\\ilvl{d}{{\\listtext {}\\tab }}",
          escape(&mark)
        ));
        if let Block::Numbered(_) = p.format.block {
          body.push_str("\\dvnumbered");
        }
      },
      Block::Heading(n) => {
        numbers.clear();
        body.push_str(&format!("\\outlinelevel{}", n.clamp(1, 6) - 1));
      },
      Block::Body => numbers.clear(),
    }
    for run in &p.runs {
      let s = &run.style;
      let mut group = String::from("{");
      group.push_str(match s.family {
        Some(FontFamily::Serif) => "\\f1",
        Some(FontFamily::Monospace) => "\\f2",
        _ => "\\f0",
      });
      if s.bold || heading_size.is_some() {
        group.push_str("\\b");
      }
      if s.italic {
        group.push_str("\\i");
      }
      if s.underline {
        group.push_str("\\ul");
      }
      if s.strikethrough {
        group.push_str("\\strike");
      }
      if let Some(size) = s.size.or(heading_size) {
        // Half-points; a logical pixel is three quarters of a point.
        group.push_str(&format!("\\fs{}", (size * 1.5).round() as u32));
      }
      if let Some(c) = s.color {
        group.push_str(&format!("\\cf{}", index_of(c, &mut colours)));
      }
      if let Some(c) = s.background {
        group.push_str(&format!("\\highlight{}", index_of(c, &mut colours)));
      }
      group.push(' ');
      group.push_str(&escape(&run.text));
      group.push('}');
      match &s.link {
        Some(link) => body.push_str(&format!(
          "{{\\field{{\\*\\fldinst HYPERLINK \"{}\"}}{{\\fldrslt {group}}}}}",
          escape(link).replace('"', "%22")
        )),
        None => body.push_str(&group),
      }
    }
    body.push_str("\\par\n");
  }
  let mut out = String::from(
    "{\\rtf1\\ansi\\ansicpg1252\\deff0\\uc1\n{\\fonttbl{\\f0\\fswiss Arial;}{\\f1\\froman Times New Roman;}{\\f2\\fmodern Courier New;}}\n{\\colortbl;",
  );
  for (r, g, b) in &colours {
    out.push_str(&format!("\\red{r}\\green{g}\\blue{b};"));
  }
  out.push_str("}\n");
  out.push_str(&body);
  out.push('}');
  out
}

/// A piece of RTF.
#[derive(Debug, PartialEq)]
enum Token {
  Open,
  Close,
  /// A control word and its number, if it has one.
  Word(String, Option<i32>),
  /// A control symbol, such as `\*` or `\~`.
  Symbol(char),
  /// A byte from `\'hh`.
  Byte(u8),
  Text(String),
}

fn tokens(rtf: &str) -> Vec<Token> {
  let mut out = Vec::new();
  let b = rtf.as_bytes();
  let mut i = 0;
  let mut text = String::new();
  let flush = |text: &mut String, out: &mut Vec<Token>| {
    if !text.is_empty() {
      out.push(Token::Text(std::mem::take(text)));
    }
  };
  while i < b.len() {
    match b[i] {
      b'{' => {
        flush(&mut text, &mut out);
        out.push(Token::Open);
        i += 1;
      },
      b'}' => {
        flush(&mut text, &mut out);
        out.push(Token::Close);
        i += 1;
      },
      b'\\' => {
        flush(&mut text, &mut out);
        i += 1;
        let Some(&c) = b.get(i) else {
          break;
        };
        if c.is_ascii_alphabetic() {
          let start = i;
          while i < b.len() && b[i].is_ascii_alphabetic() {
            i += 1;
          }
          let word = rtf[start..i].to_owned();
          let num_start = i;
          if i < b.len() && (b[i] == b'-' || b[i].is_ascii_digit()) {
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
              i += 1;
            }
          }
          let number = rtf[num_start..i].parse().ok();
          // One space after a control word belongs to it.
          if i < b.len() && b[i] == b' ' {
            i += 1;
          }
          out.push(Token::Word(word, number));
        } else if c == b'\'' {
          let hex = rtf.get(i + 1..i + 3).unwrap_or("3f");
          out.push(Token::Byte(u8::from_str_radix(hex, 16).unwrap_or(b'?')));
          i += 3;
        } else if c == b'\r' || c == b'\n' {
          out.push(Token::Word("par".into(), None));
          i += 1;
        } else {
          out.push(Token::Symbol(c as char));
          i += 1;
        }
      },
      b'\r' | b'\n' => i += 1,
      _ => {
        let start = i;
        while i < b.len()
          && !matches!(b[i], b'{' | b'}' | b'\\' | b'\r' | b'\n')
        {
          i += 1;
        }
        text.push_str(&rtf[start..i]);
      },
    }
  }
  flush(&mut text, &mut out);
  out
}

/// Windows-1252's characters for bytes 0x80 to 0x9f; the rest are
/// Latin-1.
fn cp1252(byte: u8) -> char {
  const HIGH: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ',
    '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜',
    '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
  ];
  if (0x80..0xa0).contains(&byte) {
    HIGH[usize::from(byte - 0x80)]
  } else {
    char::from(byte)
  }
}

/// The state of a group.
#[derive(Clone, Default)]
struct GroupState {
  style: RunStyle,
  /// Text in this group is not shown: a destination such as a font table.
  skip: bool,
  /// Characters to skip after a `\u`.
  uc: usize,
  /// What this group is, for the tables and fields read specially.
  kind: Kind,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Kind {
  #[default]
  Text,
  FontTable,
  ColourTable,
  FieldInstruction,
  FieldResult,
}

/// Reads RTF into a document, keeping the styles the model has.
pub(crate) fn from_rtf(rtf: &str) -> RichDocument {
  let tokens = tokens(rtf);
  let mut stack: Vec<GroupState> =
    vec![GroupState { uc: 1, ..GroupState::default() }];
  // Fonts by number, as families.
  let mut fonts: Vec<(i32, FontFamily)> = Vec::new();
  let mut font_number: Option<i32> = None;
  let mut colours: Vec<Option<Color>> = Vec::new();
  let mut colour = (0u8, 0u8, 0u8);
  let mut colour_set = false;
  let mut field_instruction = String::new();
  let mut link: Option<Rc<str>> = None;
  let mut paragraphs: Vec<Paragraph> = Vec::new();
  let mut current = Paragraph {
    format: ParagraphFormat::default(),
    runs: Vec::new(),
  };
  let mut skip_chars = 0usize;
  let mut list_level: Option<u8> = None;
  let mut numbered = false;
  let mut heading: Option<u8> = None;
  let mut after_star = false;
  let push_text =
    |current: &mut Paragraph, text: &str, style: &RunStyle| match current
      .runs
      .last_mut()
    {
      Some(last) if last.style == *style => last.text.push_str(text),
      _ => current.runs.push(Run {
        text: text.to_owned(),
        style: style.clone(),
      }),
    };
  for token in tokens {
    let top = stack.len() - 1;
    match token {
      Token::Open => {
        let mut s = stack[top].clone();
        if s.kind == Kind::FieldInstruction
          || s.kind == Kind::FontTable
          || s.kind == Kind::ColourTable
        {
          // Inside a table or instruction, groups stay what they are.
        } else {
          s.kind = Kind::Text;
        }
        stack.push(s);
      },
      Token::Close => {
        let closing = stack.pop().unwrap_or_default();
        if stack.is_empty() {
          break;
        }
        if closing.kind == Kind::FieldInstruction {
          let inst = field_instruction.trim();
          if let Some(rest) = inst.strip_prefix("HYPERLINK") {
            let url = rest.trim().trim_matches('"').replace("%22", "\"");
            link = Some(Rc::from(url));
          }
          field_instruction.clear();
        }
        if closing.kind == Kind::FieldResult {
          link = None;
        }
        if closing.kind == Kind::FontTable {
          font_number = None;
        }
      },
      Token::Symbol('*') => after_star = true,
      Token::Symbol('~') if !stack[top].skip => {
        push_text(&mut current, "\u{A0}", &stack[top].style);
      },
      Token::Symbol(c) => {
        if matches!(c, '\\' | '{' | '}') && !stack[top].skip {
          let mut s = stack[top].style.clone();
          s.link = link.clone().or(s.link);
          push_text(&mut current, &c.to_string(), &s);
        }
      },
      Token::Word(word, n) => {
        let star = std::mem::take(&mut after_star);
        let st = &mut stack[top];
        let on = n != Some(0);
        match word.as_str() {
          "fonttbl" => {
            st.kind = Kind::FontTable;
            st.skip = true;
          },
          "colortbl" => {
            st.kind = Kind::ColourTable;
            st.skip = true;
          },
          "fldinst" => {
            st.kind = Kind::FieldInstruction;
            st.skip = true;
          },
          "fldrslt" => st.kind = Kind::FieldResult,
          "listtext" | "pntext" | "pict" | "stylesheet" | "info" | "header"
          | "footer" | "object" | "themedata" | "colorschememapping"
          | "latentstyles" | "datastore" | "xmlnstbl" | "listtable"
          | "listoverridetable" | "rsidtbl" | "generator" | "mmathPr" => {
            st.skip = true;
          },
          _ if star => st.skip = true,
          "f" if st.kind == Kind::FontTable => font_number = n,
          "froman" | "fswiss" | "fmodern" | "fnil" | "fscript" | "fdecor"
          | "ftech" | "fbidi"
            if st.kind == Kind::FontTable =>
          {
            if let Some(f) = font_number {
              let family = match word.as_str() {
                "froman" => FontFamily::Serif,
                "fmodern" => FontFamily::Monospace,
                _ => FontFamily::SansSerif,
              };
              fonts.push((f, family));
            }
          },
          "red" => {
            colour.0 = n.unwrap_or(0).clamp(0, 255) as u8;
            colour_set = true;
          },
          "green" => {
            colour.1 = n.unwrap_or(0).clamp(0, 255) as u8;
            colour_set = true;
          },
          "blue" => {
            colour.2 = n.unwrap_or(0).clamp(0, 255) as u8;
            colour_set = true;
          },
          "b" => st.style.bold = on,
          "i" => st.style.italic = on,
          "ul" => st.style.underline = on,
          "ulnone" => st.style.underline = false,
          "strike" | "striked" => st.style.strikethrough = on,
          "fs" => st.style.size = n.map(|h| h as f32 / 1.5),
          "f" => {
            st.style.family = fonts
              .iter()
              .find(|(f, _)| Some(*f) == n)
              .map(|(_, fam)| *fam)
              .filter(|fam| *fam != FontFamily::SansSerif);
          },
          "cf" => {
            st.style.color =
              n.and_then(|i| colours.get(i as usize).copied().flatten());
          },
          "highlight" | "cb" | "chcbpat" => {
            st.style.background =
              n.and_then(|i| colours.get(i as usize).copied().flatten());
          },
          "plain" => {
            st.style = RunStyle {
              link: st.style.link.clone(),
              ..RunStyle::default()
            };
          },
          "uc" => st.uc = n.unwrap_or(1).max(0) as usize,
          "u" => {
            if !st.skip {
              let code = n.unwrap_or(0);
              let code = if code < 0 { code + 65536 } else { code } as u32;
              let c = char::from_u32(code).unwrap_or('\u{FFFD}');
              let mut s = st.style.clone();
              s.link = link.clone();
              let uc = st.uc;
              push_text(&mut current, &c.to_string(), &s);
              skip_chars = uc;
            }
          },
          "tab" if !st.skip => {
            let s = st.style.clone();
            push_text(&mut current, "\t", &s);
          },
          "line" if !st.skip => {
            let s = st.style.clone();
            push_text(&mut current, " ", &s);
          },
          "pard" => {
            current.format = ParagraphFormat::default();
            list_level = None;
            numbered = false;
            heading = None;
          },
          "ql" => current.format.align = TextAlign::Left,
          "qr" => current.format.align = TextAlign::Right,
          "qc" => current.format.align = TextAlign::Centre,
          "qj" => current.format.align = TextAlign::Start,
          "ilvl" => list_level = Some(n.unwrap_or(0).clamp(0, 8) as u8),
          "ls" | "pnlvlblt" => list_level = list_level.or(Some(0)),
          "pnlvlbody" | "dvnumbered" => {
            numbered = true;
            list_level = list_level.or(Some(0));
          },
          "outlinelevel" => {
            heading = Some((n.unwrap_or(0).clamp(0, 5) + 1) as u8)
          },
          "par" | "sect" | "page" => {
            current.format.block = match (heading, list_level) {
              (Some(h), _) => Block::Heading(h),
              (None, Some(d)) if numbered => Block::Numbered(d),
              (None, Some(d)) => Block::Bullet(d),
              _ => Block::Body,
            };
            let format = current.format;
            let mut finished = std::mem::replace(
              &mut current,
              Paragraph { format, runs: Vec::new() },
            );
            if finished.runs.is_empty() {
              finished.runs.push(Run::default());
            }
            // A heading's size and weight come from its block.
            if let Block::Heading(_) = finished.format.block {
              for r in &mut finished.runs {
                r.style.bold = false;
                r.style.size = None;
              }
            }
            paragraphs.push(finished);
          },
          _ => {},
        }
      },
      Token::Byte(byte) => {
        if skip_chars > 0 {
          skip_chars -= 1;
          continue;
        }
        if !stack[top].skip {
          let mut s = stack[top].style.clone();
          s.link = link.clone().or(s.link);
          push_text(&mut current, &cp1252(byte).to_string(), &s);
        }
      },
      Token::Text(text) => {
        let st = &stack[top];
        let mut text = text.as_str();
        while skip_chars > 0 && !text.is_empty() {
          let c = text.chars().next().unwrap_or(' ');
          text = &text[c.len_utf8()..];
          skip_chars -= 1;
        }
        match st.kind {
          Kind::ColourTable => {
            // Each `;` ends an entry; one with no colour words is the
            // default.
            for _ in text.matches(';') {
              colours.push(colour_set.then(|| Color {
                r: f32::from(colour.0) / 255.0,
                g: f32::from(colour.1) / 255.0,
                b: f32::from(colour.2) / 255.0,
                a: 1.0,
              }));
              colour = (0, 0, 0);
              colour_set = false;
            }
          },
          Kind::FieldInstruction => field_instruction.push_str(text),
          _ if st.skip || text.is_empty() => {},
          _ => {
            let mut s = st.style.clone();
            s.link = link.clone().or(s.link);
            push_text(&mut current, text, &s);
          },
        }
      },
    }
  }
  if !current.runs.is_empty() {
    paragraphs.push(current);
  }
  for p in &mut paragraphs {
    p.runs.retain(|r| !r.text.is_empty());
    if p.runs.is_empty() {
      p.runs.push(Run::default());
    }
  }
  if paragraphs.is_empty() {
    paragraphs.push(Paragraph::default());
  }
  RichDocument { paragraphs }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn written_rtf_reads_back_the_same() {
    let mut d = RichDocument::plain(
      "Title\nPlain bold italic under struck code café link\none\ntwo",
    );
    d.reformat(0..1, |f| f.block = Block::Heading(2));
    d.reformat(6..7, |f| f.align = TextAlign::Centre);
    d.restyle(12..16, |s| s.bold = true);
    d.restyle(17..23, |s| s.italic = true);
    d.restyle(24..29, |s| s.underline = true);
    d.restyle(30..36, |s| s.strikethrough = true);
    d.restyle(37..41, |s| s.family = Some(FontFamily::Monospace));
    d.restyle(42..47, |s| {
      s.color = Some(Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 });
      s.size = Some(20.0);
    });
    d.restyle(48..52, |s| s.link = Some(Rc::from("https://example.com/")));
    d.reformat(53..56, |f| f.block = Block::Bullet(0));
    d.reformat(57..60, |f| f.block = Block::Numbered(1));
    let rtf = to_rtf(&d);
    assert!(rtf.starts_with("{\\rtf1"));
    assert!(rtf.contains("caf\\u233?"), "{rtf}");
    assert_eq!(from_rtf(&rtf), d, "{rtf}");
  }

  #[test]
  fn rtf_from_a_word_processor_keeps_what_the_model_has() {
    let rtf = r"{\rtf1\ansi\ansicpg1252\deff0{\fonttbl{\f0\fnil Calibri;}{\f1\fmodern Consolas;}}{\colortbl ;\red0\green0\blue255;}{\*\generator Riched20}\viewkind4\uc1
\pard\sa200\sl276\slmult1\qc\b Hello\b0  \i w\'f6rld\i0 \u8364?\par
\pard\f1 code \cf1 blue\cf0\f0  {\*\unknown skipped}\'93quoted\'94\par
}";
    let d = from_rtf(rtf);
    let texts: Vec<String> = d.paragraphs().iter().map(|p| p.text()).collect();
    assert_eq!(texts, ["Hello wörld€", "code blue “quoted”"]);
    assert_eq!(d.paragraphs()[0].format.align, TextAlign::Centre);
    assert!(d.paragraphs()[0].runs[0].style.bold);
    assert!(d.paragraphs()[0].runs[2].style.italic);
    let code = &d.paragraphs()[1].runs[0];
    assert_eq!(code.style.family, Some(FontFamily::Monospace));
    let blue = d.paragraphs()[1]
      .runs
      .iter()
      .find(|r| r.text == "blue")
      .expect("blue");
    assert_eq!(blue.style.color.map(|c| c.b), Some(1.0));
  }
}
