//! A small D-Bus client of Dovetail's own (D0033, D0034), from the M23
//! prototype's. Linux's printing portal uses it.
//!
//! It has the wire format (little-endian only), message headers, the
//! session bus's address, `EXTERNAL` authentication with file descriptors
//! agreed, calls, replies and signals. Sending a file descriptor needs
//! `sendmsg`, which is in `platform/linux_fd.rs`; the rest needs no
//! `unsafe`, since the connection is a Unix socket from the standard
//! library.
//!
//! The wire format is built and tested on every system; the connection
//! only on Linux and the other Unix systems that are not macOS.
// Only Linux uses it; elsewhere it is built for its tests.
#![cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]

use std::fmt;

/// A D-Bus value.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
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
  /// A file descriptor: its index among those sent with the message.
  Fd(u32),
  /// An array: its elements' signature, and the elements.
  Array(String, Vec<Value>),
  Struct(Vec<Value>),
  /// A dictionary entry, which only appears in an array.
  Entry(Box<Value>, Box<Value>),
  Variant(Box<Value>),
}

impl Value {
  /// The value's signature.
  pub(crate) fn signature(&self) -> String {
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
      Value::Fd(_) => "h".into(),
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
  pub(crate) fn as_str(&self) -> Option<&str> {
    match self {
      Value::Str(s) | Value::Path(s) | Value::Sig(s) => Some(s),
      _ => None,
    }
  }

  /// A `u32`, if it is one.
  pub(crate) fn as_u32(&self) -> Option<u32> {
    match self {
      Value::U32(n) => Some(*n),
      _ => None,
    }
  }

  /// A number, if it is one of the number kinds.
  pub(crate) fn as_f64(&self) -> Option<f64> {
    match self {
      Value::F64(n) => Some(*n),
      Value::I32(n) => Some(f64::from(*n)),
      Value::U32(n) => Some(f64::from(*n)),
      _ => None,
    }
  }

  /// The value inside a variant, or the value itself.
  pub(crate) fn unwrap_variant(&self) -> &Value {
    match self {
      Value::Variant(inner) => inner.unwrap_variant(),
      other => other,
    }
  }

  /// A dictionary of strings to variants, `a{sv}`, as options and
  /// properties are given.
  pub(crate) fn dict(entries: Vec<(&str, Value)>) -> Value {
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

  /// An empty `a{sv}`.
  pub(crate) fn empty_dict() -> Value {
    Value::dict(Vec::new())
  }

  /// An array of strings, `as`.
  pub(crate) fn strings(items: &[&str]) -> Value {
    Value::Array(
      "s".into(),
      items
        .iter()
        .map(|s| Value::Str((*s).into()))
        .collect(),
    )
  }

  /// In a dictionary with string keys, the value for `key`, outside its
  /// variant.
  pub(crate) fn get(
    &self,
    key: &str,
  ) -> Option<&Value> {
    let Value::Array(_, entries) = self else {
      return None;
    };
    entries.iter().find_map(|e| match e {
      Value::Entry(k, v) if k.as_str() == Some(key) => Some(v.unwrap_variant()),
      _ => None,
    })
  }
}

/// Why a message could not be read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ReadError(pub(crate) &'static str);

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
pub(crate) struct Writer {
  pub(crate) bytes: Vec<u8>,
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
  pub(crate) fn value(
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
      Value::U32(n) | Value::Fd(n) => self.u32(*n),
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
pub(crate) struct Reader<'a> {
  bytes: &'a [u8],
  at: usize,
}

impl<'a> Reader<'a> {
  pub(crate) fn new(bytes: &'a [u8]) -> Reader<'a> {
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
  pub(crate) fn values(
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
      b'h' => Value::Fd(self.u32()?),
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
        let end = self
          .at
          .checked_add(length)
          .ok_or(ReadError("too long"))?;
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
pub(crate) enum Kind {
  Call = 1,
  Return = 2,
  Error = 3,
  Signal = 4,
}

/// A message, with the header fields this client uses.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Message {
  pub(crate) kind: Kind,
  pub(crate) serial: u32,
  pub(crate) path: Option<String>,
  pub(crate) interface: Option<String>,
  pub(crate) member: Option<String>,
  pub(crate) error_name: Option<String>,
  pub(crate) reply_serial: Option<u32>,
  pub(crate) destination: Option<String>,
  pub(crate) sender: Option<String>,
  /// How many file descriptors come with the message (`UNIX_FDS`).
  pub(crate) unix_fds: Option<u32>,
  pub(crate) body: Vec<Value>,
}

impl Message {
  /// A call to `member` of `interface` on `path` at `destination`.
  pub(crate) fn call(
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
      unix_fds: None,
      body,
    }
  }

  /// A signal from `path` (M23).
  pub(crate) fn signal(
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

  /// A reply to the call `to` (M23).
  pub(crate) fn reply(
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
      unix_fds: None,
      body,
    }
  }

  /// An error answering the call `to` (M23).
  pub(crate) fn error(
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
  pub(crate) fn encode(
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
    if let Some(n) = self.unix_fds {
      field(9, Value::U32(n));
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
  pub(crate) fn length(start: &[u8]) -> Option<Result<usize, ReadError>> {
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
  pub(crate) fn decode(bytes: &[u8]) -> Result<Message, ReadError> {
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
      unix_fds: None,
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
        9 => m.unix_fds = v.as_u32(),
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
pub(crate) fn session_address() -> Option<String> {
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
      && let Some(hex) = text.get(i + 1..i + 3)
      && let Ok(b) = u8::from_str_radix(hex, 16)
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
pub(crate) fn auth_line(uid: u32) -> String {
  let id: String = uid
    .to_string()
    .bytes()
    .map(|b| format!("{b:02x}"))
    .collect();
  format!("AUTH EXTERNAL {id}\r\n")
}

/// The line that asks the bus to pass file descriptors.
pub(crate) const NEGOTIATE_UNIX_FD: &str = "NEGOTIATE_UNIX_FD\r\n";

/// Whether the bus's answer to [`NEGOTIATE_UNIX_FD`] agrees.
pub(crate) fn agrees_to_fds(line: &str) -> bool {
  line.trim_end() == "AGREE_UNIX_FD"
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) use connection::{Connection, Sender};

#[cfg(all(unix, not(target_os = "macos")))]
mod connection {
  use std::io::{self, BufRead, BufReader, Read, Write};
  use std::os::fd::BorrowedFd;
  use std::os::unix::net::UnixStream;
  use std::sync::atomic::{AtomicU32, Ordering};
  use std::sync::{Arc, Mutex};
  use std::time::Duration;

  use super::{
    Kind, Message, NEGOTIATE_UNIX_FD, ReadError, Value, agrees_to_fds,
    auth_line, session_address,
  };

  /// A connection to the session bus: one reader, and a writer that any
  /// thread can use through a [`Sender`] (M23).
  pub(crate) struct Connection {
    stream: Arc<Mutex<UnixStream>>,
    reader: BufReader<UnixStream>,
    serial: Arc<AtomicU32>,
    /// The name the bus gave this connection.
    pub(crate) name: String,
    /// Whether the bus agreed to pass file descriptors.
    pub(crate) fds: bool,
  }

  /// Writes messages on a connection, from any thread (M23).
  #[derive(Clone)]
  pub(crate) struct Sender {
    stream: Arc<Mutex<UnixStream>>,
    serial: Arc<AtomicU32>,
  }

  impl Sender {
    /// Sends `message`, and gives its serial.
    pub(crate) fn send(
      &self,
      message: &Message,
    ) -> io::Result<u32> {
      let serial = next_serial(&self.serial);
      self
        .stream
        .lock()
        .map_err(|_| io::Error::other("the connection is poisoned"))?
        .write_all(&message.encode(serial))?;
      Ok(serial)
    }
  }

  /// The next serial: never 0.
  fn next_serial(serial: &AtomicU32) -> u32 {
    loop {
      let n = serial.fetch_add(1, Ordering::Relaxed);
      if n != 0 {
        return n;
      }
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
    /// Connects to the session bus, authenticates, asks to pass file
    /// descriptors, and says hello. Reading and writing wait at most
    /// `timeout` until [`set_timeout`](Self::set_timeout) changes it.
    pub(crate) fn session(timeout: Duration) -> io::Result<Connection> {
      let address =
        session_address().ok_or_else(|| io::Error::other("no session bus"))?;
      let mut stream = connect(&address)?;
      stream.set_read_timeout(Some(timeout))?;
      stream.set_write_timeout(Some(timeout))?;
      stream.write_all(b"\0")?;
      stream.write_all(auth_line(uid()?).as_bytes())?;
      let mut reader = BufReader::new(stream.try_clone()?);
      let mut line = String::new();
      reader.read_line(&mut line)?;
      if !line.starts_with("OK ") {
        return Err(io::Error::other(format!("the bus said {line:?}")));
      }
      stream.write_all(NEGOTIATE_UNIX_FD.as_bytes())?;
      line.clear();
      reader.read_line(&mut line)?;
      let fds = agrees_to_fds(&line);
      stream.write_all(b"BEGIN\r\n")?;
      let mut c = Connection {
        stream: Arc::new(Mutex::new(stream)),
        reader,
        serial: Arc::new(AtomicU32::new(1)),
        name: String::new(),
        fds,
      };
      let reply = c.call(Message::call(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "Hello",
        Vec::new(),
      ))?;
      c.name = reply
        .first()
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
      Ok(c)
    }

    /// How long reading may wait, or `None` to wait as long as it takes.
    /// After a read that timed out, the connection should be dropped.
    pub(crate) fn set_timeout(
      &self,
      timeout: Option<Duration>,
    ) -> io::Result<()> {
      self.reader.get_ref().set_read_timeout(timeout)
    }

    /// A writer for other threads (M23).
    pub(crate) fn sender(&self) -> Sender {
      Sender {
        stream: Arc::clone(&self.stream),
        serial: Arc::clone(&self.serial),
      }
    }

    /// Sends `message`, and gives its serial.
    pub(crate) fn send(
      &mut self,
      message: &Message,
    ) -> io::Result<u32> {
      self.sender().send(message)
    }

    /// Sends `message` with one file descriptor, which its body refers to
    /// as `Value::Fd(0)`, and gives its serial.
    pub(crate) fn send_with_fd(
      &mut self,
      message: &Message,
      fd: BorrowedFd<'_>,
    ) -> io::Result<u32> {
      if !self.fds {
        return Err(io::Error::other("the bus does not pass file descriptors"));
      }
      let serial = next_serial(&self.serial);
      let message = Message { unix_fds: Some(1), ..message.clone() };
      let stream = self
        .stream
        .lock()
        .map_err(|_| io::Error::other("the connection is poisoned"))?;
      crate::platform::linux_fd::send_with_fd(
        &stream,
        &message.encode(serial),
        fd,
      )?;
      Ok(serial)
    }

    /// Reads the next message, waiting for it.
    pub(crate) fn read(&mut self) -> io::Result<Message> {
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
    pub(crate) fn wait_for(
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

    /// Sends `call` and waits for its reply's body. An error reply is an
    /// error, with the error's name and text.
    pub(crate) fn call(
      &mut self,
      call: Message,
    ) -> io::Result<Vec<Value>> {
      let serial = self.send(&call)?;
      reply_body(self.wait_for(serial, |_| {})?)
    }
  }

  /// A reply's body, or its error as an `io::Error`.
  pub(crate) fn reply_body(reply: Message) -> io::Result<Vec<Value>> {
    if reply.kind == Kind::Error {
      let name = reply.error_name.unwrap_or_default();
      let text = reply
        .body
        .first()
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
      return Err(io::Error::other(format!("{name}: {text}")));
    }
    Ok(reply.body)
  }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) use connection::reply_body;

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
      Value::Array("s".into(), Vec::new()),
      Value::Path("/a/b".into()),
      Value::Fd(0),
    ];
    let mut w = Writer::default();
    for v in &values {
      w.value(v);
    }
    // The byte, then the u32 at 4, then the string at 8.
    assert_eq!(&w.bytes[..12], &[7, 0, 0, 0, 3, 0, 0, 0, 6, 0, 0, 0]);
    let sig: String = values.iter().map(Value::signature).collect();
    assert_eq!(sig, "yusdba{sv}a(iiay)asoh");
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
        Value::Array(
          "s".into(),
          vec![
            Value::Str("snooze".into()),
            Value::Str("Snooze".into()),
          ],
        ),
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
  fn a_message_with_a_file_descriptor_says_how_many() {
    let m = Message {
      unix_fds: Some(1),
      ..Message::call(
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Print",
        "Print",
        vec![
          Value::Str(String::new()),
          Value::Str("Report".into()),
          Value::Fd(0),
          Value::dict(vec![("token", Value::U32(7))]),
        ],
      )
    };
    let bytes = m.encode(3);
    // The UNIX_FDS field: code 9, a variant of signature "u", then 1.
    let field = [9u8, 1, b'u', 0, 1, 0, 0, 0];
    assert!(bytes.windows(field.len()).any(|w| w == field));
    let back = Message::decode(&bytes).unwrap();
    assert_eq!(back.unix_fds, Some(1));
    assert_eq!(back.body[2], Value::Fd(0));
    assert_eq!(back, Message { serial: 3, ..m });
  }

  #[test]
  fn dictionaries_are_looked_up_through_their_variants() {
    let d = Value::dict(vec![
      ("Width", Value::F64(210.0)),
      ("Orientation", Value::Str("landscape".into())),
    ]);
    assert_eq!(d.get("Width").and_then(Value::as_f64), Some(210.0));
    assert_eq!(
      d.get("Orientation").and_then(Value::as_str),
      Some("landscape")
    );
    assert_eq!(d.get("Height"), None);
    assert_eq!(Value::U32(1).get("Width"), None);
  }

  #[test]
  fn addresses_and_authentication() {
    assert_eq!(unescape("/run/user/1000/bus"), "/run/user/1000/bus");
    assert_eq!(unescape("/tmp/a%2cb"), "/tmp/a,b");
    assert_eq!(auth_line(1000), "AUTH EXTERNAL 31303030\r\n");
    assert!(agrees_to_fds("AGREE_UNIX_FD\r\n"));
    assert!(!agrees_to_fds("ERROR not supported\r\n"));
  }
}
