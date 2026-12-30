//! Tools for testing printing (M24): a printer that records what it is
//! given, and a small PDF reader that reads back what Dovetail writes.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use dovetail_core::Callback;

use crate::host::{PrintJob, PrintOutcome, Printer, set_printer};
use crate::page::PrintDocument;
use crate::setup::PageSetup;

#[derive(Default)]
struct TestState {
  printed: Vec<PrintDocument>,
  setups: Vec<PageSetup>,
  page_setup_answer: Option<Option<PageSetup>>,
  print_setup: Option<PageSetup>,
  cancel: bool,
  one_paper: bool,
  page_setups_shown: usize,
}

/// A printer for tests. It records each document printed, drawn for the
/// setup the print dialog would have chosen, and answers page setup as it
/// is told. Clones share what it records.
#[derive(Clone, Default)]
pub struct TestPrinter(Rc<RefCell<TestState>>);

impl std::fmt::Debug for TestPrinter {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("TestPrinter")
      .finish_non_exhaustive()
  }
}

impl TestPrinter {
  /// A test printer, installed for this thread.
  pub fn install() -> TestPrinter {
    let printer = TestPrinter::default();
    set_printer(Some(Rc::new(printer.clone())));
    printer
  }

  /// Removes the printer installed for this thread.
  pub fn uninstall() {
    set_printer(None);
  }

  /// The documents printed, in order.
  pub fn printed(&self) -> Vec<PrintDocument> {
    self.0.borrow().printed.clone()
  }

  /// The page setup each printed document was drawn for.
  pub fn printed_setups(&self) -> Vec<PageSetup> {
    self.0.borrow().setups.clone()
  }

  /// How many times page setup was shown.
  pub fn page_setups_shown(&self) -> usize {
    self.0.borrow().page_setups_shown
  }

  /// Page setup answers `answer` from now on: a setup, or `None` for
  /// Cancel. Until this is called it answers with the setup it is given.
  pub fn answer_page_setup(
    &self,
    answer: Option<PageSetup>,
  ) {
    self.0.borrow_mut().page_setup_answer = Some(answer);
  }

  /// The print dialog chooses `setup`, as a user choosing other paper
  /// would, instead of keeping the job's.
  pub fn choose_setup(
    &self,
    setup: PageSetup,
  ) {
    self.0.borrow_mut().print_setup = Some(setup);
  }

  /// The printer has only the paper chosen in the print dialog, so larger
  /// pages are made smaller to fit it.
  pub fn has_one_paper(&self) {
    self.0.borrow_mut().one_paper = true;
  }

  /// The next print dialog is cancelled.
  pub fn cancel_next(&self) {
    self.0.borrow_mut().cancel = true;
  }
}

impl Printer for TestPrinter {
  fn page_setup(
    &self,
    setup: PageSetup,
    done: Callback<Option<PageSetup>>,
  ) -> bool {
    let answer = {
      let mut s = self.0.borrow_mut();
      s.page_setups_shown += 1;
      s.page_setup_answer.unwrap_or(Some(setup))
    };
    done.call(answer);
    true
  }

  fn print(
    &self,
    job: PrintJob,
    done: Callback<PrintOutcome>,
  ) -> bool {
    let (cancel, setup) = {
      let mut s = self.0.borrow_mut();
      (
        std::mem::take(&mut s.cancel),
        s.print_setup.unwrap_or(job.setup),
      )
    };
    if cancel {
      done.call(PrintOutcome::Cancelled);
      return true;
    }
    let mut doc = job.document(&setup);
    let mut reduced = Vec::new();
    if self.0.borrow().one_paper {
      (doc, reduced) = doc.fitted_to(setup.size());
    }
    let pages = doc.pages.len();
    {
      let mut s = self.0.borrow_mut();
      s.printed.push(doc);
      s.setups.push(setup);
    }
    done.call(PrintOutcome::printed(pages, reduced));
    true
  }
}

/// A PDF value.
#[derive(Clone, Debug, PartialEq)]
pub enum PdfValue {
  /// `null`.
  Null,
  /// `true` or `false`.
  Bool(bool),
  /// A number.
  Number(f64),
  /// A string's bytes.
  String(Vec<u8>),
  /// A name, without its `/`.
  Name(String),
  /// An array.
  Array(Vec<PdfValue>),
  /// A dictionary.
  Dict(BTreeMap<String, PdfValue>),
  /// A stream: its dictionary and its data, decompressed.
  Stream(BTreeMap<String, PdfValue>, Vec<u8>),
  /// A reference to an object by its number.
  Ref(u32),
  /// An operator in a content stream.
  Operator(String),
}

impl PdfValue {
  /// The number, if it is one.
  pub fn number(&self) -> Option<f64> {
    match self {
      PdfValue::Number(n) => Some(*n),
      _ => None,
    }
  }

  /// The name, if it is one.
  pub fn name(&self) -> Option<&str> {
    match self {
      PdfValue::Name(n) => Some(n),
      _ => None,
    }
  }

  /// The dictionary, of a dictionary or a stream.
  pub fn dict(&self) -> Option<&BTreeMap<String, PdfValue>> {
    match self {
      PdfValue::Dict(d) | PdfValue::Stream(d, _) => Some(d),
      _ => None,
    }
  }
}

/// Reads the bytes of a PDF into values.
struct Lexer<'a> {
  data: &'a [u8],
  at: usize,
}

fn is_space(b: u8) -> bool {
  matches!(b, b' ' | b'\n' | b'\r' | b'\t' | 0x0C | 0)
}

fn is_delimiter(b: u8) -> bool {
  matches!(
    b,
    b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
  )
}

impl Lexer<'_> {
  fn skip_space(&mut self) {
    while let Some(&b) = self.data.get(self.at) {
      if is_space(b) {
        self.at += 1;
      } else if b == b'%' {
        while self
          .data
          .get(self.at)
          .is_some_and(|&b| b != b'\n' && b != b'\r')
        {
          self.at += 1;
        }
      } else {
        break;
      }
    }
  }

  fn word(&mut self) -> &[u8] {
    let start = self.at;
    while self
      .data
      .get(self.at)
      .is_some_and(|&b| !is_space(b) && !is_delimiter(b))
    {
      self.at += 1;
    }
    &self.data[start..self.at]
  }

  /// The next value, or `None` at the end. In a content stream, words
  /// that are not values are operators.
  fn value(&mut self) -> Result<Option<PdfValue>, String> {
    self.skip_space();
    let Some(&b) = self.data.get(self.at) else {
      return Ok(None);
    };
    let value = match b {
      b'/' => {
        self.at += 1;
        let w = self.word();
        PdfValue::Name(String::from_utf8_lossy(w).into_owned())
      },
      b'(' => PdfValue::String(self.literal()?),
      b'<' if self.data.get(self.at + 1) == Some(&b'<') => {
        self.at += 2;
        let mut dict = BTreeMap::new();
        loop {
          self.skip_space();
          if self.data[self.at..].starts_with(b">>") {
            self.at += 2;
            break;
          }
          let Some(PdfValue::Name(key)) = self.value()? else {
            return Err(format!("a dictionary key at {}", self.at));
          };
          let value = self.value()?.ok_or("a dictionary cut short")?;
          dict.insert(key, value);
        }
        PdfValue::Dict(dict)
      },
      b'<' => {
        self.at += 1;
        let start = self.at;
        while self.data.get(self.at).is_some_and(|&b| b != b'>') {
          self.at += 1;
        }
        let hex: Vec<u8> = self.data[start..self.at]
          .iter()
          .copied()
          .filter(|b| b.is_ascii_hexdigit())
          .collect();
        self.at += 1;
        let digit = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8;
        PdfValue::String(
          hex
            .chunks(2)
            .map(|p| digit(p[0]) << 4 | p.get(1).map_or(0, |&c| digit(c)))
            .collect(),
        )
      },
      b'[' => {
        self.at += 1;
        let mut items = Vec::new();
        loop {
          self.skip_space();
          if self.data.get(self.at) == Some(&b']') {
            self.at += 1;
            break;
          }
          items.push(self.value()?.ok_or("an array cut short")?);
        }
        PdfValue::Array(items)
      },
      _ => {
        let w = self.word().to_vec();
        if w.is_empty() {
          // A stray delimiter.
          self.at += 1;
          return Ok(Some(PdfValue::Operator(char::from(b).to_string())));
        }
        let text = String::from_utf8_lossy(&w).into_owned();
        match text.as_str() {
          "true" => PdfValue::Bool(true),
          "false" => PdfValue::Bool(false),
          "null" => PdfValue::Null,
          _ => match text.parse::<f64>() {
            Ok(n) => {
              // `n g R` is a reference.
              let save = self.at;
              self.skip_space();
              let generation = self.word().to_vec();
              self.skip_space();
              if !generation.is_empty()
                && generation.iter().all(u8::is_ascii_digit)
                && self.data.get(self.at) == Some(&b'R')
                && self
                  .data
                  .get(self.at + 1)
                  .is_none_or(|&b| is_space(b) || is_delimiter(b))
              {
                self.at += 1;
                PdfValue::Ref(n as u32)
              } else {
                self.at = save;
                PdfValue::Number(n)
              }
            },
            Err(_) => PdfValue::Operator(text),
          },
        }
      },
    };
    Ok(Some(value))
  }

  fn literal(&mut self) -> Result<Vec<u8>, String> {
    self.at += 1;
    let mut out = Vec::new();
    let mut depth = 1;
    loop {
      let &b = self
        .data
        .get(self.at)
        .ok_or("a string cut short")?;
      self.at += 1;
      match b {
        b'\\' => {
          let &e = self
            .data
            .get(self.at)
            .ok_or("a string cut short")?;
          self.at += 1;
          match e {
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'b' => out.push(8),
            b'f' => out.push(12),
            b'0'..=b'7' => {
              let mut v = u32::from(e - b'0');
              for _ in 0..2 {
                match self.data.get(self.at) {
                  Some(&d @ b'0'..=b'7') => {
                    v = v * 8 + u32::from(d - b'0');
                    self.at += 1;
                  },
                  _ => break,
                }
              }
              out.push(v as u8);
            },
            b'\r' | b'\n' => {},
            other => out.push(other),
          }
        },
        b'(' => {
          depth += 1;
          out.push(b);
        },
        b')' => {
          depth -= 1;
          if depth == 0 {
            return Ok(out);
          }
          out.push(b);
        },
        _ => out.push(b),
      }
    }
  }
}

/// A font in a PDF.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfFont {
  /// Its name, such as `ABCDEF+SegoeUI`.
  pub name: String,
  /// Its kind, such as `Type0`.
  pub subtype: String,
  /// It carries a font file.
  pub embedded: bool,
  /// It has a `ToUnicode` map.
  pub to_unicode: bool,
}

/// A small PDF reader for tests (M24): it reads the PDFs Dovetail writes,
/// and checks their cross-reference table, so tests can read back the
/// pages, their text through each font's `ToUnicode` map, their fonts and
/// their links.
///
/// It reads PDFs with a plain cross-reference table only, and fails on
/// anything it does not understand: it is not for reading PDFs in
/// applications.
#[derive(Debug)]
pub struct PdfReader {
  objects: BTreeMap<u32, PdfValue>,
  trailer: BTreeMap<String, PdfValue>,
  pages: Vec<u32>,
}

impl PdfReader {
  /// Reads `data`.
  ///
  /// # Errors
  ///
  /// When it is not a PDF this reader can read, or an object is not where
  /// the cross-reference table says.
  pub fn new(data: &[u8]) -> Result<PdfReader, String> {
    if !data.starts_with(b"%PDF-") {
      return Err("no %PDF header".into());
    }
    let at = data
      .windows(9)
      .rposition(|w| w == b"startxref")
      .ok_or("no startxref")?;
    let mut lexer = Lexer { data, at: at + 9 };
    let start = lexer
      .value()?
      .and_then(|v| v.number())
      .ok_or("no startxref number")? as usize;
    let mut lexer = Lexer { data, at: start };
    lexer.skip_space();
    if lexer.word() != b"xref" {
      return Err("no xref table where startxref says".into());
    }
    let mut offsets = BTreeMap::new();
    loop {
      lexer.skip_space();
      let save = lexer.at;
      if lexer.word() == b"trailer" {
        break;
      }
      lexer.at = save;
      let first = lexer
        .value()?
        .and_then(|v| v.number())
        .ok_or("a bad xref section")? as u32;
      let count = lexer
        .value()?
        .and_then(|v| v.number())
        .ok_or("a bad xref section")? as u32;
      for i in 0..count {
        let offset = lexer
          .value()?
          .and_then(|v| v.number())
          .ok_or("a bad xref line")?;
        lexer.value()?;
        lexer.skip_space();
        let kind = lexer.word().to_vec();
        if kind == b"n" {
          offsets.insert(first + i, offset as usize);
        }
      }
    }
    let trailer = match lexer.value()? {
      Some(PdfValue::Dict(d)) => d,
      _ => return Err("no trailer dictionary".into()),
    };
    // Each object, where the table says.
    let mut raw = BTreeMap::new();
    for (&number, &offset) in &offsets {
      let mut l = Lexer { data, at: offset };
      let head = (l.value()?, l.value()?);
      l.skip_space();
      if !matches!(head, (Some(PdfValue::Number(n)), Some(PdfValue::Number(_))) if n as u32 == number)
        || l.word() != b"obj"
      {
        return Err(format!("object {number} is not at {offset}"));
      }
      let value = l.value()?.ok_or("an object cut short")?;
      l.skip_space();
      if l.word() == b"stream" {
        // The data starts after the end of the line.
        if data.get(l.at) == Some(&b'\r') {
          l.at += 1;
        }
        if data.get(l.at) == Some(&b'\n') {
          l.at += 1;
        }
        raw.insert(number, (value, Some(l.at)));
      } else {
        raw.insert(number, (value, None));
      }
    }
    // Streams' lengths may be references, so they are read once all the
    // objects are known.
    let mut objects = BTreeMap::new();
    for (number, (value, stream)) in &raw {
      let value = match (value, stream) {
        (PdfValue::Dict(dict), Some(start)) => {
          let length = match dict.get("Length") {
            Some(PdfValue::Number(n)) => *n as usize,
            Some(PdfValue::Ref(r)) => raw
              .get(r)
              .and_then(|(v, _)| v.number())
              .ok_or(
              "a stream length that is not a number",
            )? as usize,
            _ => return Err(format!("stream {number} has no length")),
          };
          let bytes = data
            .get(*start..start + length)
            .ok_or("a stream past the end")?;
          let filter = dict.get("Filter").and_then(PdfValue::name);
          let decoded = match filter {
            None | Some("DCTDecode") => bytes.to_vec(),
            Some("FlateDecode") => {
              dovetail_image::deflate::decompress(bytes, 1 << 28)
                .map_err(|e| format!("stream {number} does not inflate: {e}"))?
            },
            Some(other) => {
              return Err(format!("a filter this reader lacks: {other}"));
            },
          };
          PdfValue::Stream(dict.clone(), decoded)
        },
        (v, _) => v.clone(),
      };
      objects.insert(*number, value);
    }
    let mut reader = PdfReader { objects, trailer, pages: Vec::new() };
    let root = reader
      .get(reader.trailer.get("Root").ok_or("no Root")?)
      .clone();
    let pages = root
      .dict()
      .and_then(|d| d.get("Pages"))
      .ok_or("no Pages")?
      .clone();
    let mut todo = vec![pages];
    while let Some(node) = todo.pop() {
      let number = match node {
        PdfValue::Ref(n) => n,
        _ => return Err("a page tree node that is not a reference".into()),
      };
      let dict = reader
        .objects
        .get(&number)
        .and_then(PdfValue::dict)
        .ok_or("a missing page tree node")?;
      match dict.get("Type").and_then(PdfValue::name) {
        Some("Page") => reader.pages.push(number),
        Some("Pages") => {
          if let Some(PdfValue::Array(kids)) = dict.get("Kids") {
            todo.extend(kids.iter().rev().cloned());
          }
        },
        _ => return Err("a page tree node of no known type".into()),
      }
    }
    Ok(reader)
  }

  /// The value, following a reference.
  pub fn get<'a>(
    &'a self,
    value: &'a PdfValue,
  ) -> &'a PdfValue {
    match value {
      PdfValue::Ref(n) => self.objects.get(n).unwrap_or(&PdfValue::Null),
      v => v,
    }
  }

  /// Object number `n`.
  pub fn object(
    &self,
    n: u32,
  ) -> Option<&PdfValue> {
    self.objects.get(&n)
  }

  /// How many objects there are.
  pub fn object_count(&self) -> usize {
    self.objects.len()
  }

  /// The document's title.
  pub fn title(&self) -> Option<String> {
    self.info("Title")
  }

  /// The document's author, if it names one.
  pub fn author(&self) -> Option<String> {
    self.info("Author")
  }

  /// A text the document gives about itself, such as its title.
  fn info(
    &self,
    name: &str,
  ) -> Option<String> {
    let info = self.get(self.trailer.get("Info")?);
    match info.dict()?.get(name)? {
      PdfValue::String(bytes) => Some(decode_text(bytes)),
      _ => None,
    }
  }

  /// How many pages there are.
  pub fn page_count(&self) -> usize {
    self.pages.len()
  }

  fn page(
    &self,
    index: usize,
  ) -> Option<&BTreeMap<String, PdfValue>> {
    self.objects.get(self.pages.get(index)?)?.dict()
  }

  /// Page `index`'s width and height in points.
  pub fn page_size(
    &self,
    index: usize,
  ) -> Option<(f32, f32)> {
    match self.get(self.page(index)?.get("MediaBox")?) {
      PdfValue::Array(b) if b.len() == 4 => {
        let n: Vec<f64> = b
          .iter()
          .filter_map(|v| self.get(v).number())
          .collect();
        (n.len() == 4).then(|| ((n[2] - n[0]) as f32, (n[3] - n[1]) as f32))
      },
      _ => None,
    }
  }

  fn resources(
    &self,
    index: usize,
    kind: &str,
  ) -> BTreeMap<String, PdfValue> {
    self
      .page(index)
      .and_then(|p| p.get("Resources"))
      .map(|r| self.get(r))
      .and_then(PdfValue::dict)
      .and_then(|r| r.get(kind))
      .map(|f| self.get(f))
      .and_then(PdfValue::dict)
      .cloned()
      .unwrap_or_default()
  }

  /// The fonts page `index` uses.
  pub fn page_fonts(
    &self,
    index: usize,
  ) -> Vec<PdfFont> {
    self
      .resources(index, "Font")
      .values()
      .filter_map(|f| self.font(f))
      .collect()
  }

  /// The images page `index` uses: their width and height in pixels.
  pub fn page_images(
    &self,
    index: usize,
  ) -> Vec<(u32, u32)> {
    self
      .resources(index, "XObject")
      .values()
      .filter_map(|x| self.get(x).dict())
      .filter(|d| d.get("Subtype").and_then(PdfValue::name) == Some("Image"))
      .map(|d| {
        let n =
          |k: &str| d.get(k).and_then(PdfValue::number).unwrap_or(0.0) as u32;
        (n("Width"), n("Height"))
      })
      .collect()
  }

  fn font(
    &self,
    font: &PdfValue,
  ) -> Option<PdfFont> {
    let d = self.get(font).dict()?;
    let name = d
      .get("BaseFont")
      .and_then(PdfValue::name)
      .unwrap_or("")
      .to_owned();
    let subtype = d
      .get("Subtype")
      .and_then(PdfValue::name)
      .unwrap_or("")
      .to_owned();
    let descriptor = |d: &BTreeMap<String, PdfValue>| {
      d.get("FontDescriptor")
        .map(|f| self.get(f))
        .and_then(PdfValue::dict)
        .is_some_and(|f| {
          ["FontFile", "FontFile2", "FontFile3"]
            .iter()
            .any(|k| f.contains_key(*k))
        })
    };
    let embedded = descriptor(d)
      || matches!(d.get("DescendantFonts").map(|v| self.get(v)), Some(PdfValue::Array(k))
        if k.iter().filter_map(|f| self.get(f).dict()).any(descriptor));
    Some(PdfFont {
      name,
      subtype,
      embedded,
      to_unicode: d.contains_key("ToUnicode"),
    })
  }

  /// Each link on page `index`: where it links to.
  pub fn page_links(
    &self,
    index: usize,
  ) -> Vec<String> {
    let Some(PdfValue::Array(annots)) = self
      .page(index)
      .and_then(|p| p.get("Annots"))
      .map(|a| self.get(a))
    else {
      return Vec::new();
    };
    annots
      .iter()
      .filter_map(|a| self.get(a).dict())
      .filter_map(|a| a.get("A").map(|x| self.get(x)))
      .filter_map(PdfValue::dict)
      .filter_map(|a| match a.get("URI") {
        Some(PdfValue::String(s)) => {
          Some(String::from_utf8_lossy(s).into_owned())
        },
        _ => None,
      })
      .collect()
  }

  /// The text of page `index`, read through each font's `ToUnicode` map,
  /// with a new line wherever the text moves to another baseline.
  ///
  /// # Errors
  ///
  /// When the page's content cannot be read.
  pub fn page_text(
    &self,
    index: usize,
  ) -> Result<String, String> {
    let page = self.page(index).ok_or("no such page")?;
    let mut content = Vec::new();
    match page.get("Contents").map(|c| self.get(c)) {
      Some(PdfValue::Stream(_, data)) => content.extend_from_slice(data),
      Some(PdfValue::Array(parts)) => {
        for p in parts {
          if let PdfValue::Stream(_, data) = self.get(p) {
            content.extend_from_slice(data);
            content.push(b'\n');
          }
        }
      },
      _ => {},
    }
    let fonts = self.resources(index, "Font");
    let mut maps: BTreeMap<String, BTreeMap<u32, String>> = BTreeMap::new();
    for (name, font) in &fonts {
      let map = self
        .get(font)
        .dict()
        .and_then(|d| d.get("ToUnicode"))
        .map(|t| self.get(t))
        .map(|t| match t {
          PdfValue::Stream(_, data) => to_unicode_map(data),
          _ => BTreeMap::new(),
        })
        .unwrap_or_default();
      maps.insert(name.clone(), map);
    }
    let mut out = String::new();
    let mut lexer = Lexer { data: &content, at: 0 };
    let mut operands: Vec<PdfValue> = Vec::new();
    let mut font = String::new();
    let mut y: Option<f64> = None;
    let mut last_y: Option<f64> = None;
    let show = |bytes: &[u8], font: &str, out: &mut String| {
      let map = maps.get(font);
      for code in bytes.chunks(2) {
        let c = u32::from(code[0]) << 8 | u32::from(*code.get(1).unwrap_or(&0));
        match map.and_then(|m| m.get(&c)) {
          Some(t) => out.push_str(t),
          None => out.push('\u{FFFD}'),
        }
      }
    };
    while let Some(v) = lexer.value()? {
      let PdfValue::Operator(op) = v else {
        operands.push(v);
        continue;
      };
      match op.as_str() {
        "Tf" => {
          if let Some(PdfValue::Name(n)) = operands.first() {
            font.clone_from(n);
          }
        },
        "Tm" => y = operands.get(5).and_then(PdfValue::number),
        "Td" | "TD" => {
          y = Some(
            y.unwrap_or(0.0)
              + operands
                .get(1)
                .and_then(PdfValue::number)
                .unwrap_or(0.0),
          )
        },
        "TJ" | "Tj" | "'" | "\"" => {
          if last_y.is_some() && last_y != y {
            out.push('\n');
          }
          last_y = y;
          for o in &operands {
            match o {
              PdfValue::String(s) => show(s, &font, &mut out),
              PdfValue::Array(items) => {
                for i in items {
                  if let PdfValue::String(s) = i {
                    show(s, &font, &mut out);
                  }
                }
              },
              _ => {},
            }
          }
        },
        _ => {},
      }
      operands.clear();
    }
    Ok(out)
  }
}

/// A text string: UTF-16 after a byte order mark, or bytes as Latin-1.
fn decode_text(bytes: &[u8]) -> String {
  if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
    let units: Vec<u16> = rest
      .chunks(2)
      .map(|p| u16::from_be_bytes([p[0], *p.get(1).unwrap_or(&0)]))
      .collect();
    String::from_utf16_lossy(&units)
  } else {
    bytes.iter().map(|&b| char::from(b)).collect()
  }
}

fn utf16(bytes: &[u8]) -> String {
  let units: Vec<u16> = bytes
    .chunks(2)
    .map(|p| u16::from_be_bytes([p[0], *p.get(1).unwrap_or(&0)]))
    .collect();
  String::from_utf16_lossy(&units)
}

fn code(bytes: &[u8]) -> u32 {
  bytes
    .iter()
    .fold(0, |v, &b| v << 8 | u32::from(b))
}

/// A `ToUnicode` map: its `bfchar` and `bfrange` entries.
fn to_unicode_map(data: &[u8]) -> BTreeMap<u32, String> {
  let mut map = BTreeMap::new();
  let mut lexer = Lexer { data, at: 0 };
  let mut values = Vec::new();
  let mut section = "";
  while let Ok(Some(v)) = lexer.value() {
    match v {
      PdfValue::Operator(op) => {
        match (section, op.as_str()) {
          (_, "beginbfchar") => section = "char",
          (_, "beginbfrange") => section = "range",
          ("char", "endbfchar") => {
            for pair in values.chunks(2) {
              if let [PdfValue::String(c), PdfValue::String(t)] = pair {
                map.insert(code(c), utf16(t));
              }
            }
            section = "";
          },
          ("range", "endbfrange") => {
            for triple in values.chunks(3) {
              match triple {
                [
                  PdfValue::String(lo),
                  PdfValue::String(hi),
                  PdfValue::String(t),
                ] => {
                  let (lo, hi) = (code(lo), code(hi));
                  let mut units: Vec<u16> = t
                    .chunks(2)
                    .map(|p| {
                      u16::from_be_bytes([p[0], *p.get(1).unwrap_or(&0)])
                    })
                    .collect();
                  for c in lo..=hi.min(lo + 0xFFFF) {
                    map.insert(c, String::from_utf16_lossy(&units));
                    if let Some(last) = units.last_mut() {
                      *last = last.wrapping_add(1);
                    }
                  }
                },
                [
                  PdfValue::String(lo),
                  PdfValue::String(_),
                  PdfValue::Array(ts),
                ] => {
                  let lo = code(lo);
                  for (i, t) in ts.iter().enumerate() {
                    if let PdfValue::String(t) = t {
                      map.insert(lo + i as u32, utf16(t));
                    }
                  }
                },
                _ => {},
              }
            }
            section = "";
          },
          _ => {},
        }
        values.clear();
      },
      v => {
        if !section.is_empty() {
          values.push(v);
        }
      },
    }
  }
  map
}
