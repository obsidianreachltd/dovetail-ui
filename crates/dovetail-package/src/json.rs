//! Just enough JSON to read `cargo metadata`.

use std::collections::BTreeMap;

/// A JSON value.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
  /// `null`.
  Null,
  /// `true` or `false`.
  Bool(bool),
  /// A number.
  Number(f64),
  /// A string.
  Text(String),
  /// An array.
  Array(Vec<Json>),
  /// An object.
  Object(BTreeMap<String, Json>),
}

impl Json {
  /// The value at `key`, of an object.
  pub fn get(
    &self,
    key: &str,
  ) -> Option<&Json> {
    match self {
      Json::Object(o) => o.get(key),
      _ => None,
    }
  }

  /// The text, of a string.
  pub fn text(&self) -> Option<&str> {
    match self {
      Json::Text(t) => Some(t),
      _ => None,
    }
  }

  /// The items, of an array.
  pub fn items(&self) -> &[Json] {
    match self {
      Json::Array(a) => a,
      _ => &[],
    }
  }
}

/// Reads JSON text.
///
/// # Errors
///
/// Where the text is not JSON.
pub fn parse(text: &str) -> Result<Json, String> {
  let mut p = Parser { s: text.as_bytes(), at: 0 };
  let v = p.value()?;
  p.space();
  if p.at != p.s.len() {
    return Err(format!("text after the value at {}", p.at));
  }
  Ok(v)
}

struct Parser<'a> {
  s: &'a [u8],
  at: usize,
}

impl Parser<'_> {
  fn space(&mut self) {
    while self
      .s
      .get(self.at)
      .is_some_and(u8::is_ascii_whitespace)
    {
      self.at += 1;
    }
  }

  fn eat(
    &mut self,
    word: &str,
  ) -> bool {
    if self.s[self.at..].starts_with(word.as_bytes()) {
      self.at += word.len();
      true
    } else {
      false
    }
  }

  fn value(&mut self) -> Result<Json, String> {
    self.space();
    let Some(&c) = self.s.get(self.at) else {
      return Err("the text ends early".into());
    };
    match c {
      b'{' => {
        self.at += 1;
        let mut o = BTreeMap::new();
        self.space();
        if self.eat("}") {
          return Ok(Json::Object(o));
        }
        loop {
          self.space();
          let Json::Text(k) = self.value()? else {
            return Err(format!("a key at {}", self.at));
          };
          self.space();
          if !self.eat(":") {
            return Err(format!("a colon at {}", self.at));
          }
          let v = self.value()?;
          o.insert(k, v);
          self.space();
          if self.eat("}") {
            return Ok(Json::Object(o));
          }
          if !self.eat(",") {
            return Err(format!("a comma at {}", self.at));
          }
        }
      },
      b'[' => {
        self.at += 1;
        let mut a = Vec::new();
        self.space();
        if self.eat("]") {
          return Ok(Json::Array(a));
        }
        loop {
          a.push(self.value()?);
          self.space();
          if self.eat("]") {
            return Ok(Json::Array(a));
          }
          if !self.eat(",") {
            return Err(format!("a comma at {}", self.at));
          }
        }
      },
      b'"' => {
        self.at += 1;
        let mut out = String::new();
        loop {
          let &c = self.s.get(self.at).ok_or("a string ends early")?;
          self.at += 1;
          match c {
            b'"' => return Ok(Json::Text(out)),
            b'\\' => {
              let &e = self.s.get(self.at).ok_or("a string ends early")?;
              self.at += 1;
              match e {
                b'n' => out.push('\n'),
                b't' => out.push('\t'),
                b'r' => out.push('\r'),
                b'b' => out.push('\u{8}'),
                b'f' => out.push('\u{c}'),
                b'u' => {
                  let hex = std::str::from_utf8(
                    self
                      .s
                      .get(self.at..self.at + 4)
                      .ok_or("a bad escape")?,
                  )
                  .map_err(|_| "a bad escape")?;
                  self.at += 4;
                  let mut code =
                    u32::from_str_radix(hex, 16).map_err(|_| "a bad escape")?;
                  // A surrogate pair.
                  if (0xD800..0xDC00).contains(&code) && self.eat("\\u") {
                    let low =
                      std::str::from_utf8(&self.s[self.at..self.at + 4])
                        .map_err(|_| "a bad escape")?;
                    self.at += 4;
                    let low = u32::from_str_radix(low, 16)
                      .map_err(|_| "a bad escape")?;
                    code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                  }
                  out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                },
                other => out.push(char::from(other)),
              }
            },
            _ => {
              // The bytes of one character, as they are.
              let start = self.at - 1;
              let len = match c {
                0xF0.. => 4,
                0xE0.. => 3,
                0xC0.. => 2,
                _ => 1,
              };
              self.at = start + len;
              out.push_str(
                std::str::from_utf8(&self.s[start..self.at])
                  .map_err(|_| "bad UTF-8")?,
              );
            },
          }
        }
      },
      b't' if self.eat("true") => Ok(Json::Bool(true)),
      b'f' if self.eat("false") => Ok(Json::Bool(false)),
      b'n' if self.eat("null") => Ok(Json::Null),
      _ => {
        let start = self.at;
        while self
          .s
          .get(self.at)
          .is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(c))
        {
          self.at += 1;
        }
        std::str::from_utf8(&self.s[start..self.at])
          .ok()
          .and_then(|n| n.parse().ok())
          .map(Json::Number)
          .ok_or_else(|| format!("a value at {start}"))
      },
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn values_are_read() {
    let v = parse(r#"{"a": [1, true, null, "xé\n"], "b": {}}"#).unwrap();
    assert_eq!(v.get("a").unwrap().items()[3].text(), Some("xé\n"));
    assert_eq!(v.get("b"), Some(&Json::Object(BTreeMap::new())));
  }
}
