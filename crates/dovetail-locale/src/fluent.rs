//! A reader for message files in a subset of Fluent's syntax (D0037):
//! messages, placeables with variables and literals, selectors on plural
//! categories and on text, attributes and comments.
//!
//! ```text
//! # A comment.
//! greeting = Hello, { $name }!
//! files = { $count ->
//!     [one] One file
//!    *[other] { $count } files
//! }
//! save = Save
//!     .tooltip = Save the document
//! ```
//!
//! Terms (`-brand`), functions (`NUMBER()`), references to other messages
//! and selects inside selects are refused with an error, so a file written
//! for full Fluent fails loudly. An entry with an error is skipped, and
//! the rest of the file is still read.

use std::collections::HashMap;
use std::fmt;

/// A message file, read.
#[derive(Debug, Default)]
pub(crate) struct Resource {
  pub(crate) messages: HashMap<String, Message>,
}

/// One message: its value and its attributes.
#[derive(Debug)]
pub(crate) struct Message {
  /// The line it starts on, from 1.
  pub(crate) line: usize,
  pub(crate) value: Option<Pattern>,
  pub(crate) attributes: Vec<(String, Pattern)>,
}

impl Message {
  /// The value, or the attribute `name`.
  pub(crate) fn part(
    &self,
    attribute: Option<&str>,
  ) -> Option<&Pattern> {
    match attribute {
      None => self.value.as_ref(),
      Some(name) => self
        .attributes
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, p)| p),
    }
  }
}

/// Text with placeables in it.
pub(crate) type Pattern = Vec<Element>;

/// A piece of a pattern.
#[derive(Debug, PartialEq)]
pub(crate) enum Element {
  Text(String),
  /// `{ $name }`.
  Variable(String),
  /// `{ "text" }` or `{ 42 }`.
  Literal(String),
  /// `{ $name -> [key] ... *[other] ... }`.
  Select {
    variable: String,
    variants: Vec<(Key, Pattern)>,
    default: usize,
  },
}

/// A variant's key: a name, such as a plural category, or a number.
#[derive(Debug, PartialEq)]
pub(crate) enum Key {
  Name(String),
  Number(String),
}

/// Something wrong in a message file, with where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageFileError {
  /// The file, as the messages name it, such as `de`.
  pub file: String,
  /// The line, from 1.
  pub line: usize,
  /// The column, in characters from 1.
  pub column: usize,
  /// What is wrong.
  pub message: String,
}

impl fmt::Display for MessageFileError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    write!(
      f,
      "{}:{}:{}: {}",
      self.file, self.line, self.column, self.message
    )
  }
}

impl std::error::Error for MessageFileError {}

/// True for a character that may start an identifier.
fn starts_id(c: char) -> bool {
  c.is_ascii_alphabetic()
}

/// True for a character that may go on an identifier.
fn in_id(c: char) -> bool {
  c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// Reads `text`, the file named `file`. Entries with errors are left out,
/// and their errors returned.
pub(crate) fn parse(
  file: &str,
  text: &str,
) -> (Resource, Vec<MessageFileError>) {
  let lines: Vec<&str> = text.lines().collect();
  let mut resource = Resource::default();
  let mut errors = Vec::new();
  let error = |line: usize, column: usize, message: String| MessageFileError {
    file: file.to_owned(),
    line: line + 1,
    column: column + 1,
    message,
  };
  let mut i = 0;
  while i < lines.len() {
    let line = lines[i];
    let first = line.chars().next();
    match first {
      None | Some('#') => {
        i += 1;
        continue;
      },
      Some(c) if c.is_whitespace() && line.trim().is_empty() => {
        i += 1;
        continue;
      },
      _ => {},
    }
    // The entry's lines: this one, and those after it that are blank,
    // indented, or close a placeable.
    let start = i;
    i += 1;
    while i < lines.len() {
      let l = lines[i];
      if l.trim().is_empty() || l.starts_with([' ', '\t']) || l.starts_with('}')
      {
        i += 1;
      } else {
        break;
      }
    }
    match first {
      Some('-') => {
        errors.push(error(start, 0, "terms (-name) are not supported".into()));
        continue;
      },
      Some(c) if starts_id(c) => {},
      _ => {
        errors.push(error(
          start,
          0,
          "expected a message, such as `name = text`".into(),
        ));
        continue;
      },
    }
    match entry(&lines[start..i], start) {
      Ok((id, message)) => {
        if resource.messages.contains_key(&id) {
          errors.push(error(start, 0, format!("`{id}` is defined twice")));
        }
        resource.messages.insert(id, message);
      },
      Err((line, column, message)) => errors.push(error(line, column, message)),
    }
  }
  (resource, errors)
}

/// An error's line and column, from 0, and what is wrong.
type Fault = (usize, usize, String);

/// A line of a part: its number and the column its text starts at, both
/// from 0, and the text.
type Line = (usize, usize, String);

/// Reads one entry from its lines; `first` is the first one's number.
fn entry(
  lines: &[&str],
  first: usize,
) -> Result<(String, Message), Fault> {
  let head = lines[0];
  let id: String = head.chars().take_while(|&c| in_id(c)).collect();
  let rest = &head[id.len()..];
  let after = rest.trim_start();
  let Some(value_start) = after.strip_prefix('=') else {
    return Err((
      first,
      id.len() + rest.len() - after.len(),
      format!("expected `=` after `{id}`"),
    ));
  };
  let column = head.len() - value_start.len();
  // The value's lines, then each attribute's.
  let mut parts: Vec<(Option<String>, Vec<Line>)> =
    vec![(None, vec![(first, column, value_start.to_owned())])];
  for (n, line) in lines.iter().enumerate().skip(1) {
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();
    if let Some(attr) = trimmed.strip_prefix('.')
      && attr.starts_with(starts_id)
    {
      let name: String = attr.chars().take_while(|&c| in_id(c)).collect();
      let after = attr[name.len()..].trim_start();
      let Some(value) = after.strip_prefix('=') else {
        return Err((
          first + n,
          indent,
          format!("expected `=` after `.{name}`"),
        ));
      };
      parts.push((
        Some(name),
        vec![(first + n, line.len() - value.len(), value.to_owned())],
      ));
    } else {
      let last = parts.last_mut().expect("the value is first");
      last
        .1
        .push((first + n, indent, (*line).to_owned()));
    }
  }
  let mut message = Message {
    line: first + 1,
    value: None,
    attributes: Vec::new(),
  };
  for (name, part_lines) in parts {
    let pattern = pattern(&part_lines)?;
    match name {
      None if pattern.is_empty() => {},
      None => message.value = Some(pattern),
      Some(name) if pattern.is_empty() => {
        return Err((part_lines[0].0, 0, format!("`.{name}` has no value")));
      },
      Some(name) => message.attributes.push((name, pattern)),
    }
  }
  if message.value.is_none() && message.attributes.is_empty() {
    return Err((first, 0, format!("`{id}` has no value")));
  }
  Ok((id, message))
}

/// A character of a pattern, with its line and column.
type Placed = (char, usize, usize);

/// Joins a part's lines, the first after its `=` and the rest indented,
/// into one text: the indent common to the later lines is taken off, and
/// blank lines at the start and end are dropped.
fn join(lines: &[Line]) -> Vec<Placed> {
  let indent = lines[1..]
    .iter()
    .filter(|(_, _, l)| !l.trim().is_empty() && !l.starts_with('}'))
    .map(|(_, _, l)| l.len() - l.trim_start().len())
    .min()
    .unwrap_or(0);
  let mut out: Vec<Vec<Placed>> = Vec::new();
  for (n, (line, column, text)) in lines.iter().enumerate() {
    let (skip, base) = if n == 0 {
      (text.len() - text.trim_start().len(), *column)
    } else if text.trim().is_empty() {
      (text.len(), 0)
    } else {
      (indent.min(text.len() - text.trim_start().len()), 0)
    };
    let chars = (base + skip..)
      .zip(text[skip..].chars())
      .map(|(col, c)| (c, *line, col))
      .collect();
    out.push(chars);
  }
  while out.first().is_some_and(Vec::is_empty) {
    out.remove(0);
  }
  while out
    .last()
    .is_some_and(|l| l.iter().all(|c| c.0.is_whitespace()))
  {
    out.pop();
  }
  let mut joined = Vec::new();
  for (n, l) in out.into_iter().enumerate() {
    if n > 0 {
      let (line, col) = joined
        .last()
        .map_or((0, 0), |&(_, l, c): &Placed| (l, c + 1));
      joined.push(('\n', line, col));
    }
    joined.extend(l);
  }
  // Trailing spaces on the last line are not part of the text.
  while joined.last().is_some_and(|c| c.0 == ' ') {
    joined.pop();
  }
  joined
}

/// Reads a part's lines as a pattern.
fn pattern(lines: &[Line]) -> Result<Pattern, Fault> {
  let chars = join(lines);
  let mut p = Parser { chars: &chars, at: 0 };
  let pattern = p.pattern(false)?;
  if p.at < chars.len() {
    return Err(p.fault("unexpected `}`"));
  }
  Ok(pattern)
}

struct Parser<'a> {
  chars: &'a [Placed],
  at: usize,
}

impl Parser<'_> {
  fn peek(&self) -> Option<char> {
    self.chars.get(self.at).map(|c| c.0)
  }

  fn fault(
    &self,
    what: &str,
  ) -> Fault {
    let (line, column) = self
      .chars
      .get(self.at)
      .or(self.chars.last())
      .map_or((0, 0), |&(_, l, c)| (l, c));
    (line, column, what.to_owned())
  }

  fn blank(&mut self) {
    while self.peek().is_some_and(char::is_whitespace) {
      self.at += 1;
    }
  }

  fn identifier(&mut self) -> String {
    let mut id = String::new();
    while let Some(c) = self.peek().filter(|&c| in_id(c)) {
      id.push(c);
      self.at += 1;
    }
    id
  }

  /// True when the text from here, after spaces, starts a variant or
  /// closes a select.
  fn at_variant_end(&self) -> bool {
    let mut i = self.at;
    if self.chars.get(i).map(|c| c.0) != Some('\n') {
      return false;
    }
    while self
      .chars
      .get(i)
      .is_some_and(|c| c.0.is_whitespace())
    {
      i += 1;
    }
    matches!(self.chars.get(i).map(|c| c.0), Some('[' | '*' | '}'))
  }

  /// Text and placeables, until the end, a `}`, or (in a variant) the
  /// next variant.
  fn pattern(
    &mut self,
    in_variant: bool,
  ) -> Result<Pattern, Fault> {
    let mut out = Vec::new();
    let mut text = String::new();
    while let Some(c) = self.peek() {
      if c == '}' || (in_variant && self.at_variant_end()) {
        break;
      }
      if c == '{' {
        if !text.is_empty() {
          out.push(Element::Text(std::mem::take(&mut text)));
        }
        self.at += 1;
        out.push(self.placeable(in_variant)?);
      } else {
        text.push(c);
        self.at += 1;
      }
    }
    if in_variant {
      let kept = text.trim_end().len();
      text.truncate(kept);
    }
    if !text.is_empty() {
      out.push(Element::Text(text));
    }
    Ok(out)
  }

  /// After a `{`: an expression and its `}`.
  fn placeable(
    &mut self,
    in_variant: bool,
  ) -> Result<Element, Fault> {
    self.blank();
    let element = match self.peek() {
      Some('$') => {
        self.at += 1;
        let name = self.identifier();
        if name.is_empty() {
          return Err(self.fault("expected a variable's name after `$`"));
        }
        Element::Variable(name)
      },
      Some('"') => Element::Literal(self.string()?),
      Some(c)
        if c.is_ascii_digit()
          || c == '-'
            && self
              .chars
              .get(self.at + 1)
              .is_some_and(|c| c.0.is_ascii_digit()) =>
      {
        Element::Literal(self.number())
      },
      Some('-') => return Err(self.fault("terms (-name) are not supported")),
      Some('{') => {
        return Err(
          self.fault("a placeable inside a placeable is not supported"),
        );
      },
      Some(c) if starts_id(c) => {
        let start = self.at;
        let name = self.identifier();
        let call = self.peek() == Some('(');
        self.at = start;
        return Err(if call {
          self.fault(&format!("functions such as {name}() are not supported"))
        } else {
          self.fault(&format!(
            "references to other messages, such as `{name}`, are not supported"
          ))
        });
      },
      _ => {
        return Err(
          self.fault("expected `$name`, text in quotes, or a number"),
        );
      },
    };
    self.blank();
    if self.peek() == Some('-')
      && self.chars.get(self.at + 1).map(|c| c.0) == Some('>')
    {
      let Element::Variable(variable) = element else {
        return Err(self.fault("only a variable can choose a variant"));
      };
      if in_variant {
        return Err(self.fault("a select inside a select is not supported"));
      }
      self.at += 2;
      return self.select(variable);
    }
    if self.peek() != Some('}') {
      return Err(self.fault("expected `}`"));
    }
    self.at += 1;
    Ok(element)
  }

  /// After `$name ->`: the variants and the select's `}`.
  fn select(
    &mut self,
    variable: String,
  ) -> Result<Element, Fault> {
    let mut variants = Vec::new();
    let mut default = None;
    loop {
      self.blank();
      match self.peek() {
        Some('}') => {
          self.at += 1;
          break;
        },
        Some('*') => {
          if default.is_some() {
            return Err(
              self.fault("a select has only one default, marked `*`"),
            );
          }
          default = Some(variants.len());
          self.at += 1;
        },
        Some('[') => {},
        _ => {
          return Err(
            self.fault("expected a variant, such as `[one] text`, or `}`"),
          );
        },
      }
      if self.peek() != Some('[') {
        return Err(self.fault("expected `[`"));
      }
      self.at += 1;
      self.blank();
      let key = match self.peek() {
        Some(c) if c.is_ascii_digit() || c == '-' => Key::Number(self.number()),
        Some(c) if starts_id(c) => Key::Name(self.identifier()),
        _ => return Err(self.fault("expected a variant's key")),
      };
      self.blank();
      if self.peek() != Some(']') {
        return Err(self.fault("expected `]`"));
      }
      self.at += 1;
      while self.peek() == Some(' ') {
        self.at += 1;
      }
      variants.push((key, self.pattern(true)?));
    }
    let Some(default) = default else {
      return Err(self.fault("a select needs a default variant, marked `*`"));
    };
    Ok(Element::Select { variable, variants, default })
  }

  /// A string literal, with `\"`, `\\` and `\uXXXX` escapes.
  fn string(&mut self) -> Result<String, Fault> {
    self.at += 1;
    let mut out = String::new();
    loop {
      match self.peek() {
        None | Some('\n') => {
          return Err(self.fault("text in quotes has no closing `\"`"));
        },
        Some('"') => {
          self.at += 1;
          return Ok(out);
        },
        Some('\\') => {
          self.at += 1;
          match self.peek() {
            Some(c @ ('"' | '\\')) => {
              out.push(c);
              self.at += 1;
            },
            Some('u') => {
              self.at += 1;
              let hex: String = self.chars[self.at..]
                .iter()
                .take(4)
                .map(|c| c.0)
                .collect();
              let c = u32::from_str_radix(&hex, 16)
                .ok()
                .and_then(char::from_u32);
              let Some(c) = c.filter(|_| hex.len() == 4) else {
                return Err(self.fault("expected four hex digits after `\\u`"));
              };
              out.push(c);
              self.at += 4;
            },
            _ => {
              return Err(
                self.fault("unknown escape; use \\\", \\\\ or \\uXXXX"),
              );
            },
          }
        },
        Some(c) => {
          out.push(c);
          self.at += 1;
        },
      }
    }
  }

  /// A number literal: digits, with an optional `-` and fraction.
  fn number(&mut self) -> String {
    let mut out = String::new();
    while let Some(c) = self.peek().filter(|c| {
      c.is_ascii_digit() || *c == '.' || *c == '-' && out.is_empty()
    }) {
      out.push(c);
      self.at += 1;
    }
    out
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn read(text: &str) -> Resource {
    let (r, errors) = parse("test", text);
    assert!(errors.is_empty(), "{errors:?}");
    r
  }

  fn value<'a>(
    r: &'a Resource,
    id: &str,
  ) -> &'a Pattern {
    r.messages[id].value.as_ref().unwrap()
  }

  fn text(t: &str) -> Element {
    Element::Text(t.to_owned())
  }

  #[test]
  fn messages_placeables_and_attributes_are_read() {
    let r = read(
      "# A comment.\n\
       hello = Hello, { $name }!\n\
       \n\
       save = Save\n    .tooltip = Save the { \"document\" }\n\
       long =\n    First line\n    second line\n\
       number = { 42 } items\n",
    );
    assert_eq!(
      value(&r, "hello"),
      &[
        text("Hello, "),
        Element::Variable("name".into()),
        text("!")
      ]
    );
    assert_eq!(value(&r, "save"), &[text("Save")]);
    assert_eq!(
      r.messages["save"].part(Some("tooltip")).unwrap(),
      &[
        text("Save the "),
        Element::Literal("document".into())
      ]
    );
    assert_eq!(value(&r, "long"), &[text("First line\nsecond line")]);
    assert_eq!(value(&r, "number")[0], Element::Literal("42".into()));
  }

  #[test]
  fn selects_are_read() {
    let r = read(
      "files = { $count ->\n    [0] No files\n    [one] One file\n   *[other] { $count } files\n}\n\
       after = next\n",
    );
    let Element::Select { variable, variants, default } =
      &value(&r, "files")[0]
    else {
      panic!("a select");
    };
    assert_eq!((variable.as_str(), *default), ("count", 2));
    assert_eq!(
      variants[0],
      (Key::Number("0".into()), vec![text("No files")])
    );
    assert_eq!(
      variants[1],
      (Key::Name("one".into()), vec![text("One file")])
    );
    assert_eq!(
      variants[2].1,
      [
        Element::Variable("count".into()),
        text(" files")
      ]
    );
    assert_eq!(value(&r, "after"), &[text("next")]);
  }

  #[test]
  fn what_the_subset_leaves_out_is_refused_with_its_place() {
    let cases = [
      ("-brand = Dovetail", 1, 1, "terms"),
      ("a = { NUMBER($n) }", 1, 7, "functions"),
      ("a = { other }", 1, 7, "references"),
      (
        "a = { $n ->\n   *[x] { $m ->\n *[y] z\n }\n}",
        2,
        14,
        "select inside",
      ),
      ("a = { $n ->\n   [one] x\n}", 3, 1, "default"),
      ("a = text }", 1, 10, "unexpected"),
      ("a = { $n", 1, 8, "expected `}`"),
      ("a b", 1, 3, "expected `=`"),
      ("  indented = x", 1, 1, "expected a message"),
    ];
    for (source, line, column, words) in cases {
      let (_, errors) = parse("de", source);
      let e = errors
        .first()
        .unwrap_or_else(|| panic!("no error for {source:?}"));
      assert!(e.message.contains(words), "{source:?}: {e}");
      assert_eq!((e.line, e.column), (line, column), "{source:?}: {e}");
      assert!(e.to_string().starts_with("de:"), "{e}");
    }
  }

  #[test]
  fn an_entry_with_an_error_does_not_stop_the_rest() {
    let (r, errors) = parse("de", "a = { bad }\nb = good\n");
    assert_eq!(errors.len(), 1);
    assert!(r.messages.contains_key("b") && !r.messages.contains_key("a"));
  }
}
