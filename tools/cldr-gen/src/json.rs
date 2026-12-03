//! A small JSON reader, enough for CLDR's files. Objects keep their keys
//! in the order the file has them.

/// A JSON value.
#[derive(Debug)]
pub(crate) enum Json {
  Null,
  Bool,
  /// A number, as written.
  Number(String),
  Text(String),
  List(Vec<Json>),
  Object(Vec<(String, Json)>),
}

impl Json {
  /// The value at `key`, when this is an object that has it.
  pub(crate) fn get(
    &self,
    key: &str,
  ) -> Option<&Json> {
    match self {
      Json::Object(fields) => fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v),
      _ => None,
    }
  }

  /// The value at a path of keys.
  pub(crate) fn at(
    &self,
    path: &[&str],
  ) -> Option<&Json> {
    path.iter().try_fold(self, |v, k| v.get(k))
  }

  /// The text, when this is text.
  pub(crate) fn text(&self) -> Option<&str> {
    match self {
      Json::Text(t) => Some(t),
      Json::Number(n) => Some(n),
      _ => None,
    }
  }

  /// The fields, when this is an object.
  pub(crate) fn fields(&self) -> &[(String, Json)] {
    match self {
      Json::Object(fields) => fields,
      _ => &[],
    }
  }
}

/// Reads `text` as JSON.
pub(crate) fn parse(text: &str) -> Result<Json, String> {
  let mut p = Parser { s: text.as_bytes(), at: 0 };
  let v = p.value()?;
  p.space();
  if p.at != p.s.len() {
    return Err(p.error("text after the value"));
  }
  Ok(v)
}

struct Parser<'a> {
  s: &'a [u8],
  at: usize,
}

impl Parser<'_> {
  fn error(
    &self,
    what: &str,
  ) -> String {
    format!("{what} at byte {}", self.at)
  }

  fn space(&mut self) {
    while self.at < self.s.len() && self.s[self.at].is_ascii_whitespace() {
      self.at += 1;
    }
  }

  fn eat(
    &mut self,
    b: u8,
  ) -> Result<(), String> {
    self.space();
    if self.s.get(self.at) == Some(&b) {
      self.at += 1;
      Ok(())
    } else {
      Err(self.error(&format!("expected {:?}", b as char)))
    }
  }

  fn word(
    &mut self,
    w: &str,
    v: Json,
  ) -> Result<Json, String> {
    if self.s[self.at..].starts_with(w.as_bytes()) {
      self.at += w.len();
      Ok(v)
    } else {
      Err(self.error("unknown word"))
    }
  }

  fn value(&mut self) -> Result<Json, String> {
    self.space();
    match self.s.get(self.at) {
      Some(b'{') => {
        self.at += 1;
        let mut fields = Vec::new();
        self.space();
        if self.s.get(self.at) == Some(&b'}') {
          self.at += 1;
          return Ok(Json::Object(fields));
        }
        loop {
          self.space();
          let key = self.string()?;
          self.eat(b':')?;
          fields.push((key, self.value()?));
          self.space();
          match self.s.get(self.at) {
            Some(b',') => self.at += 1,
            Some(b'}') => {
              self.at += 1;
              return Ok(Json::Object(fields));
            },
            _ => return Err(self.error("expected , or }")),
          }
        }
      },
      Some(b'[') => {
        self.at += 1;
        let mut items = Vec::new();
        self.space();
        if self.s.get(self.at) == Some(&b']') {
          self.at += 1;
          return Ok(Json::List(items));
        }
        loop {
          items.push(self.value()?);
          self.space();
          match self.s.get(self.at) {
            Some(b',') => self.at += 1,
            Some(b']') => {
              self.at += 1;
              return Ok(Json::List(items));
            },
            _ => return Err(self.error("expected , or ]")),
          }
        }
      },
      Some(b'"') => Ok(Json::Text(self.string()?)),
      Some(b't') => self.word("true", Json::Bool),
      Some(b'f') => self.word("false", Json::Bool),
      Some(b'n') => self.word("null", Json::Null),
      Some(b) if *b == b'-' || b.is_ascii_digit() => {
        let start = self.at;
        while self.at < self.s.len()
          && matches!(
            self.s[self.at],
            b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
          )
        {
          self.at += 1;
        }
        Ok(Json::Number(
          String::from_utf8_lossy(&self.s[start..self.at]).into_owned(),
        ))
      },
      _ => Err(self.error("expected a value")),
    }
  }

  fn hex4(&mut self) -> Result<u32, String> {
    let h = self
      .s
      .get(self.at..self.at + 4)
      .ok_or_else(|| self.error("short \\u"))?;
    self.at += 4;
    u32::from_str_radix(std::str::from_utf8(h).map_err(|e| e.to_string())?, 16)
      .map_err(|e| self.error(&e.to_string()))
  }

  fn string(&mut self) -> Result<String, String> {
    if self.s.get(self.at) != Some(&b'"') {
      return Err(self.error("expected text"));
    }
    self.at += 1;
    let mut bytes = Vec::new();
    loop {
      let b = *self
        .s
        .get(self.at)
        .ok_or_else(|| self.error("unended text"))?;
      self.at += 1;
      match b {
        b'"' => break,
        b'\\' => {
          let e = *self
            .s
            .get(self.at)
            .ok_or_else(|| self.error("unended escape"))?;
          self.at += 1;
          let c = match e {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
              let mut c = self.hex4()?;
              if (0xD800..0xDC00).contains(&c)
                && self.s[self.at..].starts_with(b"\\u")
              {
                self.at += 2;
                let low = self.hex4()?;
                c = 0x10000 + ((c - 0xD800) << 10) + (low - 0xDC00);
              }
              char::from_u32(c).ok_or_else(|| self.error("bad \\u"))?
            },
            _ => return Err(self.error("unknown escape")),
          };
          let mut buf = [0; 4];
          bytes.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        },
        _ => bytes.push(b),
      }
    }
    String::from_utf8(bytes).map_err(|e| self.error(&e.to_string()))
  }
}
