//! A package's messages in each of its languages, and the text of one
//! message in a locale (M22, D0037).

use std::collections::HashSet;
use std::fmt;
use std::sync::{Mutex, OnceLock, RwLock};

use dovetail_core::Locale;

use crate::fluent::{self, Element, Key, MessageFileError, Pattern, Resource};
use crate::{
  NumberFormat, PluralOperands, PluralRules, cldr, direction_of, locale,
};

/// A value given to a message's placeholder, such as `$name` or `$count`.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
  /// Text, which a select matches against a variant's name.
  Text(String),
  /// A number, as written. A select matches it against a variant's
  /// number, then against its plural category.
  Number(String),
}

impl fmt::Display for Arg {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    match self {
      Arg::Text(t) | Arg::Number(t) => f.write_str(t),
    }
  }
}

impl From<&str> for Arg {
  fn from(text: &str) -> Self {
    Arg::Text(text.to_owned())
  }
}

impl From<String> for Arg {
  fn from(text: String) -> Self {
    Arg::Text(text)
  }
}

impl From<&String> for Arg {
  fn from(text: &String) -> Self {
    Arg::Text(text.clone())
  }
}

macro_rules! numbers {
  ($($t:ty),*) => {$(
    impl From<$t> for Arg {
      fn from(n: $t) -> Self {
        Arg::Number(n.to_string())
      }
    }
  )*};
}

numbers!(
  i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64
);

/// A package's messages: a file of them for each language, read once when
/// first used. The [`messages!`](crate::messages) macro makes it from the
/// package's `messages` folder.
pub struct Messages {
  package: &'static str,
  files: &'static [(&'static str, &'static str)],
  read: OnceLock<Vec<Read>>,
}

/// One file, read.
struct Read {
  /// Its language, as a tag such as `de` or `pt-BR`.
  tag: String,
  resource: Resource,
  errors: Vec<MessageFileError>,
}

impl fmt::Debug for Messages {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    let languages: Vec<&str> = self.files.iter().map(|f| f.0).collect();
    f.debug_struct("Messages")
      .field("package", &self.package)
      .field("languages", &languages)
      .finish()
  }
}

/// The language messages fall back to when no other has them.
const BASE: &str = "en";

impl Messages {
  /// The messages of `package`: each file's language, such as `de` or
  /// `pt-BR`, and its text. One of them should be English, `en`, which
  /// the others fall back to.
  pub const fn new(
    package: &'static str,
    files: &'static [(&'static str, &'static str)],
  ) -> Messages {
    Messages { package, files, read: OnceLock::new() }
  }

  /// The package the messages belong to.
  pub fn package(&self) -> &'static str {
    self.package
  }

  /// The languages there are messages for, as tags.
  pub fn languages(&self) -> impl Iterator<Item = &'static str> {
    self.files.iter().map(|f| f.0)
  }

  fn read(&self) -> &[Read] {
    self.read.get_or_init(|| {
      self
        .files
        .iter()
        .map(|(tag, text)| {
          let name = format!("{}/messages/{tag}.ftl", self.package);
          let (resource, errors) = fluent::parse(&name, text);
          let tag = Locale::parse(tag)
            .map_or_else(|_| (*tag).to_owned(), |l| l.to_string());
          Read { tag, resource, errors }
        })
        .collect()
    })
  }

  /// The files to look in for `locale`, best first: its own, its parents'
  /// in the CLDR, its language's, then English. For each language, the
  /// files of the overrides of this package come before its own.
  fn chain(
    &self,
    locale: Locale,
  ) -> Vec<&Read> {
    let overrides = overrides_of(self);
    let mut tags = vec![locale.to_string()];
    let mut data = Some(cldr::find(&tags[0]));
    while let Some(d) = data {
      tags.push(d.tag.to_owned());
      data = d
        .parent
        .map(|p| &cldr::tables::LOCALES[usize::from(p)]);
    }
    tags.push(locale.language().to_owned());
    tags.push(BASE.to_owned());
    let mut chain: Vec<&Read> = Vec::new();
    for tag in tags {
      for messages in overrides.iter().copied().chain([self]) {
        if let Some(r) = messages.read().iter().find(|r| r.tag == tag)
          && !chain.iter().any(|c| std::ptr::eq(*c, r))
        {
          chain.push(r);
        }
      }
    }
    chain
  }

  /// The text of the message `key` in `locale`, with `args` put in its
  /// placeholders. `key` is a message's name, or `name.attribute`.
  ///
  /// A message the locale's file lacks comes from the next file in its
  /// chain: `pt-BR`, then `pt`, then English. A message no file has is
  /// written as its key. In a debug build, either prints a warning once.
  ///
  /// Numbers are written in `locale`'s way.
  pub fn format(
    &self,
    locale: Locale,
    key: &str,
    args: &[(&str, Arg)],
  ) -> String {
    self.write(locale, NumberFormat::new(locale), key, args)
  }

  /// [`Messages::format`], with numbers written by `numbers`.
  fn write(
    &self,
    locale: Locale,
    numbers: NumberFormat,
    key: &str,
    args: &[(&str, Arg)],
  ) -> String {
    let (id, attribute) = match key.split_once('.') {
      Some((id, attribute)) => (id, Some(attribute)),
      None => (key, None),
    };
    let chain = self.chain(locale);
    let language =
      |r: &Read| r.tag.split('-').next() == Some(locale.language());
    let found = chain.iter().find_map(|r| {
      let pattern = r.resource.messages.get(id)?.part(attribute)?;
      Some((*r, pattern))
    });
    let Some((read, pattern)) = found else {
      self.warn(format!("no message `{key}` in {locale}"));
      return key.to_owned();
    };
    if !chain.iter().any(|r| language(r)) {
      // One warning for a language with no messages at all.
      self.warn(format!(
        "no messages in {}; using {}'s",
        locale.language(),
        read.tag
      ));
    } else if !language(read) {
      self.warn(format!(
        "no message `{key}` in {locale}; using {}'s",
        read.tag
      ));
    }
    let mut out = String::new();
    let mut writer = Writer {
      messages: self,
      locale,
      numbers,
      key,
      args,
      isolate: direction_of(locale).is_right_to_left(),
    };
    writer.pattern(pattern, &mut out);
    out
  }

  /// Makes these messages override those of the package they name, for
  /// every component that uses them from now on: an application that wants
  /// other words for `dovetail-controls`' messages makes messages named
  /// `dovetail-controls` and calls this, usually through
  /// [`override_messages!`](crate::override_messages). A message they lack
  /// comes from the package as before. Those given last are looked in
  /// first.
  pub fn override_package(&'static self) {
    let mut all = OVERRIDES
      .write()
      .unwrap_or_else(|e| e.into_inner());
    if !all.iter().any(|m| std::ptr::eq(*m, self)) {
      all.insert(0, self);
    }
  }

  /// Prints `what` to stderr once, in a debug build.
  fn warn(
    &self,
    what: String,
  ) {
    if cfg!(debug_assertions) {
      static WARNED: Mutex<Option<HashSet<String>>> = Mutex::new(None);
      let what = format!("{}: {what}", self.package);
      let mut warned = WARNED.lock().unwrap_or_else(|e| e.into_inner());
      if warned
        .get_or_insert_default()
        .insert(what.clone())
      {
        dovetail::warning!("locale", "{what}");
      }
    }
  }

  /// The messages and attributes English has that the file for `tag`, such
  /// as `de`, lacks, as keys such as `save` and `save.tooltip`. All of
  /// English's when there is no such file.
  pub fn missing(
    &self,
    tag: &str,
  ) -> Vec<String> {
    let read = self.read();
    let tag =
      Locale::parse(tag).map_or_else(|_| tag.to_owned(), |l| l.to_string());
    let Some(base) = read.iter().find(|r| r.tag == BASE) else {
      return Vec::new();
    };
    let theirs = read.iter().find(|r| r.tag == tag);
    let mut out = Vec::new();
    for (id, message) in &base.resource.messages {
      let other = theirs.and_then(|r| r.resource.messages.get(id));
      if message.value.is_some() && other.is_none_or(|m| m.value.is_none()) {
        out.push(id.clone());
      }
      for (name, _) in &message.attributes {
        if other.and_then(|m| m.part(Some(name))).is_none() {
          out.push(format!("{id}.{name}"));
        }
      }
    }
    out.sort();
    out
  }

  /// What is wrong in the files: each error in reading them, each message
  /// or attribute that English does not have, and each placeholder a
  /// translation uses that English's does not. A message a translation
  /// lacks is not wrong: English's is used.
  pub fn check(&self) -> Vec<MessageFileError> {
    let read = self.read();
    let mut problems: Vec<MessageFileError> = read
      .iter()
      .flat_map(|r| r.errors.iter().cloned())
      .collect();
    let Some(base) = read.iter().find(|r| r.tag == BASE) else {
      problems.push(MessageFileError {
        file: format!("{}/messages/{BASE}.ftl", self.package),
        line: 1,
        column: 1,
        message: "there are no English messages to fall back to".into(),
      });
      return problems;
    };
    for r in read.iter().filter(|r| r.tag != BASE) {
      let file = format!("{}/messages/{}.ftl", self.package, r.tag);
      let mut ids: Vec<_> = r.resource.messages.iter().collect();
      ids.sort_by_key(|(id, m)| (m.line, id.as_str()));
      for (id, message) in ids {
        let problem = |message: String| MessageFileError {
          file: file.clone(),
          line: 0,
          column: 0,
          message,
        };
        let Some(english) = base.resource.messages.get(id) else {
          problems.push(MessageFileError {
            line: message.line,
            column: 1,
            ..problem(format!("`{id}` is not in English's messages"))
          });
          continue;
        };
        let parts = std::iter::once((None, message.value.as_ref())).chain(
          message
            .attributes
            .iter()
            .map(|(n, p)| (Some(n.as_str()), Some(p))),
        );
        for (attribute, pattern) in parts {
          let Some(pattern) = pattern else {
            continue;
          };
          let key =
            attribute.map_or_else(|| id.clone(), |a| format!("{id}.{a}"));
          let Some(theirs) = english.part(attribute) else {
            problems.push(MessageFileError {
              line: message.line,
              column: 1,
              ..problem(format!("`{key}` is not in English's messages"))
            });
            continue;
          };
          let known = variables(theirs);
          for v in variables(pattern) {
            if !known.contains(&v) {
              problems.push(MessageFileError {
                line: message.line,
                column: 1,
                ..problem(format!(
                  "`{key}` uses `${v}`, which English's does not"
                ))
              });
            }
          }
        }
      }
    }
    problems
  }
}

/// The messages that override others, newest first.
static OVERRIDES: RwLock<Vec<&'static Messages>> = RwLock::new(Vec::new());

/// The overrides of `messages`' package, other than itself.
fn overrides_of(messages: &Messages) -> Vec<&'static Messages> {
  let all = OVERRIDES
    .read()
    .unwrap_or_else(|e| e.into_inner());
  all
    .iter()
    .copied()
    .filter(|m| m.package == messages.package && !std::ptr::eq(*m, messages))
    .collect()
}

/// The variables a pattern uses, including those that choose variants.
fn variables(pattern: &Pattern) -> Vec<String> {
  let mut out = Vec::new();
  for element in pattern {
    match element {
      Element::Variable(v) => out.push(v.clone()),
      Element::Select { variable, variants, .. } => {
        out.push(variable.clone());
        for (_, p) in variants {
          out.extend(variables(p));
        }
      },
      Element::Text(_) | Element::Literal(_) => {},
    }
  }
  out.sort();
  out.dedup();
  out
}

/// A number, given as Rust writes it, in the locale's way, with as many
/// decimals as it was given.
fn number(
  numbers: NumberFormat,
  written: &str,
) -> String {
  match written.parse::<f64>() {
    Ok(value) if value.is_finite() => {
      let decimals = written
        .split_once('.')
        .map_or(0, |(_, f)| f.len());
      numbers.fixed(value, decimals)
    },
    _ => written.to_owned(),
  }
}

/// Writes a pattern with its placeholders filled in.
struct Writer<'a> {
  messages: &'a Messages,
  locale: Locale,
  numbers: NumberFormat,
  key: &'a str,
  args: &'a [(&'a str, Arg)],
  /// Placeholders are isolated with U+2068 and U+2069, so a name in
  /// another script does not reorder the text around it.
  isolate: bool,
}

impl Writer<'_> {
  fn arg(
    &self,
    name: &str,
  ) -> Option<&Arg> {
    let arg = self
      .args
      .iter()
      .find(|(n, _)| *n == name)
      .map(|(_, a)| a);
    if arg.is_none() {
      self
        .messages
        .warn(format!("`{}` was given no `${name}`", self.key));
    }
    arg
  }

  fn pattern(
    &mut self,
    pattern: &Pattern,
    out: &mut String,
  ) {
    for element in pattern {
      match element {
        Element::Text(t) | Element::Literal(t) => out.push_str(t),
        Element::Variable(name) => {
          if self.isolate {
            out.push('\u{2068}');
          }
          match self.arg(name) {
            Some(Arg::Number(n)) => out.push_str(&number(self.numbers, n)),
            Some(Arg::Text(t)) => out.push_str(t),
            None => {
              out.push_str("{$");
              out.push_str(name);
              out.push('}');
            },
          }
          if self.isolate {
            out.push('\u{2069}');
          }
        },
        Element::Select { variable, variants, default } => {
          let chosen = self
            .arg(variable)
            .and_then(|arg| self.choose(arg, variants));
          let (_, p) = &variants[chosen.unwrap_or(*default)];
          self.pattern(p, out);
        },
      }
    }
  }

  /// The variant `arg` chooses: one with its number, or its plural
  /// category, or (for text) its name.
  fn choose(
    &self,
    arg: &Arg,
    variants: &[(Key, Pattern)],
  ) -> Option<usize> {
    let index = |key: &Key| variants.iter().position(|(k, _)| k == key);
    match arg {
      Arg::Text(t) => index(&Key::Name(t.clone())),
      Arg::Number(n) => {
        let value = n.parse::<f64>().ok();
        let exact = variants.iter().position(|(k, _)| {
          matches!(k, Key::Number(m) if m.parse::<f64>().ok() == value && value.is_some())
        });
        exact.or_else(|| {
          let operands = n.parse::<PluralOperands>().ok()?;
          let category =
            PluralRules::cardinal(&self.locale.to_string()).category(operands);
          index(&Key::Name(category.name().to_owned()))
        })
      },
    }
  }
}

/// Fails when `messages` has a file that cannot be read, a message or
/// placeholder English lacks or, with `complete`, a language that lacks
/// one of English's messages; what the test [`messages!`](crate::messages)
/// makes calls.
///
/// # Panics
///
/// When any of those is so, listing them.
pub fn assert_messages(
  messages: &Messages,
  complete: bool,
) {
  let mut problems: Vec<String> = messages
    .check()
    .iter()
    .map(ToString::to_string)
    .collect();
  if complete {
    for tag in messages.languages() {
      let missing = messages.missing(tag);
      if !missing.is_empty() {
        problems.push(format!(
          "{}/messages/{tag}.ftl lacks {}",
          messages.package(),
          missing.join(", ")
        ));
      }
    }
  }
  assert!(
    problems.is_empty(),
    "the messages are not right:\n{}",
    problems.join("\n")
  );
}

/// The text of `key` in the locale of the component that is building; what
/// [`tr!`](crate::tr) calls.
pub fn translate(
  messages: &Messages,
  key: &str,
  args: &[(&str, Arg)],
) -> String {
  messages.write(locale(), NumberFormat::current(), key, args)
}

#[cfg(test)]
mod tests {
  use super::*;

  static MESSAGES: Messages = Messages::new(
    "test",
    &[
      ("en", include_str!("../tests/data/messages/en.ftl")),
      ("de", include_str!("../tests/data/messages/de.ftl")),
      ("pt", include_str!("../tests/data/messages/pt.ftl")),
      ("pt-PT", include_str!("../tests/data/messages/pt-PT.ftl")),
      ("ar", include_str!("../tests/data/messages/ar.ftl")),
    ],
  );

  fn tag(t: &str) -> Locale {
    Locale::parse(t).unwrap()
  }

  fn say(
    locale: &str,
    key: &str,
    args: &[(&str, Arg)],
  ) -> String {
    MESSAGES.format(tag(locale), key, args)
  }

  #[test]
  fn messages_fill_their_placeholders() {
    assert_eq!(say("en", "hello", &[("name", "Ada".into())]), "Hello, Ada!");
    assert_eq!(
      say("de-AT", "hello", &[("name", "Ada".into())]),
      "Hallo, Ada!"
    );
    assert_eq!(say("en", "save.tooltip", &[]), "Save the document");
    assert_eq!(say("en", "hello", &[]), "Hello, {$name}!");
  }

  #[test]
  fn locales_fall_back_through_their_parents_to_english() {
    // Brazil has no file of its own, so it uses Portuguese's.
    assert_eq!(say("pt-BR", "save", &[]), "Salvar");
    // Angola's parent in the CLDR is pt-PT.
    assert_eq!(say("pt-AO", "save", &[]), "Guardar");
    // German lacks `save.tooltip`, Japanese everything.
    assert_eq!(say("de", "save.tooltip", &[]), "Save the document");
    assert_eq!(say("ja", "save", &[]), "Save");
    assert_eq!(say("en", "missing", &[]), "missing");
  }

  #[test]
  fn numbers_choose_exact_variants_then_plural_categories() {
    let files = |locale: &str, n: Arg| say(locale, "files", &[("count", n)]);
    assert_eq!(files("en", 0.into()), "No files");
    assert_eq!(files("en", 1.into()), "One file");
    assert_eq!(files("en", 2.into()), "2 files");
    assert_eq!(files("en", 1.5.into()), "1.5 files");
    assert_eq!(files("en", 1234.into()), "1,234 files");
    assert_eq!(files("fr", 1234.into()), "1\u{202f}234 files");
    let ar = |n: u32| say("ar", "files", &[("count", n.into())]);
    assert_eq!(ar(1), "ملف واحد");
    assert_eq!(ar(2), "ملفان");
    assert_eq!(ar(3), "\u{2068}3\u{2069} ملفات");
    assert_eq!(ar(11), "\u{2068}11\u{2069} ملفًا");
    assert_eq!(ar(100), "\u{2068}100\u{2069} ملف");
    let kind = |k: &str| say("en", "kind", &[("kind", k.into())]);
    assert_eq!(
      (kind("pcb"), kind("other")),
      ("A board".into(), "A document".into())
    );
  }

  #[test]
  fn an_override_replaces_some_messages_of_a_package() {
    static PACKAGE: Messages = Messages::new(
      "other",
      &[
        ("en", "save = Save\nopen = Open\n"),
        ("de", "save = Speichern\nopen = Öffnen\n"),
      ],
    );
    static OVERRIDE: Messages =
      Messages::new("other", &[("de", "save = Sichern\n")]);
    assert_eq!(PACKAGE.format(tag("de"), "save", &[]), "Speichern");
    OVERRIDE.override_package();
    assert_eq!(PACKAGE.format(tag("de-AT"), "save", &[]), "Sichern");
    // What the override lacks comes from the package, in its language.
    assert_eq!(PACKAGE.format(tag("de"), "open", &[]), "Öffnen");
    assert_eq!(PACKAGE.format(tag("en"), "save", &[]), "Save");
    // Other packages are not touched.
    assert_eq!(say("de", "save", &[]), "Speichern");
  }

  #[test]
  fn missing_messages_are_listed() {
    assert_eq!(MESSAGES.missing("de"), ["kind", "save.tooltip"]);
    assert_eq!(
      MESSAGES.missing("pt-PT"),
      ["files", "hello", "kind", "save.tooltip"]
    );
    assert_eq!(MESSAGES.missing("en"), Vec::<String>::new());
    assert_eq!(MESSAGES.missing("ja").len(), 5);
  }

  #[test]
  fn checks_find_what_is_wrong_in_the_files() {
    let problems: Vec<String> = MESSAGES
      .check()
      .iter()
      .map(ToString::to_string)
      .collect();
    assert_eq!(
      problems,
      [
        "test/messages/de.ftl:5:1: `extra` is not in English's messages",
        "test/messages/de.ftl:6:1: `files` uses `$number`, which English's does not",
      ]
    );
  }
}
