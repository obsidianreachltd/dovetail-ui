//! A small D-Bus client of our own, to measure what Linux's notifications,
//! tray icon and taskbar need (M23 prototype, D0033).
//!
//! It has the wire format (little-endian only), message headers, the
//! session bus's address, `EXTERNAL` authentication, calls, replies,
//! signals, and answering calls to objects it serves. It has no `unsafe`:
//! the connection is a Unix socket from the standard library.
//!
//! The wire format is built and tested on every system; the connection
//! only on Linux and the other Unix systems that are not macOS.
// Only Linux uses it; elsewhere it is built for its tests.
#![cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]

use std::fmt;

/// A D-Bus value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
  Byte(u8),
  Bool(bool),
  I32(i32),
  U32(u32),
  I64(i64),
  U64(u64),
  F64(f64),
  Str(String),
  Path(String),
  Sig(String),
  /// An array: its elements' signature, and the elements.
  Array(String, Vec<Value>),
  Struct(Vec<Value>),
  /// A dictionary entry, which only appears in an array.
  Entry(Box<Value>, Box<Value>),
  Variant(Box<Value>),
}

impl Value {
  /// The value's signature.
  pub fn signature(&self) -> String {
    match self {
      Value::Byte(_) => "y".into(),
      Value::Bool(_) => "b".into(),
      Value::I32(_) => "i".into(),
      Value::U32(_) => "u".into(),
      Value::I64(_) => "x".into(),
      Value::U64(_) => "t".into(),
      Value::F64(_) => "d".into(),
      Value::Str(_) => "s".into(),
      Value::Path(_) => "o".into(),
      Value::Sig(_) => "g".into(),
      Value::Array(element, _) => format!("a{element}"),
      Value::Struct(fields) => {
        format!(
          "({})",
          fields
            .iter()
            .map(Value::signature)
            .collect::<String>()
        )
      },
      Value::Entry(k, v) => format!("{{{}{}}}", k.signature(), v.signature()),
      Value::Variant(_) => "v".into(),
    }
  }

  /// A string, if it is one of the string kinds.
  pub fn as_str(&self) -> Option<&str> {
    match self {
      Value::Str(s) | Value::Path(s) | Value::Sig(s) => Some(s),
      _ => None,
    }
  }

  /// A `u32`, if it is one.
  pub fn as_u32(&self) -> Option<u32> {
    match self {
      Value::U32(n) => Some(*n),
      _ => None,
    }
  }

  /// A dictionary of strings to variants, `a{sv}`, as hints and
  /// properties are given.
  pub fn dict(entries: Vec<(&str, Value)>) -> Value {
    Value::Array(
      "{sv}".into(),
      entries
        .into_iter()
        .map(|(k, v)| {
          Value::Entry(
            Box::new(Value::Str(k.into())),
            Box::new(Value::Variant(Box::new(v))),
          )
        })
        .collect(),
    )
  }

  /// An array of strings, `as`.
  pub fn strings(items: &[&str]) -> Value {
    Value::Array(
      "s".into(),
      items
        .iter()
        .map(|s| Value::Str((*s).into()))
        .collect(),
    )
  }
}

/// Why a message could not be read.
#[derive(Debug, PartialEq, Eq)]
pub struct ReadError(pub &'static str);

impl fmt::Display for ReadError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str(self.0)
  }
}

/// How far each type is aligned.
fn alignment(code: u8) -> usize {
  match code {
    b'y' | b'g' | b'v' => 1,
    b'n' | b'q' => 2,
    b'b' | b'i' | b'u' | b's' | b'o' | b'a' | b'h' => 4,
    b'x' | b't' | b'd' | b'(' | b'{' => 8,
    _ => 1,
  }
}

/// Writes values, padding each to its alignment from the start.
#[derive(Default)]
pub struct Writer {
  pub bytes: Vec<u8>,
}

impl Writer {
  fn pad(
    &mut self,
    to: usize,
  ) {
    while !self.bytes.len().is_multiple_of(to) {
      self.bytes.push(0);
    }
  }

  fn u32(
    &mut self,
    n: u32,
  ) {
    self.pad(4);
    self.bytes.extend_from_slice(&n.to_le_bytes());
  }

  fn text(
    &mut self,
    s: &str,
  ) {
    self.u32(s.len() as u32);
    self.bytes.extend_from_slice(s.as_bytes());
    self.bytes.push(0);
  }

  fn signature(
    &mut self,
    s: &str,
  ) {
    self.bytes.push(s.len() as u8);
    self.bytes.extend_from_slice(s.as_bytes());
    self.bytes.push(0);
  }

  /// Writes one value.
  pub fn value(
    &mut self,
    value: &Value,
  ) {
    match value {
      Value::Byte(b) => self.bytes.push(*b),
      Value::Bool(b) => self.u32(u32::from(*b)),
      Value::I32(n) => {
        self.pad(4);
        self.bytes.extend_from_slice(&n.to_le_bytes());
      },
      Value::U32(n) => self.u32(*n),
      Value::I64(n) => {
        self.pad(8);
        self.bytes.extend_from_slice(&n.to_le_bytes());
      },
      Value::U64(n) => {
        self.pad(8);
        self.bytes.extend_from_slice(&n.to_le_bytes());
      },
      Value::F64(n) => {
        self.pad(8);
        self.bytes.extend_from_slice(&n.to_le_bytes());
      },
      Value::Str(s) | Value::Path(s) => self.text(s),
      Value::Sig(s) => self.signature(s),
      Value::Array(element, items) => {
        self.u32(0);
        let length_at = self.bytes.len() - 4;
        // The elements start at their own alignment, which the length does
        // not count.
        self.pad(alignment(element.as_bytes()[0]));
        let start = self.bytes.len();
        for item in items {
          self.value(item);
        }
        let length = (self.bytes.len() - start) as u32;
        self.bytes[length_at..length_at + 4]
          .copy_from_slice(&length.to_le_bytes());
      },
      Value::Struct(fields) => {
        self.pad(8);
        for f in fields {
          self.value(f);
        }
      },
      Value::Entry(k, v) => {
        self.pad(8);
        self.value(k);
        self.value(v);
      },
      Value::Variant(inner) => {
        self.signature(&inner.signature());
        self.value(inner);
      },
    }
  }
}

/// Reads values from a message, with positions counted from its start.
pub struct Reader<'a> {
  bytes: &'a [u8],
  at: usize,
}

impl<'a> Reader<'a> {
  pub fn new(bytes: &'a [u8]) -> Reader<'a> {
    Reader { bytes, at: 0 }
  }

  fn pad(
    &mut self,
    to: usize,
  ) -> Result<(), ReadError> {
    self.at = self.at.div_ceil(to) * to;
    if self.at > self.bytes.len() {
      return Err(ReadError("padding past the end"));
    }
    Ok(())
  }

  fn take(
    &mut self,
    n: usize,
  ) -> Result<&'a [u8], ReadError> {
    let end = self
      .at
      .checked_add(n)
      .ok_or(ReadError("too long"))?;
    let part = self
      .bytes
      .get(self.at..end)
      .ok_or(ReadError("past the end"))?;
    self.at = end;
    Ok(part)
  }

  fn u32(&mut self) -> Result<u32, ReadError> {
    self.pad(4)?;
    let b = self.take(4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
  }

  fn eight(&mut self) -> Result<[u8; 8], ReadError> {
    self.pad(8)?;
    let b = self.take(8)?;
    Ok([
      b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ])
  }

  fn text(&mut self) -> Result<String, ReadError> {
    let n = self.u32()? as usize;
    let s = self.take(n)?;
    self.take(1)?;
    String::from_utf8(s.to_vec())
      .map_err(|_| ReadError("a string that is not UTF-8"))
  }

  fn signature(&mut self) -> Result<String, ReadError> {
    let n = usize::from(self.take(1)?[0]);
    let s = self.take(n)?;
    self.take(1)?;
    String::from_utf8(s.to_vec()).map_err(|_| ReadError("a bad signature"))
  }

  /// Reads the values of `signature`, one after another.
  pub fn values(
    &mut self,
    signature: &str,
  ) -> Result<Vec<Value>, ReadError> {
    let mut rest = signature.as_bytes();
    let mut out = Vec::new();
    while !rest.is_empty() {
      let (one, after) = split_one(rest)?;
      out.push(self.value(one)?);
      rest = after;
    }
    Ok(out)
  }

  fn value(
    &mut self,
    sig: &[u8],
  ) -> Result<Value, ReadError> {
    Ok(match sig[0] {
      b'y' => Value::Byte(self.take(1)?[0]),
      b'b' => Value::Bool(self.u32()? != 0),
      b'i' => Value::I32(self.u32()? as i32),
      b'u' => Value::U32(self.u32()?),
      b'x' => Value::I64(i64::from_le_bytes(self.eight()?)),
      b't' => Value::U64(u64::from_le_bytes(self.eight()?)),
      b'd' => Value::F64(f64::from_le_bytes(self.eight()?)),
      b's' => Value::Str(self.text()?),
      b'o' => Value::Path(self.text()?),
      b'g' => Value::Sig(self.signature()?),
      b'v' => {
        let inner = self.signature()?;
        let (one, rest) = split_one(inner.as_bytes())?;
        if !rest.is_empty() {
          return Err(ReadError("a variant of more than one value"));
        }
        Value::Variant(Box::new(self.value(one)?))
      },
      b'a' => {
        let length = self.u32()? as usize;
        let element = &sig[1..];
        self.pad(alignment(element[0]))?;
        let end = self.at + length;
        let mut items = Vec::new();
        while self.at < end {
          items.push(self.value(element)?);
        }
        if self.at != end {
          return Err(ReadError("an array's length is wrong"));
        }
        Value::Array(String::from_utf8_lossy(element).into_owned(), items)
      },
      b'(' => {
        self.pad(8)?;
        let inner = &sig[1..sig.len() - 1];
        Value::Struct(
          self.values(
            std::str::from_utf8(inner).map_err(|_| ReadError("sig"))?,
          )?,
        )
      },
      b'{' => {
        self.pad(8)?;
        let inner = &sig[1..sig.len() - 1];
        let (k, v) = split_one(inner)?;
        Value::Entry(Box::new(self.value(k)?), Box::new(self.value(v)?))
      },
      _ => return Err(ReadError("a type this client does not know")),
    })
  }
}

/// The first complete type in a signature, and what follows it.
fn split_one(sig: &[u8]) -> Result<(&[u8], &[u8]), ReadError> {
  let Some(&first) = sig.first() else {
    return Err(ReadError("an empty signature"));
  };
  let end = match first {
    b'a' => {
      let (inner, _) = split_one(&sig[1..])?;
      1 + inner.len()
    },
    b'(' | b'{' => {
      let close = if first == b'(' { b')' } else { b'}' };
      let mut depth = 0;
      let mut end = None;
      for (i, &c) in sig.iter().enumerate() {
        if c == first {
          depth += 1;
        } else if c == close {
          depth -= 1;
          if depth == 0 {
            end = Some(i + 1);
            break;
          }
        }
      }
      end.ok_or(ReadError("an open bracket in a signature"))?
    },
    _ => 1,
  };
  Ok(sig.split_at(end))
}

/// What kind a message is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
  Call = 1,
  Return = 2,
  Error = 3,
  Signal = 4,
}

/// A message, with the header fields this client uses.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
  pub kind: Kind,
  pub serial: u32,
  pub path: Option<String>,
  pub interface: Option<String>,
  pub member: Option<String>,
  pub error_name: Option<String>,
  pub reply_serial: Option<u32>,
  pub destination: Option<String>,
  pub sender: Option<String>,
  pub body: Vec<Value>,
}

impl Message {
  /// A call to `member` of `interface` on `path` at `destination`.
  pub fn call(
    destination: &str,
    path: &str,
    interface: &str,
    member: &str,
    body: Vec<Value>,
  ) -> Message {
    Message {
      kind: Kind::Call,
      serial: 0,
      path: Some(path.into()),
      interface: Some(interface.into()),
      member: Some(member.into()),
      error_name: None,
      reply_serial: None,
      destination: Some(destination.into()),
      sender: None,
      body,
    }
  }

  /// A signal from `path`.
  pub fn signal(
    path: &str,
    interface: &str,
    member: &str,
    body: Vec<Value>,
  ) -> Message {
    Message {
      kind: Kind::Signal,
      destination: None,
      ..Message::call("", path, interface, member, body)
    }
  }

  /// A reply to `to`.
  pub fn reply(
    to: &Message,
    body: Vec<Value>,
  ) -> Message {
    Message {
      kind: Kind::Return,
      serial: 0,
      path: None,
      interface: None,
      member: None,
      error_name: None,
      reply_serial: Some(to.serial),
      destination: to.sender.clone(),
      sender: None,
      body,
    }
  }

  /// An error answering `to`.
  pub fn error(
    to: &Message,
    name: &str,
    text: &str,
  ) -> Message {
    Message {
      kind: Kind::Error,
      error_name: Some(name.into()),
      ..Message::reply(to, vec![Value::Str(text.into())])
    }
  }

  /// The message's bytes, with `serial`.
  pub fn encode(
    &self,
    serial: u32,
  ) -> Vec<u8> {
    let mut body = Writer::default();
    for v in &self.body {
      body.value(v);
    }
    let signature: String = self.body.iter().map(Value::signature).collect();
    let mut fields = Vec::new();
    let mut field = |code: u8, v: Value| {
      fields.push(Value::Struct(vec![
        Value::Byte(code),
        Value::Variant(Box::new(v)),
      ]));
    };
    if let Some(p) = &self.path {
      field(1, Value::Path(p.clone()));
    }
    if let Some(i) = &self.interface {
      field(2, Value::Str(i.clone()));
    }
    if let Some(m) = &self.member {
      field(3, Value::Str(m.clone()));
    }
    if let Some(e) = &self.error_name {
      field(4, Value::Str(e.clone()));
    }
    if let Some(r) = self.reply_serial {
      field(5, Value::U32(r));
    }
    if let Some(d) = &self.destination {
      field(6, Value::Str(d.clone()));
    }
    if !signature.is_empty() {
      field(8, Value::Sig(signature));
    }
    let mut out = Writer::default();
    out
      .bytes
      .extend_from_slice(&[b'l', self.kind as u8, 0, 1]);
    out.u32(body.bytes.len() as u32);
    out.u32(serial);
    out.value(&Value::Array("(yv)".into(), fields));
    out.pad(8);
    out.bytes.extend_from_slice(&body.bytes);
    out.bytes
  }

  /// How many bytes the whole message has, from its first 16, or `None`
  /// before there are 16.
  pub fn length(start: &[u8]) -> Option<Result<usize, ReadError>> {
    if start.len() < 16 {
      return None;
    }
    if start[0] != b'l' {
      return Some(Err(ReadError("a big-endian message")));
    }
    let word = |i: usize| {
      u32::from_le_bytes([
        start[i],
        start[i + 1],
        start[i + 2],
        start[i + 3],
      ]) as usize
    };
    let fields = word(12);
    let header = (16 + fields).div_ceil(8) * 8;
    Some(Ok(header + word(4)))
  }

  /// Reads a whole message.
  pub fn decode(bytes: &[u8]) -> Result<Message, ReadError> {
    let mut r = Reader::new(bytes);
    let start = r.take(4)?;
    if start[0] != b'l' {
      return Err(ReadError("a big-endian message"));
    }
    let kind = match start[1] {
      1 => Kind::Call,
      2 => Kind::Return,
      3 => Kind::Error,
      4 => Kind::Signal,
      _ => return Err(ReadError("an unknown kind of message")),
    };
    let body_length = r.u32()? as usize;
    let serial = r.u32()?;
    let Value::Array(_, fields) = r.value(b"a(yv)")? else {
      return Err(ReadError("no header fields"));
    };
    r.pad(8)?;
    let mut m = Message {
      kind,
      serial,
      path: None,
      interface: None,
      member: None,
      error_name: None,
      reply_serial: None,
      destination: None,
      sender: None,
      body: Vec::new(),
    };
    let mut signature = String::new();
    for f in fields {
      let Value::Struct(f) = f else {
        continue;
      };
      let (Some(Value::Byte(code)), Some(Value::Variant(v))) =
        (f.first(), f.get(1))
      else {
        continue;
      };
      let text = v.as_str().map(str::to_owned);
      match code {
        1 => m.path = text,
        2 => m.interface = text,
        3 => m.member = text,
        4 => m.error_name = text,
        5 => m.reply_serial = v.as_u32(),
        6 => m.destination = text,
        7 => m.sender = text,
        8 => signature = text.unwrap_or_default(),
        _ => {},
      }
    }
    let body = r.take(body_length)?;
    // Body positions count from the body's start, which is aligned to 8.
    m.body = Reader::new(body).values(&signature)?;
    Ok(m)
  }
}

/// The session bus's address: a socket's path, or an abstract name
/// (starting with a zero byte).
pub fn session_address() -> Option<String> {
  let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").ok();
  if let Some(address) = address {
    for part in address.split(';') {
      let Some(params) = part.strip_prefix("unix:") else {
        continue;
      };
      for kv in params.split(',') {
        if let Some(path) = kv.strip_prefix("path=") {
          return Some(unescape(path));
        }
        if let Some(name) = kv.strip_prefix("abstract=") {
          return Some(format!("\0{}", unescape(name)));
        }
      }
    }
  }
  std::env::var("XDG_RUNTIME_DIR")
    .ok()
    .map(|d| format!("{d}/bus"))
}

/// Undoes an address's `%xx` escapes.
fn unescape(text: &str) -> String {
  let bytes = text.as_bytes();
  let mut out = Vec::new();
  let mut i = 0;
  while i < bytes.len() {
    if bytes[i] == b'%'
      && i + 2 < bytes.len()
      && let Ok(b) = u8::from_str_radix(&text[i + 1..i + 3], 16)
    {
      out.push(b);
      i += 3;
    } else {
      out.push(bytes[i]);
      i += 1;
    }
  }
  String::from_utf8_lossy(&out).into_owned()
}

/// The `EXTERNAL` authentication line for user `uid`: the user's number
/// as text, in hex.
pub fn auth_line(uid: u32) -> String {
  let id: String = uid
    .to_string()
    .bytes()
    .map(|b| format!("{b:02x}"))
    .collect();
  format!("AUTH EXTERNAL {id}\r\n")
}

#[cfg(all(unix, not(target_os = "macos")))]
pub use connection::{Connection, Sender};

#[cfg(all(unix, not(target_os = "macos")))]
mod connection {
  use std::io::{self, BufRead, BufReader, Read, Write};
  use std::os::unix::net::UnixStream;
  use std::sync::atomic::{AtomicU32, Ordering};
  use std::sync::{Arc, Mutex};

  use super::{Message, ReadError, Value, auth_line, session_address};

  /// A connection to the session bus: one reader, and a writer that any
  /// thread can use.
  pub struct Connection {
    reader: BufReader<UnixStream>,
    writer: Arc<Mutex<UnixStream>>,
    serial: Arc<AtomicU32>,
    /// The name the bus gave this connection.
    pub name: String,
  }

  /// Writes messages on a connection, from any thread.
  #[derive(Clone)]
  pub struct Sender {
    writer: Arc<Mutex<UnixStream>>,
    serial: Arc<AtomicU32>,
  }

  impl Sender {
    /// Sends `message`, and gives its serial.
    pub fn send(
      &self,
      message: &Message,
    ) -> io::Result<u32> {
      let serial = self.serial.fetch_add(1, Ordering::Relaxed);
      let bytes = message.encode(serial);
      self
        .writer
        .lock()
        .map_err(|_| io::Error::other("poisoned"))?
        .write_all(&bytes)?;
      Ok(serial)
    }
  }

  fn connect(address: &str) -> io::Result<UnixStream> {
    if let Some(name) = address.strip_prefix('\0') {
      #[cfg(target_os = "linux")]
      {
        use std::os::linux::net::SocketAddrExt;
        let addr =
          std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes())?;
        return UnixStream::connect_addr(&addr);
      }
      #[cfg(not(target_os = "linux"))]
      {
        let _ = name;
        return Err(io::Error::other("abstract sockets are Linux's"));
      }
    }
    UnixStream::connect(address)
  }

  /// This process's user, from the owner of `/proc/self`.
  fn uid() -> io::Result<u32> {
    use std::os::unix::fs::MetadataExt;
    Ok(std::fs::metadata("/proc/self")?.uid())
  }

  impl Connection {
    /// Connects to the session bus, authenticates, and says hello.
    pub fn session() -> io::Result<Connection> {
      let address =
        session_address().ok_or_else(|| io::Error::other("no session bus"))?;
      let mut stream = connect(&address)?;
      stream.write_all(b"\0")?;
      stream.write_all(auth_line(uid()?).as_bytes())?;
      let mut reader = BufReader::new(stream.try_clone()?);
      let mut line = String::new();
      reader.read_line(&mut line)?;
      if !line.starts_with("OK ") {
        return Err(io::Error::other(format!("the bus said {line:?}")));
      }
      stream.write_all(b"BEGIN\r\n")?;
      let mut c = Connection {
        reader,
        writer: Arc::new(Mutex::new(stream)),
        serial: Arc::new(AtomicU32::new(1)),
        name: String::new(),
      };
      let hello = c.sender().send(&Message::call(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "Hello",
        Vec::new(),
      ))?;
      let reply = c.wait_for(hello, |_| {})?;
      c.name = reply
        .body
        .first()
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
      Ok(c)
    }

    /// A writer for other threads.
    pub fn sender(&self) -> Sender {
      Sender {
        writer: Arc::clone(&self.writer),
        serial: Arc::clone(&self.serial),
      }
    }

    /// Reads the next message, waiting for it.
    pub fn read(&mut self) -> io::Result<Message> {
      let mut start = [0u8; 16];
      self.reader.read_exact(&mut start)?;
      let length = match Message::length(&start) {
        Some(Ok(n)) => n,
        Some(Err(e)) => return Err(io::Error::other(e.0)),
        None => unreachable!("16 bytes were read"),
      };
      let mut bytes = start.to_vec();
      bytes.resize(length, 0);
      self.reader.read_exact(&mut bytes[16..])?;
      Message::decode(&bytes).map_err(|ReadError(e)| io::Error::other(e))
    }

    /// Reads until the reply to `serial`, giving the others to `other`.
    pub fn wait_for(
      &mut self,
      serial: u32,
      mut other: impl FnMut(Message),
    ) -> io::Result<Message> {
      loop {
        let m = self.read()?;
        if m.reply_serial == Some(serial) {
          return Ok(m);
        }
        other(m);
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn values_are_padded_and_read_back() {
    let values = vec![
      Value::Byte(7),
      Value::U32(3),
      Value::Str("héllo".into()),
      Value::F64(0.5),
      Value::Bool(true),
      Value::dict(vec![
        ("progress", Value::F64(0.25)),
        ("urgent", Value::Bool(false)),
      ]),
      Value::Array(
        "(iiay)".into(),
        vec![Value::Struct(vec![
          Value::I32(2),
          Value::I32(1),
          Value::Array("y".into(), vec![Value::Byte(1), Value::Byte(2)]),
        ])],
      ),
      Value::strings(&[]),
      Value::Path("/a/b".into()),
    ];
    let mut w = Writer::default();
    for v in &values {
      w.value(v);
    }
    // The byte, then the u32 at 4, then the string at 8.
    assert_eq!(&w.bytes[..12], &[7, 0, 0, 0, 3, 0, 0, 0, 6, 0, 0, 0]);
    let sig: String = values.iter().map(Value::signature).collect();
    assert_eq!(sig, "yusdba{sv}a(iiay)aso");
    assert_eq!(Reader::new(&w.bytes).values(&sig).unwrap(), values);
  }

  #[test]
  fn an_empty_array_of_structs_still_pads_to_eight() {
    let mut w = Writer::default();
    w.value(&Value::Array("(ii)".into(), Vec::new()));
    // The length (0), then padding to 8 for where the elements would be.
    assert_eq!(w.bytes, [0, 0, 0, 0, 0, 0, 0, 0]);
  }

  #[test]
  fn a_message_is_read_back_as_it_was_written() {
    let m = Message::call(
      "org.freedesktop.Notifications",
      "/org/freedesktop/Notifications",
      "org.freedesktop.Notifications",
      "Notify",
      vec![
        Value::Str("Timer".into()),
        Value::U32(0),
        Value::Str(String::new()),
        Value::Str("Done".into()),
        Value::Str("The timer ended.".into()),
        Value::strings(&["snooze", "Snooze"]),
        Value::dict(vec![("urgency", Value::Byte(1))]),
        Value::I32(-1),
      ],
    );
    let bytes = m.encode(5);
    assert_eq!(Message::length(&bytes[..16]), Some(Ok(bytes.len())));
    let back = Message::decode(&bytes).unwrap();
    assert_eq!(back, Message { serial: 5, ..m });
  }

  #[test]
  fn the_hello_message_has_the_bytes_the_specification_gives() {
    let hello = Message::call(
      "org.freedesktop.DBus",
      "/org/freedesktop/DBus",
      "org.freedesktop.DBus",
      "Hello",
      Vec::new(),
    )
    .encode(1);
    // The fixed header: little-endian, a call, no flags, version 1, no
    // body, serial 1, then 0x6d bytes of header fields.
    assert_eq!(
      &hello[..16],
      &[
        b'l', 1, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0x6d, 0, 0, 0
      ]
    );
    assert_eq!(hello.len(), 0x80);
  }

  #[test]
  fn addresses_and_authentication() {
    assert_eq!(unescape("/run/user/1000/bus"), "/run/user/1000/bus");
    assert_eq!(unescape("/tmp/a%2cb"), "/tmp/a,b");
    assert_eq!(auth_line(1000), "AUTH EXTERNAL 31303030\r\n");
  }
}
