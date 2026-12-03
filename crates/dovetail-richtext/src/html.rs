//! HTML in and out (M26, D0031), as the clipboard carries styled text
//! between applications.
//!
//! Writing gives headings, paragraphs, lists, and `b`, `i`, `u`, `s`, `a`,
//! `code` and `span` with a style for colours, sizes and families.
//! Reading takes the same, and the forms browsers and word processors put
//! on the clipboard: `strong`, `em`, `del`, `font`, `div`, `br`, and the
//! `font-weight`, `font-style`, `text-decoration`, `color`,
//! `background-color`, `font-size`, `font-family` and `text-align` of a
//! `style`. Everything else is dropped; what is in it is kept as text.

use std::rc::Rc;

use dovetail::{Color, FontFamily, TextAlign};
use dovetail_theme::color::{parse_hex, to_byte};

use crate::model::{
  Block, Paragraph, ParagraphFormat, RichDocument, Run, RunStyle,
};

fn escape(text: &str) -> String {
  text
    .replace('&', "&amp;")
    .replace('<', "&lt;")
    .replace('>', "&gt;")
    .replace('"', "&quot;")
}

fn css_colour(c: Color) -> String {
  if to_byte(c.a) == 255 {
    format!(
      "#{:02x}{:02x}{:02x}",
      to_byte(c.r),
      to_byte(c.g),
      to_byte(c.b)
    )
  } else {
    format!(
      "rgba({},{},{},{:.3})",
      to_byte(c.r),
      to_byte(c.g),
      to_byte(c.b),
      c.a
    )
  }
}

/// A run as HTML.
fn run_html(run: &Run) -> String {
  let s = &run.style;
  let mut text = escape(&run.text);
  let mut css = Vec::new();
  if let Some(c) = s.color {
    css.push(format!("color:{}", css_colour(c)));
  }
  if let Some(c) = s.background {
    css.push(format!("background-color:{}", css_colour(c)));
  }
  if let Some(size) = s.size {
    css.push(format!("font-size:{size}px"));
  }
  match s.family {
    Some(FontFamily::Serif) => css.push("font-family:serif".into()),
    Some(FontFamily::SansSerif) => css.push("font-family:sans-serif".into()),
    Some(FontFamily::Monospace) | None => {},
  }
  if !css.is_empty() {
    text = format!("<span style=\"{}\">{text}</span>", css.join(";"));
  }
  if s.family == Some(FontFamily::Monospace) {
    text = format!("<code>{text}</code>");
  }
  for (on, tag) in [
    (s.strikethrough, "s"),
    (s.underline, "u"),
    (s.italic, "i"),
    (s.bold, "b"),
  ] {
    if on {
      text = format!("<{tag}>{text}</{tag}>");
    }
  }
  if let Some(link) = &s.link {
    text = format!("<a href=\"{}\">{text}</a>", escape(link));
  }
  text
}

/// Writes `doc` as an HTML fragment.
pub(crate) fn to_html(doc: &RichDocument) -> String {
  let mut out = String::new();
  // The lists open now, outermost first, each numbered or not.
  let mut lists: Vec<bool> = Vec::new();
  for p in doc.paragraphs() {
    let block = p.format.block;
    let (depth, numbered) = match block {
      Block::Bullet(d) => (Some(usize::from(d)), false),
      Block::Numbered(d) => (Some(usize::from(d)), true),
      _ => (None, false),
    };
    let want = depth.map_or(0, |d| d + 1);
    while lists.len() > want
      || (lists.len() == want && want > 0 && lists[want - 1] != numbered)
    {
      let numbered = lists.pop().unwrap_or(false);
      out.push_str(if numbered { "</ol>" } else { "</ul>" });
    }
    while lists.len() < want {
      let is_last = lists.len() + 1 == want;
      let n = is_last && numbered;
      out.push_str(if n { "<ol>" } else { "<ul>" });
      lists.push(n);
    }
    let align = match p.format.align {
      TextAlign::Centre => " style=\"text-align:center\"",
      TextAlign::Right => " style=\"text-align:right\"",
      TextAlign::Left => " style=\"text-align:left\"",
      TextAlign::End => " style=\"text-align:end\"",
      TextAlign::Start => "",
    };
    let tag = match block {
      Block::Heading(n) => format!("h{}", n.clamp(1, 6)),
      Block::Bullet(_) | Block::Numbered(_) => "li".into(),
      Block::Body => "p".into(),
    };
    out.push_str(&format!("<{tag}{align}>"));
    for run in &p.runs {
      out.push_str(&run_html(run));
    }
    if p.is_empty() {
      out.push_str("<br>");
    }
    out.push_str(&format!("</{tag}>"));
  }
  while let Some(numbered) = lists.pop() {
    out.push_str(if numbered { "</ol>" } else { "</ul>" });
  }
  out
}

/// A piece of HTML.
#[derive(Debug, PartialEq)]
enum Token {
  /// A start tag: its name in lower case, and its attributes.
  Start(String, Vec<(String, String)>),
  /// An end tag.
  End(String),
  /// Text, with its entities read.
  Text(String),
}

/// Reads `&amp;`, `&#38;` and `&#x26;` and the like.
fn entities(text: &str) -> String {
  let mut out = String::with_capacity(text.len());
  let mut rest = text;
  while let Some(at) = rest.find('&') {
    out.push_str(&rest[..at]);
    rest = &rest[at..];
    let Some(end) = rest[..rest.len().min(12)].find(';') else {
      out.push('&');
      rest = &rest[1..];
      continue;
    };
    let name = &rest[1..end];
    let c = match name {
      "amp" => Some('&'),
      "lt" => Some('<'),
      "gt" => Some('>'),
      "quot" => Some('"'),
      "apos" => Some('\''),
      "nbsp" => Some('\u{A0}'),
      "ndash" => Some('–'),
      "mdash" => Some('—'),
      "lsquo" => Some('‘'),
      "rsquo" => Some('’'),
      "ldquo" => Some('“'),
      "rdquo" => Some('”'),
      "hellip" => Some('…'),
      "copy" => Some('©'),
      _ => name
        .strip_prefix("#x")
        .or_else(|| name.strip_prefix("#X"))
        .and_then(|h| u32::from_str_radix(h, 16).ok())
        .or_else(|| {
          name
            .strip_prefix('#')
            .and_then(|d| d.parse().ok())
        })
        .and_then(char::from_u32),
    };
    match c {
      Some(c) => {
        out.push(c);
        rest = &rest[end + 1..];
      },
      None => {
        out.push('&');
        rest = &rest[1..];
      },
    }
  }
  out.push_str(rest);
  out
}

/// Splits HTML into tags and text. Comments, `<!doctype>` and the
/// contents of `script`, `style`, `head` and `title` are left out.
fn tokens(html: &str) -> Vec<Token> {
  let mut out = Vec::new();
  let mut rest = html;
  let mut skip_until: Option<String> = None;
  while !rest.is_empty() {
    if let Some(stripped) = rest.strip_prefix("<!--") {
      rest = stripped
        .find("-->")
        .map_or("", |e| &stripped[e + 3..]);
      continue;
    }
    if rest.starts_with('<') {
      let Some(end) = rest.find('>') else {
        break;
      };
      let inside = &rest[1..end];
      rest = &rest[end + 1..];
      if inside.starts_with('!') || inside.starts_with('?') {
        continue;
      }
      if let Some(name) = inside.strip_prefix('/') {
        let name = name.trim().to_ascii_lowercase();
        if skip_until.as_deref() == Some(name.as_str()) {
          skip_until = None;
        } else if skip_until.is_none() {
          out.push(Token::End(name));
        }
        continue;
      }
      if skip_until.is_some() {
        continue;
      }
      let inside = inside.trim_end_matches('/');
      let name_end = inside
        .find(|c: char| c.is_whitespace())
        .unwrap_or(inside.len());
      let name = inside[..name_end].to_ascii_lowercase();
      if matches!(name.as_str(), "script" | "style" | "head" | "title") {
        skip_until = Some(name);
        continue;
      }
      out.push(Token::Start(name, attributes(&inside[name_end..])));
      continue;
    }
    let end = rest.find('<').unwrap_or(rest.len());
    if skip_until.is_none() {
      out.push(Token::Text(entities(&rest[..end])));
    }
    rest = &rest[end..];
  }
  out
}

/// A tag's attributes, with names in lower case.
fn attributes(text: &str) -> Vec<(String, String)> {
  let mut out = Vec::new();
  let mut rest = text.trim();
  while !rest.is_empty() {
    let name_end = rest
      .find(|c: char| c == '=' || c.is_whitespace())
      .unwrap_or(rest.len());
    let name = rest[..name_end].to_ascii_lowercase();
    rest = rest[name_end..].trim_start();
    let value = if let Some(after) = rest.strip_prefix('=') {
      let after = after.trim_start();
      let (v, next) = match after.chars().next() {
        Some(q @ ('"' | '\'')) => {
          let close = after[1..].find(q).map_or(after.len(), |e| e + 1);
          (
            &after[1..close.min(after.len())],
            &after[(close + 1).min(after.len())..],
          )
        },
        _ => {
          let e = after
            .find(char::is_whitespace)
            .unwrap_or(after.len());
          (&after[..e], &after[e..])
        },
      };
      rest = next.trim_start();
      entities(v)
    } else {
      String::new()
    };
    if !name.is_empty() {
      out.push((name, value));
    }
  }
  out
}

/// A CSS colour: `#rgb`, `#rrggbb`, `rgb()`, `rgba()`, or a few names.
fn colour(value: &str) -> Option<Color> {
  let v = value.trim().to_ascii_lowercase();
  if v.starts_with('#') {
    return parse_hex(&v);
  }
  if let Some(inner) = v
    .strip_prefix("rgba(")
    .or_else(|| v.strip_prefix("rgb("))
    .and_then(|r| r.strip_suffix(')'))
  {
    let parts: Vec<f32> = inner
      .split([',', ' ', '/'])
      .filter(|p| !p.is_empty())
      .filter_map(|p| p.trim().trim_end_matches('%').parse().ok())
      .collect();
    if parts.len() >= 3 {
      return Some(Color {
        r: parts[0] / 255.0,
        g: parts[1] / 255.0,
        b: parts[2] / 255.0,
        a: parts
          .get(3)
          .copied()
          .unwrap_or(1.0)
          .clamp(0.0, 1.0),
      });
    }
    return None;
  }
  let hex = match v.as_str() {
    "black" => 0x000000,
    "white" => 0xffffff,
    "red" => 0xff0000,
    "green" => 0x008000,
    "blue" => 0x0000ff,
    "yellow" => 0xffff00,
    "gray" | "grey" => 0x808080,
    "orange" => 0xffa500,
    "purple" => 0x800080,
    _ => return None,
  };
  parse_hex(&format!("#{hex:06x}"))
}

/// A CSS length as logical pixels: `px`, `pt` and `em`.
fn length(
  value: &str,
  base: f32,
) -> Option<f32> {
  let v = value.trim();
  if let Some(n) = v.strip_suffix("px") {
    return n.trim().parse().ok();
  }
  if let Some(n) = v.strip_suffix("pt") {
    return n
      .trim()
      .parse::<f32>()
      .ok()
      .map(|p| p * 4.0 / 3.0);
  }
  if let Some(n) = v.strip_suffix("em") {
    return n.trim().parse::<f32>().ok().map(|e| e * base);
  }
  None
}

/// What a `style` attribute changes in a run's style, and the alignment
/// it asks for.
fn apply_css(
  css: &str,
  style: &mut RunStyle,
  align: &mut Option<TextAlign>,
) {
  for decl in css.split(';') {
    let Some((name, value)) = decl.split_once(':') else {
      continue;
    };
    let name = name.trim().to_ascii_lowercase();
    let value = value.trim().to_ascii_lowercase();
    match name.as_str() {
      "font-weight" => {
        style.bold = value == "bold"
          || value == "bolder"
          || value.parse::<u32>().is_ok_and(|w| w >= 600);
      },
      "font-style" => style.italic = value == "italic" || value == "oblique",
      "text-decoration" | "text-decoration-line" => {
        style.underline = value.contains("underline");
        style.strikethrough = value.contains("line-through");
      },
      "color" => style.color = colour(&value).or(style.color),
      "background-color" | "background" => {
        style.background = colour(&value)
          .filter(|c| c.a > 0.0)
          .or(style.background);
      },
      "font-size" => style.size = length(&value, 16.0).or(style.size),
      "font-family" => {
        style.family = if value.contains("mono")
          || value.contains("courier")
          || value.contains("consolas")
        {
          Some(FontFamily::Monospace)
        } else if value.contains("sans")
          || value.contains("arial")
          || value.contains("helvetica")
          || value.contains("segoe")
        {
          Some(FontFamily::SansSerif)
        } else if value.contains("serif")
          || value.contains("times")
          || value.contains("georgia")
        {
          Some(FontFamily::Serif)
        } else {
          style.family
        };
      },
      "text-align" => {
        *align = match value.as_str() {
          "center" => Some(TextAlign::Centre),
          "right" => Some(TextAlign::Right),
          "left" => Some(TextAlign::Left),
          "end" => Some(TextAlign::End),
          "start" | "justify" => Some(TextAlign::Start),
          _ => *align,
        };
      },
      _ => {},
    }
  }
}

/// Tags that start a new paragraph.
fn is_block(tag: &str) -> bool {
  matches!(
    tag,
    "p"
      | "div"
      | "h1"
      | "h2"
      | "h3"
      | "h4"
      | "h5"
      | "h6"
      | "li"
      | "ul"
      | "ol"
      | "blockquote"
      | "pre"
      | "tr"
      | "table"
      | "section"
      | "article"
      | "header"
      | "footer"
  )
}

/// Reads HTML into a document, keeping the styles the model has.
pub(crate) fn from_html(html: &str) -> RichDocument {
  let mut paragraphs: Vec<Paragraph> = Vec::new();
  let mut current: Option<Paragraph> = None;
  // The open inline elements: their tag and the style inside them.
  let mut styles: Vec<(String, RunStyle)> =
    vec![(String::new(), RunStyle::default())];
  // The open lists: numbered or not.
  let mut lists: Vec<bool> = Vec::new();
  let mut block = Block::Body;
  let mut align = TextAlign::Start;
  let mut pre = 0usize;
  // Whether the last text ended with a space, to fold spaces.
  let mut space = true;
  let finish = |current: &mut Option<Paragraph>, out: &mut Vec<Paragraph>| {
    if let Some(mut p) = current.take() {
      // Spaces at the end are dropped.
      if let Some(last) = p.runs.last_mut() {
        let t = last.text.trim_end().len();
        last.text.truncate(t);
      }
      p.runs.retain(|r| !r.text.is_empty());
      if p.runs.is_empty() {
        p.runs.push(Run::default());
      }
      out.push(p);
    }
  };
  for token in tokens(html) {
    match token {
      Token::Start(tag, attrs) => {
        if is_block(&tag) {
          finish(&mut current, &mut paragraphs);
          space = true;
          match tag.as_str() {
            "ul" => lists.push(false),
            "ol" => lists.push(true),
            "pre" => pre += 1,
            _ => {},
          }
          block = match tag.as_str() {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
              Block::Heading(tag.as_bytes()[1] - b'0')
            },
            "li" => {
              let depth = lists.len().saturating_sub(1).min(8) as u8;
              if lists.last() == Some(&true) {
                Block::Numbered(depth)
              } else {
                Block::Bullet(depth)
              }
            },
            _ => block,
          };
          align = TextAlign::Start;
          if let Some((_, css)) = attrs.iter().find(|(n, _)| n == "style") {
            let mut ignore = RunStyle::default();
            let mut a = None;
            apply_css(css, &mut ignore, &mut a);
            align = a.unwrap_or(align);
          }
          if let Some((_, a)) = attrs.iter().find(|(n, _)| n == "align") {
            align = match a.to_ascii_lowercase().as_str() {
              "center" => TextAlign::Centre,
              "right" => TextAlign::Right,
              _ => align,
            };
          }
          if matches!(
            tag.as_str(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "pre"
          ) {
            let mut s = styles
              .last()
              .map(|x| x.1.clone())
              .unwrap_or_default();
            if tag == "pre" {
              s.family = Some(FontFamily::Monospace);
            }
            styles.push((tag, s));
          }
          continue;
        }
        if tag == "br" {
          // A line break inside a paragraph starts a new one with its
          // format.
          let format = current
            .as_ref()
            .map_or(ParagraphFormat { block, align }, |p| p.format);
          finish(&mut current, &mut paragraphs);
          current = Some(Paragraph { format, runs: Vec::new() });
          space = true;
          continue;
        }
        if matches!(tag.as_str(), "img" | "hr" | "input" | "meta" | "link") {
          continue;
        }
        let mut s = styles
          .last()
          .map(|x| x.1.clone())
          .unwrap_or_default();
        let mut ignore = None;
        match tag.as_str() {
          "b" | "strong" => s.bold = true,
          "i" | "em" | "cite" | "var" => s.italic = true,
          "u" | "ins" => s.underline = true,
          "s" | "strike" | "del" => s.strikethrough = true,
          "code" | "tt" | "kbd" | "samp" => {
            s.family = Some(FontFamily::Monospace)
          },
          "a" => {
            if let Some((_, href)) = attrs.iter().find(|(n, _)| n == "href") {
              s.link = Some(Rc::from(href.as_str()));
            }
          },
          "font" => {
            if let Some((_, c)) = attrs.iter().find(|(n, _)| n == "color") {
              s.color = colour(c).or(s.color);
            }
          },
          _ => {},
        }
        if let Some((_, css)) = attrs.iter().find(|(n, _)| n == "style") {
          apply_css(css, &mut s, &mut ignore);
        }
        styles.push((tag, s));
      },
      Token::End(tag) => {
        if is_block(&tag) {
          finish(&mut current, &mut paragraphs);
          space = true;
          match tag.as_str() {
            "ul" | "ol" => {
              lists.pop();
            },
            "pre" => pre = pre.saturating_sub(1),
            _ => {},
          }
          if matches!(
            tag.as_str(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "pre"
          ) && let Some(i) = styles.iter().rposition(|(t, _)| *t == tag)
          {
            styles.truncate(i.max(1));
          }
          block = match lists.last() {
            Some(&n) if tag == "li" => {
              let depth = lists.len().saturating_sub(1).min(8) as u8;
              if n {
                Block::Numbered(depth)
              } else {
                Block::Bullet(depth)
              }
            },
            _ => Block::Body,
          };
          continue;
        }
        if let Some(i) = styles.iter().rposition(|(t, _)| *t == tag) {
          styles.truncate(i.max(1));
        }
      },
      Token::Text(text) => {
        let text = if pre > 0 {
          text
        } else {
          // Runs of spaces and line breaks are one space.
          let mut folded = String::with_capacity(text.len());
          for c in text.chars() {
            if c.is_whitespace() && c != '\u{A0}' {
              if !space {
                folded.push(' ');
                space = true;
              }
            } else {
              folded.push(if c == '\u{A0}' { ' ' } else { c });
              space = false;
            }
          }
          folded
        };
        if text.is_empty() {
          continue;
        }
        let style = styles
          .last()
          .map(|x| x.1.clone())
          .unwrap_or_default();
        let format = current
          .as_ref()
          .map_or(ParagraphFormat { block, align }, |p| p.format);
        // Text in `pre` keeps its lines as paragraphs.
        for (k, line) in text.split('\n').enumerate() {
          if k > 0 {
            finish(&mut current, &mut paragraphs);
          }
          current
            .get_or_insert_with(|| Paragraph { format, runs: Vec::new() })
            .runs
            .push(Run {
              text: line.to_owned(),
              style: style.clone(),
            });
        }
      },
    }
  }
  finish(&mut current, &mut paragraphs);
  // Paragraphs with only spaces are dropped; runs of the same style are
  // joined.
  paragraphs.retain(|p| !p.text().trim().is_empty() || p.runs.len() > 1);
  for p in &mut paragraphs {
    let mut runs: Vec<Run> = Vec::new();
    for r in p.runs.drain(..) {
      match runs.last_mut() {
        Some(last) if last.style == r.style => last.text.push_str(&r.text),
        _ => runs.push(r),
      }
    }
    if let Some(first) = runs.first_mut() {
      let t = first.text.trim_start().to_owned();
      first.text = t;
    }
    runs.retain(|r| !r.text.is_empty());
    if runs.is_empty() {
      runs.push(Run::default());
    }
    p.runs = runs;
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
  fn html_from_a_browser_keeps_the_styles_the_model_has() {
    let html = r#"<html><head><style>p{}</style></head><body>
      <!--StartFragment--><h2>Release notes</h2>
      <p style="text-align:center">Now <strong>faster</strong>, <em>smaller</em> &amp; <span style="color: rgb(255, 0, 0); font-weight: 700">red bold</span>.</p>
      <ul><li>One <a href="https://example.com/x?a=1&amp;b=2">link</a></li><li>Two<ol><li>nested</li></ol></li></ul>
      <p>Line<br>break &nbsp;and&#160;spaces &#x263A;</p><!--EndFragment--></body></html>"#;
    let d = from_html(html);
    let texts: Vec<String> = d.paragraphs().iter().map(|p| p.text()).collect();
    assert_eq!(
      texts,
      [
        "Release notes",
        "Now faster, smaller & red bold.",
        "One link",
        "Two",
        "nested",
        "Line",
        "break  and spaces ☺"
      ]
    );
    let blocks: Vec<Block> = d
      .paragraphs()
      .iter()
      .map(|p| p.format.block)
      .collect();
    assert_eq!(
      blocks,
      [
        Block::Heading(2),
        Block::Body,
        Block::Bullet(0),
        Block::Bullet(0),
        Block::Numbered(1),
        Block::Body,
        Block::Body
      ]
    );
    assert_eq!(d.paragraphs()[1].format.align, TextAlign::Centre);
    let p = &d.paragraphs()[1];
    assert!(p.runs[1].style.bold);
    assert!(p.runs[3].style.italic);
    let red = p
      .runs
      .iter()
      .find(|r| r.text == "red bold")
      .expect("the span");
    assert!(red.style.bold);
    assert_eq!(red.style.color.map(|c| (c.r, c.g)), Some((1.0, 0.0)));
    let link = &d.paragraphs()[2].runs[1];
    assert_eq!(
      link.style.link.as_deref(),
      Some("https://example.com/x?a=1&b=2")
    );
  }

  #[test]
  fn written_html_reads_back_the_same() {
    let mut d = RichDocument::plain(
      "Title\nPlain bold italic under struck code link\none\ntwo\nthree",
    );
    d.reformat(0..1, |f| f.block = Block::Heading(1));
    d.reformat(6..7, |f| f.align = TextAlign::Right);
    d.restyle(12..16, |s| s.bold = true);
    d.restyle(17..23, |s| s.italic = true);
    d.restyle(24..29, |s| s.underline = true);
    d.restyle(30..36, |s| s.strikethrough = true);
    d.restyle(37..41, |s| s.family = Some(FontFamily::Monospace));
    d.restyle(42..46, |s| {
      s.link = Some(Rc::from("https://example.com/?q=\"x\""));
      s.color = Some(Color { r: 0.0, g: 0.0, b: 1.0, a: 1.0 });
      s.size = Some(20.0);
    });
    d.reformat(47..50, |f| f.block = Block::Bullet(0));
    d.reformat(51..54, |f| f.block = Block::Numbered(1));
    d.reformat(55..60, |f| f.block = Block::Bullet(0));
    let html = to_html(&d);
    assert_eq!(from_html(&html), d, "{html}");
  }
}
