//! A locale's tag, and the direction a layout runs (M22, D0037). The data
//! for each locale, messages and formats are in `dovetail-locale`; core
//! holds only these, so layout and the desktop can read them.

use std::fmt;
use std::str::FromStr;

/// A language, with an optional script and region: `en`, `en-GB`,
/// `zh-Hant-TW` or `sr-Latn`. It is checked when made, and small enough
/// to copy.
///
/// Variants and extensions of a tag (`-u-nu-arab`, `-valencia`) are
/// dropped. Parts are written as BCP 47 writes them: the language in lower
/// case, the script capitalised, the region in upper case.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Locale {
  /// Two or three letters, then zeros.
  language: [u8; 3],
  /// Four letters, or zeros for none.
  script: [u8; 4],
  /// Two letters or three digits, then zeros, or zeros for none.
  region: [u8; 3],
}

impl Locale {
  /// English, with no region: what is used where nothing chooses a
  /// locale, as in tests.
  pub const ENGLISH: Locale = Locale {
    language: *b"en\0",
    script: [0; 4],
    region: [0; 3],
  };

  /// The locale a tag names. It takes `-` or `_` between parts, and drops
  /// what a POSIX locale adds after `.` or `@`, so `ar_EG.UTF-8` is
  /// `ar-EG`.
  ///
  /// # Errors
  ///
  /// [`LocaleError`] when the tag does not start with a language of two
  /// or three letters, or a script or region is not well formed. `C` and
  /// `POSIX`, which Linux uses for no locale, are errors too.
  pub fn parse(tag: &str) -> Result<Locale, LocaleError> {
    let error = || LocaleError(tag.to_owned());
    let base = tag.split(['.', '@']).next().unwrap_or("");
    let mut parts = base.split(['-', '_']);
    let language = parts.next().unwrap_or("");
    if !(2..=3).contains(&language.len())
      || !language.bytes().all(|b| b.is_ascii_alphabetic())
    {
      return Err(error());
    }
    let mut locale = Locale {
      language: [0; 3],
      script: [0; 4],
      region: [0; 3],
    };
    copy_into(&mut locale.language, language, u8::to_ascii_lowercase);
    let mut next = parts.next();
    if let Some(script) = next
      .filter(|p| p.len() == 4 && p.bytes().all(|b| b.is_ascii_alphabetic()))
    {
      copy_into(&mut locale.script, script, u8::to_ascii_lowercase);
      locale.script[0] = locale.script[0].to_ascii_uppercase();
      next = parts.next();
    }
    if let Some(region) = next {
      let letters =
        region.len() == 2 && region.bytes().all(|b| b.is_ascii_alphabetic());
      let digits =
        region.len() == 3 && region.bytes().all(|b| b.is_ascii_digit());
      let alphanumeric = region.bytes().all(|b| b.is_ascii_alphanumeric());
      let variant = alphanumeric
        && ((5..=8).contains(&region.len())
          || (region.len() == 4 && region.as_bytes()[0].is_ascii_digit()));
      let extension =
        region.len() == 1 && alphanumeric && parts.next().is_some();
      if letters || digits {
        copy_into(&mut locale.region, region, u8::to_ascii_uppercase);
      } else if !variant && !extension {
        return Err(error());
      }
    }
    Ok(locale)
  }

  /// The language, such as `en` or `fil`.
  pub fn language(&self) -> &str {
    text(&self.language)
  }

  /// The script, such as `Hant` or `Latn`, when the tag gives one.
  pub fn script(&self) -> Option<&str> {
    Some(text(&self.script)).filter(|s| !s.is_empty())
  }

  /// The region, such as `GB` or `419`, when the tag gives one.
  pub fn region(&self) -> Option<&str> {
    Some(text(&self.region)).filter(|s| !s.is_empty())
  }

  /// The same locale with no region: `pt-BR` gives `pt`.
  pub fn without_region(self) -> Locale {
    Locale { region: [0; 3], ..self }
  }
}

impl Default for Locale {
  /// [`Locale::ENGLISH`].
  fn default() -> Self {
    Locale::ENGLISH
  }
}

/// Copies the ASCII `part` into `into`, changing each byte with `case`.
fn copy_into(
  into: &mut [u8],
  part: &str,
  case: fn(&u8) -> u8,
) {
  for (to, from) in into.iter_mut().zip(part.bytes()) {
    *to = case(&from);
  }
}

/// The ASCII before the first zero.
fn text(bytes: &[u8]) -> &str {
  let len = bytes
    .iter()
    .position(|&b| b == 0)
    .unwrap_or(bytes.len());
  std::str::from_utf8(&bytes[..len]).unwrap_or("")
}

impl fmt::Display for Locale {
  /// The tag, such as `zh-Hant-TW`.
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str(self.language())?;
    for part in [self.script(), self.region()]
      .into_iter()
      .flatten()
    {
      write!(f, "-{part}")?;
    }
    Ok(())
  }
}

impl fmt::Debug for Locale {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    write!(f, "Locale({self})")
  }
}

impl FromStr for Locale {
  type Err = LocaleError;

  fn from_str(tag: &str) -> Result<Self, Self::Err> {
    Locale::parse(tag)
  }
}

/// Text that is not a locale's tag (see [`Locale::parse`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocaleError(String);

impl fmt::Display for LocaleError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    write!(
      f,
      "{:?} is not a locale such as en, en-GB or zh-Hant-TW",
      self.0
    )
  }
}

impl std::error::Error for LocaleError {}

/// The way a layout runs across: left to right, as for English, or right
/// to left, as for Arabic and Hebrew, where rows and alignment are
/// mirrored (M22).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LayoutDirection {
  /// From the left. The default.
  #[default]
  LeftToRight,
  /// From the right.
  RightToLeft,
}

impl LayoutDirection {
  /// True for [`LayoutDirection::RightToLeft`].
  pub fn is_right_to_left(self) -> bool {
    self == LayoutDirection::RightToLeft
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn tag(text: &str) -> String {
    Locale::parse(text).unwrap().to_string()
  }

  #[test]
  fn tags_are_read_and_written_as_bcp_47_writes_them() {
    assert_eq!(tag("en"), "en");
    assert_eq!(tag("EN_gb"), "en-GB");
    assert_eq!(tag("zh-hant-tw"), "zh-Hant-TW");
    assert_eq!(tag("ar_EG.UTF-8"), "ar-EG");
    assert_eq!(tag("sr_RS@latin"), "sr-RS");
    assert_eq!(tag("es-419"), "es-419");
    assert_eq!(tag("ca-ES-valencia"), "ca-ES");
    assert_eq!(tag("de-DE-u-co-phonebk"), "de-DE");
    assert_eq!(tag("fil"), "fil");
    let l = Locale::parse("zh-Hant-TW").unwrap();
    assert_eq!(
      (l.language(), l.script(), l.region()),
      ("zh", Some("Hant"), Some("TW"))
    );
    assert_eq!(l.without_region().to_string(), "zh-Hant");
    assert_eq!(format!("{:?}", Locale::ENGLISH), "Locale(en)");
    for bad in [
      "", "C", "POSIX", "e", "engl", "en-G", "en-GBR1", "1a",
    ] {
      assert!(Locale::parse(bad).is_err(), "{bad}");
    }
  }
}
