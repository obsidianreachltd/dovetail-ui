//! Plural rules from the CLDR (UTS #35, part 3): which form of a word a
//! number takes in a language, such as "1 file" and "2 files" in English,
//! or six forms in Arabic.

use std::fmt;
use std::str::FromStr;

use crate::cldr;

/// The plural form a number takes. Each language uses some of these, and
/// every language uses `Other`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PluralCategory {
  /// As for 0 in Arabic and Welsh.
  Zero,
  /// As for 1 in English, or 21 in Russian.
  One,
  /// As for 2 in Arabic and Slovenian.
  Two,
  /// As for 2 to 4 in Czech and Polish.
  Few,
  /// As for 5 to 20 in Russian, or large round numbers in French.
  Many,
  /// Every other number.
  Other,
}

impl PluralCategory {
  /// The category's name in CLDR and in message files: `zero`, `one`,
  /// `two`, `few`, `many` or `other`.
  pub fn name(self) -> &'static str {
    match self {
      PluralCategory::Zero => "zero",
      PluralCategory::One => "one",
      PluralCategory::Two => "two",
      PluralCategory::Few => "few",
      PluralCategory::Many => "many",
      PluralCategory::Other => "other",
    }
  }

  /// The category called `name`, as [`name`](Self::name) gives it.
  pub fn from_name(name: &str) -> Option<PluralCategory> {
    Some(match name {
      "zero" => PluralCategory::Zero,
      "one" => PluralCategory::One,
      "two" => PluralCategory::Two,
      "few" => PluralCategory::Few,
      "many" => PluralCategory::Many,
      "other" => PluralCategory::Other,
      _ => return None,
    })
  }
}

impl fmt::Display for PluralCategory {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str(self.name())
  }
}

/// The parts of a number that plural rules read. The digits shown matter:
/// in English "1 file" but "1.0 files", so a number is given as it will
/// be written, such as `"1.50".parse()`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PluralOperands {
  /// The whole part, without its sign (CLDR's `i`).
  integer: u64,
  /// The digits shown after the point, as a number (`f`).
  fraction: u64,
  /// How many digits are shown after the point (`v`).
  fraction_digits: u32,
  /// The power of ten of compact notation, as in 1.2 million (`e`).
  exponent: u32,
}

impl PluralOperands {
  /// The value of `operand`. `None` for `n` when the number has a
  /// fraction, which no whole-number range in a rule can match.
  fn get(
    self,
    operand: Operand,
  ) -> Option<u64> {
    let trimmed = || {
      let mut f = self.fraction;
      let mut w = self.fraction_digits;
      while w > 0 && f.is_multiple_of(10) {
        f /= 10;
        w -= 1;
      }
      (f, u64::from(w))
    };
    Some(match operand {
      Operand::N if self.fraction != 0 => return None,
      Operand::N | Operand::I => self.integer,
      Operand::V => u64::from(self.fraction_digits),
      Operand::W => trimmed().1,
      Operand::F => self.fraction,
      Operand::T => trimmed().0,
      Operand::E => u64::from(self.exponent),
    })
  }
}

impl From<u64> for PluralOperands {
  fn from(n: u64) -> Self {
    PluralOperands { integer: n, ..Default::default() }
  }
}

impl From<i64> for PluralOperands {
  fn from(n: i64) -> Self {
    PluralOperands::from(n.unsigned_abs())
  }
}

impl From<u32> for PluralOperands {
  fn from(n: u32) -> Self {
    PluralOperands::from(u64::from(n))
  }
}

impl From<i32> for PluralOperands {
  fn from(n: i32) -> Self {
    PluralOperands::from(i64::from(n))
  }
}

impl From<usize> for PluralOperands {
  fn from(n: usize) -> Self {
    PluralOperands::from(n as u64)
  }
}

/// Text that is not a number plural rules can read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseOperandsError(String);

impl fmt::Display for ParseOperandsError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    write!(f, "{:?} is not a number such as 12, 1.50 or 1.2c6", self.0)
  }
}

impl std::error::Error for ParseOperandsError {}

impl FromStr for PluralOperands {
  type Err = ParseOperandsError;

  /// Reads a number as it is written: digits, an optional point and
  /// digits, and an optional `c` or `e` with a power of ten, as CLDR
  /// writes compact numbers (`1.2c6` for 1.2 million). A sign is ignored.
  fn from_str(text: &str) -> Result<Self, Self::Err> {
    let error = || ParseOperandsError(text.to_owned());
    let s = text.trim().trim_start_matches(['-', '+']);
    let (number, exponent) = match s.split_once(['c', 'e']) {
      Some((n, e)) => (n, e.parse::<u32>().map_err(|_| error())?),
      None => (s, 0),
    };
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    let digits_only = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !digits_only(whole) || !digits_only(fraction) {
      return Err(error());
    }
    // Move the point `exponent` places to the right.
    let shift = (exponent as usize).min(fraction.len());
    let mut whole = format!("{whole}{}", &fraction[..shift]);
    whole.extend(std::iter::repeat_n('0', exponent as usize - shift));
    let fraction = &fraction[shift..];
    let number = |t: &str| -> Result<u64, ParseOperandsError> {
      if t.is_empty() {
        Ok(0)
      } else {
        t.parse().map_err(|_| error())
      }
    };
    Ok(PluralOperands {
      integer: number(whole.trim_start_matches('0'))?,
      fraction: number(fraction)?,
      fraction_digits: u32::try_from(fraction.len()).map_err(|_| error())?,
      exponent,
    })
  }
}

/// A number's part that a rule reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operand {
  /// The number itself, which must be whole to match.
  N,
  /// The whole part.
  I,
  /// How many digits after the point.
  V,
  /// How many digits after the point, without trailing zeros.
  #[allow(
    dead_code,
    reason = "no rule in CLDR 49 reads it, but the rules' syntax has it"
  )]
  W,
  /// The digits after the point.
  F,
  /// The digits after the point, without trailing zeros.
  T,
  /// The power of ten of compact notation.
  E,
}

/// One test in a rule, such as `n % 100 = 3..10`.
#[derive(Debug)]
pub(crate) struct Relation {
  pub(crate) operand: Operand,
  /// What to take the remainder by, or 0 for none.
  pub(crate) modulo: u64,
  /// True for `=`, false for `!=`.
  pub(crate) equal: bool,
  /// The values or ranges it lists, each from and to, inclusive.
  pub(crate) ranges: &'static [(u64, u64)],
}

impl Relation {
  fn holds(
    &self,
    n: PluralOperands,
  ) -> bool {
    let value = n
      .get(self.operand)
      .map(|v| if self.modulo > 0 { v % self.modulo } else { v });
    let listed =
      value.is_some_and(|v| self.ranges.iter().any(|&(a, b)| a <= v && v <= b));
    listed == self.equal
  }
}

/// A category and when a number takes it: any of `or`'s lists of
/// relations that all hold.
#[derive(Debug)]
pub(crate) struct Rule {
  pub(crate) category: PluralCategory,
  pub(crate) or: &'static [&'static [Relation]],
}

/// A language's plural rules, for whole sets ("2 files") or for order
/// ("2nd").
///
/// Arabic has six forms for counting, and English four for order:
///
/// ```
/// use dovetail_locale::{PluralCategory, PluralRules};
///
/// let arabic = PluralRules::cardinal("ar");
/// assert_eq!(arabic.category(0), PluralCategory::Zero);
/// assert_eq!(arabic.category(2), PluralCategory::Two);
/// assert_eq!(arabic.category(11), PluralCategory::Many);
/// assert_eq!(arabic.category(100), PluralCategory::Other);
///
/// // "22nd"
/// let order = PluralRules::ordinal("en");
/// assert_eq!(order.category(22), PluralCategory::Two);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct PluralRules {
  rules: &'static [Rule],
}

impl PluralRules {
  /// The rules for counting in the language of `tag`, such as `en`,
  /// `pt-PT` or `ar_EG.UTF-8`. English's for a language the data does
  /// not have.
  pub fn cardinal(tag: &str) -> PluralRules {
    let data = cldr::find(tag);
    PluralRules {
      rules: cldr::tables::CARDINAL[usize::from(data.cardinal)].1,
    }
  }

  /// The rules for order (first, second) in the language of `tag`.
  pub fn ordinal(tag: &str) -> PluralRules {
    let data = cldr::find(tag);
    PluralRules {
      rules: cldr::tables::ORDINAL[usize::from(data.ordinal)].1,
    }
  }

  /// The category `number` takes.
  pub fn category(
    self,
    number: impl Into<PluralOperands>,
  ) -> PluralCategory {
    let n = number.into();
    self
      .rules
      .iter()
      .find(|rule| {
        rule
          .or
          .iter()
          .any(|and| and.iter().all(|r| r.holds(n)))
      })
      .map_or(PluralCategory::Other, |rule| rule.category)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn ops(text: &str) -> PluralOperands {
    text.parse().unwrap()
  }

  #[test]
  fn numbers_are_read_as_written() {
    let n = ops("1.50");
    assert_eq!((n.integer, n.fraction, n.fraction_digits), (1, 50, 2));
    assert_eq!(n.get(Operand::T), Some(5));
    assert_eq!(n.get(Operand::W), Some(1));
    assert_eq!(n.get(Operand::N), None);
    let n = ops("1.2c6");
    assert_eq!((n.integer, n.fraction, n.exponent), (1_200_000, 0, 6));
    let n = ops("1.0000001c6");
    assert_eq!(
      (n.integer, n.fraction, n.fraction_digits),
      (1_000_000, 1, 1)
    );
    assert_eq!(ops("-3"), PluralOperands::from(3u64));
    assert!("1.2.3".parse::<PluralOperands>().is_err());
    assert!("".parse::<PluralOperands>().is_err());
  }

  #[test]
  fn english_and_arabic_count() {
    let en = PluralRules::cardinal("en");
    assert_eq!(en.category(1u64), PluralCategory::One);
    assert_eq!(en.category(ops("1.0")), PluralCategory::Other);
    assert_eq!(en.category(2u64), PluralCategory::Other);
    let ar = PluralRules::cardinal("ar_EG.UTF-8");
    let forms: Vec<_> = [0u64, 1, 2, 3, 11, 100]
      .iter()
      .map(|&n| ar.category(n))
      .collect();
    use PluralCategory::*;
    assert_eq!(forms, [Zero, One, Two, Few, Many, Other]);
    assert_eq!(PluralRules::ordinal("en").category(22u64), Two);
  }
}
