//! Numbers, dates and times written and read in a locale's way, from the
//! CLDR's data (M22, D0037).

use std::fmt;

use dovetail_core::{Date, Locale, Meridiem, Time, Weekday, today};

use crate::cldr::{self, LocaleData, tables::field};
use crate::format_locale;

/// Writes and reads numbers as a locale does: its decimal and group
/// marks, its grouping, its minus and percent signs, and its digits.
///
/// ```
/// use dovetail_locale::{Locale, NumberFormat};
///
/// let de = NumberFormat::new(Locale::parse("de").unwrap());
/// assert_eq!(de.fixed(1234.5, 2), "1.234,50");
/// assert_eq!(de.percent(0.25, 0), "25\u{a0}%");
/// assert_eq!(de.parse("1.234,5"), Ok(1234.5));
/// ```
#[derive(Clone, Copy)]
pub struct NumberFormat {
  locale: Locale,
  data: &'static LocaleData,
}

impl fmt::Debug for NumberFormat {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    write!(f, "NumberFormat({})", self.locale)
  }
}

/// Text that is not a number in the locale (see [`NumberFormat::parse`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseNumberError(String);

impl fmt::Display for ParseNumberError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    write!(f, "{:?} is not a number", self.0)
  }
}

impl std::error::Error for ParseNumberError {}

/// Marks that control the direction of text, which CLDR puts around some
/// signs and which a reader skips.
fn is_direction_mark(c: char) -> bool {
  matches!(c, '\u{200e}' | '\u{200f}' | '\u{061c}')
}

/// A pattern's text before and after its number, and the number's part,
/// such as `#,##0.###`.
fn split_pattern(pattern: &str) -> (&str, &str, &str) {
  let pattern = pattern.split(';').next().unwrap_or("");
  let is_number = |c: char| matches!(c, '#' | '0' | ',' | '.');
  let start = pattern.find(is_number).unwrap_or(pattern.len());
  let end = pattern.rfind(is_number).map_or(start, |i| i + 1);
  (&pattern[..start], &pattern[start..end], &pattern[end..])
}

/// The sizes of a number pattern's groups: the one nearest the decimal
/// mark, then the others. `None` when the pattern does not group.
fn group_sizes(number: &str) -> Option<(usize, usize)> {
  let integer = number.split('.').next().unwrap_or("");
  let last = integer.rfind(',')?;
  let primary = integer.len() - last - 1;
  let secondary = integer[..last]
    .rfind(',')
    .map_or(primary, |previous| last - previous - 1);
  Some((primary, secondary))
}

impl NumberFormat {
  /// The format of `locale`, or of its parent or language when the data
  /// does not have it, or English's.
  pub fn new(locale: Locale) -> NumberFormat {
    NumberFormat {
      locale,
      data: cldr::find(&locale.to_string()),
    }
  }

  /// The format of the component that is building: its
  /// [`format_locale()`](crate::format_locale).
  pub fn current() -> NumberFormat {
    NumberFormat::new(format_locale())
  }

  /// The locale it writes for.
  pub fn locale(self) -> Locale {
    self.locale
  }

  /// The mark between whole numbers and fractions, such as `.` or `,`.
  pub fn decimal_mark(self) -> &'static str {
    self.data.string(field::DECIMAL)
  }

  /// The mark between groups of digits, such as `,`, `.` or a narrow
  /// space.
  pub fn group_mark(self) -> &'static str {
    self.data.string(field::GROUP)
  }

  /// The locale's digit for `n`, 0 to 9.
  fn digit(
    self,
    n: u32,
  ) -> char {
    self
      .data
      .string(field::DIGITS)
      .chars()
      .nth(n as usize)
      .unwrap_or('0')
  }

  /// `ascii` with its ASCII digits written in the locale's digits, such
  /// as `۱۲` for `12` in Persian. Other characters are kept.
  pub fn digits(
    self,
    ascii: &str,
  ) -> String {
    ascii
      .chars()
      .map(|c| c.to_digit(10).map_or(c, |d| self.digit(d)))
      .collect()
  }

  /// `value`, rounded to `decimals` places, in `pattern`'s way.
  fn write(
    self,
    value: f64,
    decimals: usize,
    trim: bool,
    pattern: usize,
  ) -> String {
    if !value.is_finite() {
      return if value.is_nan() {
        "NaN".into()
      } else if value > 0.0 {
        "∞".into()
      } else {
        format!("{}∞", self.data.string(field::MINUS))
      };
    }
    let text = format!("{:.decimals$}", value.abs());
    let (integer, mut fraction) = match text.split_once('.') {
      Some((i, f)) => (i.to_owned(), f.to_owned()),
      None => (text.clone(), String::new()),
    };
    if trim {
      let kept = fraction.trim_end_matches('0').len();
      fraction.truncate(kept);
    }
    let zero =
      integer.bytes().all(|b| b == b'0') && fraction.bytes().all(|b| b == b'0');
    let (prefix, number, suffix) = split_pattern(self.data.string(pattern));
    let mut out = String::new();
    if value < 0.0 && !zero {
      out.push_str(self.data.string(field::MINUS));
    }
    let symbol = |affix: &str| {
      affix
        .replace('%', self.data.string(field::PERCENT))
        .replace('\'', "")
    };
    out.push_str(&symbol(prefix));
    let grouped = match group_sizes(number) {
      Some((primary, secondary))
        if integer.len() >= primary + usize::from(self.data.min_grouping) =>
      {
        let mut groups = Vec::new();
        let mut rest = integer.as_str();
        let mut size = primary;
        while rest.len() > size {
          groups.push(&rest[rest.len() - size..]);
          rest = &rest[..rest.len() - size];
          size = secondary;
        }
        groups.push(rest);
        groups.reverse();
        groups
          .iter()
          .map(|g| self.digits(g))
          .collect::<Vec<_>>()
          .join(self.group_mark())
      },
      _ => self.digits(&integer),
    };
    out.push_str(&grouped);
    if !fraction.is_empty() {
      out.push_str(self.decimal_mark());
      out.push_str(&self.digits(&fraction));
    }
    out.push_str(&symbol(suffix));
    out
  }

  /// A whole number, grouped: `1,234,567` in English.
  pub fn integer(
    self,
    n: i64,
  ) -> String {
    self.write(n as f64, 0, false, field::DECIMAL_PATTERN)
  }

  /// `value` with exactly `decimals` digits after the decimal mark.
  pub fn fixed(
    self,
    value: f64,
    decimals: usize,
  ) -> String {
    self.write(value, decimals, false, field::DECIMAL_PATTERN)
  }

  /// `value` with at most `max_decimals` digits after the decimal mark,
  /// and no zeros at the end: `1.5`, not `1.50`.
  pub fn decimal(
    self,
    value: f64,
    max_decimals: usize,
  ) -> String {
    self.write(value, max_decimals, true, field::DECIMAL_PATTERN)
  }

  /// `fraction` as a percentage, with `decimals` digits after the decimal
  /// mark: `0.25` is `25%` in English and `25 %` in German.
  pub fn percent(
    self,
    fraction: f64,
    decimals: usize,
  ) -> String {
    self.write(fraction * 100.0, decimals, false, field::PERCENT_PATTERN)
  }

  /// Reads a number typed in the locale's way. It takes the locale's
  /// digits and ASCII ones, its decimal mark, and group marks where the
  /// locale puts them. Where the locale groups with a space, any space
  /// will do.
  ///
  /// # Errors
  ///
  /// [`ParseNumberError`] when `text` is not such a number: for example
  /// `1.5` in German, where `.` marks thousands.
  pub fn parse(
    self,
    text: &str,
  ) -> Result<f64, ParseNumberError> {
    let error = || ParseNumberError(text.to_owned());
    let digits: Vec<char> = self.data.string(field::DIGITS).chars().collect();
    let decimal = self
      .decimal_mark()
      .chars()
      .find(|c| !is_direction_mark(*c));
    let group = self
      .group_mark()
      .chars()
      .find(|c| !is_direction_mark(*c));
    let spaced = group.is_some_and(char::is_whitespace);
    let minus: Vec<char> = self
      .data
      .string(field::MINUS)
      .chars()
      .filter(|c| !is_direction_mark(*c))
      .chain(['-', '\u{2212}'])
      .collect();
    let mut ascii = String::new();
    let mut negative = false;
    let mut seen_decimal = false;
    for c in text
      .trim()
      .chars()
      .filter(|c| !is_direction_mark(*c))
    {
      if let Some(d) = c.to_digit(10).filter(|_| c.is_ascii_digit()) {
        ascii.push(char::from_digit(d, 10).unwrap_or('0'));
      } else if let Some(d) = digits.iter().position(|&x| x == c) {
        ascii.push(char::from_digit(d as u32, 10).unwrap_or('0'));
      } else if ascii.is_empty() && !negative && minus.contains(&c) {
        negative = true;
      } else if ascii.is_empty() && c == '+' {
      } else if Some(c) == decimal && !seen_decimal {
        seen_decimal = true;
        ascii.push('.');
      } else if !seen_decimal
        && (Some(c) == group
          || (spaced && c.is_whitespace())
          || (group == Some('\'') && c == '\u{2019}'))
      {
        ascii.push(',');
      } else {
        return Err(error());
      }
    }
    let (integer, fraction) = ascii.split_once('.').unwrap_or((&ascii, ""));
    let parts: Vec<&str> = integer.split(',').collect();
    if parts.len() > 1 {
      let (primary, secondary) =
        group_sizes(split_pattern(self.data.string(field::DECIMAL_PATTERN)).1)
          .unwrap_or((3, 3));
      let last = parts.len() - 1;
      let fits = parts.iter().enumerate().all(|(i, p)| match i {
        0 => {
          (1..=if last == 1 { primary } else { secondary }).contains(&p.len())
        },
        i if i == last => p.len() == primary,
        _ => p.len() == secondary,
      });
      if !fits {
        return Err(error());
      }
    }
    let number = format!("{}.{fraction}", parts.concat());
    if !number.bytes().any(|b| b.is_ascii_digit()) {
      return Err(error());
    }
    let value: f64 = number.parse().map_err(|_| error())?;
    Ok(if negative { -value } else { value })
  }
}

/// True when `locale`'s region measures paper in inches, as the United
/// States and Canada do. A locale with no region uses the region its
/// language most likely means.
pub fn uses_inches(locale: Locale) -> bool {
  cldr::region(&locale.to_string()).is_some_and(|r| cldr::uses_inches(&r))
}

/// How much a date says, from the locale's patterns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DateStyle {
  /// With the day of the week: "Friday, November 27, 2026".
  Full,
  /// With the month's name: "November 27, 2026".
  Long,
  /// Shorter: "Nov 27, 2026".
  Medium,
  /// In numbers: "11/27/26".
  Short,
}

/// How much a time says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TimeStyle {
  /// Hours and minutes: "2:05 PM" or "14:05".
  Short,
  /// With seconds: "2:05:09 PM".
  Medium,
}

/// Writes and reads dates and times as a locale does: its patterns, the
/// names of its months and days, its clock, and the day its weeks start.
///
/// ```
/// use dovetail_core::Date;
/// use dovetail_locale::{DateFormat, DateStyle, Locale};
///
/// let date = Date::new(2026, 11, 27).unwrap();
/// let de = DateFormat::new(Locale::parse("de").unwrap());
/// assert_eq!(de.date(date, DateStyle::Long), "27. November 2026");
/// assert_eq!(de.parse_date("27.11.2026"), Some(date));
/// ```
#[derive(Clone, Copy)]
pub struct DateFormat {
  locale: Locale,
  data: &'static LocaleData,
}

impl fmt::Debug for DateFormat {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    write!(f, "DateFormat({})", self.locale)
  }
}

/// A part of a date, in the order a locale writes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DatePart {
  /// The year.
  Year,
  /// The month.
  Month,
  /// The day of the month.
  Day,
}

impl DateFormat {
  /// The format of `locale`, or of its parent or language when the data
  /// does not have it, or English's.
  pub fn new(locale: Locale) -> DateFormat {
    DateFormat {
      locale,
      data: cldr::find(&locale.to_string()),
    }
  }

  /// The format of the component that is building: its
  /// [`format_locale()`](crate::format_locale).
  pub fn current() -> DateFormat {
    DateFormat::new(format_locale())
  }

  /// The locale it writes for.
  pub fn locale(self) -> Locale {
    self.locale
  }

  fn numbers(self) -> NumberFormat {
    NumberFormat { locale: self.locale, data: self.data }
  }

  /// `date` in the style given.
  pub fn date(
    self,
    date: Date,
    style: DateStyle,
  ) -> String {
    let pattern = match style {
      DateStyle::Full => field::DATE_FULL,
      DateStyle::Long => field::DATE_LONG,
      DateStyle::Medium => field::DATE_MEDIUM,
      DateStyle::Short => field::DATE_SHORT,
    };
    self.pattern(self.data.string(pattern), Some(date), None)
  }

  /// `date` in numbers, in the locale's order, with the whole year:
  /// "11/27/2026" in English and "27.11.2026" in German. It is what
  /// [`DateFormat::parse_date`] reads best.
  pub fn numeric_date(
    self,
    date: Date,
  ) -> String {
    let short = self.data.string(field::DATE_SHORT);
    let mut pattern = String::new();
    for run in runs(short) {
      match run {
        Run::Field('y', _) => pattern.push('y'),
        Run::Field(c @ ('M' | 'L'), n) => {
          pattern.extend(std::iter::repeat_n(c, n.min(2)));
        },
        Run::Field(c, n) => pattern.extend(std::iter::repeat_n(c, n)),
        Run::Text(t) => {
          pattern.push('\'');
          pattern.push_str(&t.replace('\'', "''"));
          pattern.push('\'');
        },
      }
    }
    self.pattern(&pattern, Some(date), None)
  }

  /// `time` in the style given.
  pub fn time(
    self,
    time: Time,
    style: TimeStyle,
  ) -> String {
    let pattern = match style {
      TimeStyle::Short => field::TIME_SHORT,
      TimeStyle::Medium => field::TIME_MEDIUM,
    };
    self.pattern(self.data.string(pattern), None, Some(time))
  }

  /// A date and a time together: the date in its medium style and the
  /// time in its short one.
  pub fn date_time(
    self,
    date: Date,
    time: Time,
  ) -> String {
    self
      .data
      .string(field::DATE_TIME)
      .replace("{1}", &self.date(date, DateStyle::Medium))
      .replace("{0}", &self.time(time, TimeStyle::Short))
  }

  /// A month and its year, as a calendar's title: "November 2026".
  pub fn month_year(
    self,
    date: Date,
  ) -> String {
    self.pattern(self.data.string(field::MONTH_YEAR), Some(date), None)
  }

  /// The name of `month`, 1 to 12, standing alone: "November".
  pub fn month_name(
    self,
    month: u32,
  ) -> &'static str {
    let m = (month.clamp(1, 12) - 1) as usize;
    self.data.string(field::MONTHS_ALONE_WIDE + m)
  }

  /// The name of `day`: "Friday".
  pub fn weekday_name(
    self,
    day: Weekday,
  ) -> &'static str {
    self
      .data
      .string(field::DAYS_WIDE + day.days_from_monday() as usize)
  }

  /// The short name of `day`, as a calendar's column heading: "Fr".
  pub fn weekday_short(
    self,
    day: Weekday,
  ) -> &'static str {
    self
      .data
      .string(field::DAYS_ALONE_SHORT + day.days_from_monday() as usize)
  }

  /// The locale's name for before or after noon: "AM" or "PM".
  pub fn meridiem(
    self,
    half: Meridiem,
  ) -> &'static str {
    match half {
      Meridiem::Am => self.data.string(field::AM),
      Meridiem::Pm => self.data.string(field::PM),
    }
  }

  /// The day the locale's weeks start on: Sunday in the United States,
  /// Monday in Germany. A locale with no region uses the region its
  /// language most likely means.
  pub fn first_day(self) -> Weekday {
    let region = cldr::region(&self.locale.to_string()).unwrap_or_default();
    Weekday::ALL[usize::from(cldr::first_day(&region)) % 7]
  }

  /// True when the locale's times use a 12-hour clock.
  pub fn twelve_hour(self) -> bool {
    runs(self.data.string(field::TIME_SHORT))
      .iter()
      .any(|r| matches!(r, Run::Field('h' | 'K', _)))
  }

  /// True when the locale writes AM or PM before the hour, as Korean and
  /// Chinese do.
  pub fn meridiem_first(self) -> bool {
    let r = runs(self.data.string(field::TIME_SHORT));
    let at = |f: fn(char) -> bool| {
      r.iter()
        .position(|r| matches!(r, Run::Field(c, _) if f(*c)))
    };
    match (
      at(|c| matches!(c, 'a' | 'b' | 'B')),
      at(|c| matches!(c, 'h' | 'H' | 'k' | 'K')),
    ) {
      (Some(a), Some(h)) => a < h,
      _ => false,
    }
  }

  /// The order the locale writes the parts of a date in numbers.
  pub fn date_order(self) -> [DatePart; 3] {
    let mut order = Vec::new();
    for run in runs(self.data.string(field::DATE_SHORT)) {
      let part = match run {
        Run::Field('y', _) => DatePart::Year,
        Run::Field('M' | 'L', _) => DatePart::Month,
        Run::Field('d', _) => DatePart::Day,
        _ => continue,
      };
      if !order.contains(&part) {
        order.push(part);
      }
    }
    order.try_into().unwrap_or([
      DatePart::Year,
      DatePart::Month,
      DatePart::Day,
    ])
  }

  /// Reads a date typed in numbers in the locale's order, such as
  /// `27.11.2026` in German, or as `2026-11-27`. A year of one or two
  /// digits is the nearest such year from 80 years ago to 20 years ahead.
  /// The locale's digits are read as well as ASCII ones.
  pub fn parse_date(
    self,
    text: &str,
  ) -> Option<Date> {
    let digits: Vec<char> = self.data.string(field::DIGITS).chars().collect();
    let mut numbers: Vec<String> = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
      let d = if c.is_ascii_digit() {
        Some(c)
      } else {
        digits
          .iter()
          .position(|&x| x == c)
          .and_then(|d| char::from_digit(d as u32, 10))
      };
      match d {
        Some(d) => current.push(d),
        None if !current.is_empty() => {
          numbers.push(std::mem::take(&mut current))
        },
        None => {},
      }
    }
    if !current.is_empty() {
      numbers.push(current);
    }
    if numbers.len() != 3 {
      return None;
    }
    let order = if numbers[0].len() == 4 {
      [
        DatePart::Year,
        DatePart::Month,
        DatePart::Day,
      ]
    } else {
      self.date_order()
    };
    let mut year = None;
    let mut month = None;
    let mut day = None;
    for (part, text) in order.iter().zip(&numbers) {
      let n: u32 = text.parse().ok()?;
      match part {
        DatePart::Year if text.len() <= 2 => {
          let now = today().year();
          let century = now - now.rem_euclid(100);
          let mut y = century + n as i32;
          if y > now + 20 {
            y -= 100;
          } else if y < now - 80 {
            y += 100;
          }
          year = Some(y);
        },
        DatePart::Year => year = Some(i32::try_from(n).ok()?),
        DatePart::Month => month = Some(n),
        DatePart::Day => day = Some(n),
      }
    }
    Date::new(year?, month?, day?)
  }

  /// Writes `date` and `time` with a CLDR pattern such as `d MMM y`.
  fn pattern(
    self,
    pattern: &str,
    date: Option<Date>,
    time: Option<Time>,
  ) -> String {
    let numbers = self.numbers();
    let number = |n: u32, width: usize| numbers.digits(&format!("{n:0width$}"));
    let mut out = String::new();
    for run in runs(pattern) {
      let (c, n) = match run {
        Run::Text(t) => {
          out.push_str(&t);
          continue;
        },
        Run::Field(c, n) => (c, n),
      };
      let text = match (c, date, time) {
        ('y', Some(d), _) if n == 2 => {
          number(d.year().rem_euclid(100) as u32, 2)
        },
        ('y', Some(d), _) => {
          let y = number(d.year().unsigned_abs(), n);
          if d.year() < 0 { format!("-{y}") } else { y }
        },
        ('M' | 'L', Some(d), _) => {
          let m = d.month() as usize - 1;
          let alone = c == 'L';
          match n {
            1 | 2 => number(d.month(), n),
            3 => self
              .data
              .string(
                if alone {
                  field::MONTHS_ALONE_ABBREVIATED
                } else {
                  field::MONTHS_ABBREVIATED
                } + m,
              )
              .to_owned(),
            _ => self
              .data
              .string(
                if alone {
                  field::MONTHS_ALONE_WIDE
                } else {
                  field::MONTHS_WIDE
                } + m,
              )
              .to_owned(),
          }
        },
        ('d', Some(d), _) => number(d.day(), n),
        ('E' | 'c' | 'e', Some(d), _) => {
          let w = d.weekday().days_from_monday() as usize;
          match n {
            1..=3 => self
              .data
              .string(field::DAYS_ABBREVIATED + w)
              .to_owned(),
            6 => self
              .data
              .string(field::DAYS_ALONE_SHORT + w)
              .to_owned(),
            _ => self.data.string(field::DAYS_WIDE + w).to_owned(),
          }
        },
        ('a' | 'b' | 'B', _, Some(t)) => self.meridiem(t.hour12().1).to_owned(),
        ('h', _, Some(t)) => number(t.hour12().0, n),
        ('K', _, Some(t)) => number(t.hour() % 12, n),
        ('H', _, Some(t)) => number(t.hour(), n),
        ('k', _, Some(t)) => {
          number(if t.hour() == 0 { 24 } else { t.hour() }, n)
        },
        ('m', _, Some(t)) => number(t.minute(), n),
        ('s', _, Some(t)) => number(t.second(), n),
        _ => String::new(),
      };
      out.push_str(&text);
    }
    out
  }
}

/// A piece of a date pattern: a field, such as `MMMM`, or text.
#[derive(Debug, PartialEq)]
enum Run {
  /// A field's letter and how many times it is repeated.
  Field(char, usize),
  Text(String),
}

/// Splits a CLDR date pattern into its fields and text. Text in quotes is
/// text, and `''` is a quote.
fn runs(pattern: &str) -> Vec<Run> {
  let mut out = Vec::new();
  let mut chars = pattern.chars().peekable();
  let mut text = String::new();
  while let Some(c) = chars.next() {
    if c == '\'' {
      if chars.peek() == Some(&'\'') {
        chars.next();
        text.push('\'');
        continue;
      }
      while let Some(q) = chars.next() {
        if q == '\'' {
          if chars.peek() == Some(&'\'') {
            chars.next();
            text.push('\'');
          } else {
            break;
          }
        } else {
          text.push(q);
        }
      }
    } else if c.is_ascii_alphabetic() {
      if !text.is_empty() {
        out.push(Run::Text(std::mem::take(&mut text)));
      }
      let mut n = 1;
      while chars.peek() == Some(&c) {
        chars.next();
        n += 1;
      }
      out.push(Run::Field(c, n));
    } else {
      text.push(c);
    }
  }
  if !text.is_empty() {
    out.push(Run::Text(text));
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  fn numbers(tag: &str) -> NumberFormat {
    NumberFormat::new(Locale::parse(tag).unwrap())
  }

  fn dates(tag: &str) -> DateFormat {
    DateFormat::new(Locale::parse(tag).unwrap())
  }

  #[test]
  fn numbers_are_written_in_each_locales_way() {
    let cases = [
      ("en", "1,234,567.89", "-0.5", "25%", "1,000"),
      ("de", "1.234.567,89", "-0,5", "25\u{a0}%", "1.000"),
      (
        "fr",
        "1\u{202f}234\u{202f}567,89",
        "-0,5",
        "25\u{a0}%",
        "1\u{202f}000",
      ),
      ("de-CH", "1'234'567.89", "-0.5", "25%", "1'000"),
      ("hi", "12,34,567.89", "-0.5", "25%", "1,000"),
      ("pl", "1\u{a0}234\u{a0}567,89", "-0,5", "25%", "1000"),
      ("fa", "۱٬۲۳۴٬۵۶۷٫۸۹", "\u{200e}−۰٫۵", "۲۵٪", "۱٬۰۰۰"),
      ("ja", "1,234,567.89", "-0.5", "25%", "1,000"),
    ];
    for (tag, big, small, percent, thousand) in cases {
      let f = numbers(tag);
      let got = (
        f.fixed(1_234_567.891, 2),
        f.decimal(-0.5, 3),
        f.percent(0.25, 0),
        f.integer(1000),
      );
      assert_eq!(
        got,
        (big.into(), small.into(), percent.into(), thousand.into()),
        "{tag}"
      );
      // What is written is read back.
      assert_eq!(f.parse(big), Ok(1_234_567.89), "{tag}");
      assert_eq!(f.parse(small), Ok(-0.5), "{tag}");
    }
    assert_eq!(numbers("en").decimal(2.0, 3), "2");
    assert_eq!(numbers("en").fixed(-0.001, 2), "0.00");
    assert_eq!(numbers("pl").integer(10_000), "10\u{a0}000");
  }

  #[test]
  fn numbers_are_read_in_each_locales_way() {
    let en = numbers("en");
    assert_eq!(en.parse(" 1234.5 "), Ok(1234.5));
    assert_eq!(en.parse("-3"), Ok(-3.0));
    assert_eq!(en.parse("+3"), Ok(3.0));
    assert_eq!(en.parse(".5"), Ok(0.5));
    for bad in [
      "", "-", "1,23", "1.2.3", "12a", "1,2345", "--1",
    ] {
      assert!(en.parse(bad).is_err(), "{bad}");
    }
    let de = numbers("de");
    assert_eq!(de.parse("1,5"), Ok(1.5));
    assert!(de.parse("1.5").is_err());
    // Any space groups where the locale groups with one.
    assert_eq!(numbers("fr").parse("1 234,5"), Ok(1234.5));
    assert_eq!(numbers("hi").parse("12,34,567"), Ok(1_234_567.0));
    assert!(numbers("hi").parse("1,234,567").is_err());
    // Arabic-Indic digits, and ASCII ones, in Persian.
    assert_eq!(numbers("fa").parse("۱۲"), Ok(12.0));
    assert_eq!(numbers("fa").parse("12"), Ok(12.0));
  }

  #[test]
  fn dates_and_times_use_the_locales_patterns_and_names() {
    let date = Date::new(2026, 11, 27).unwrap();
    let time = Time::new(14, 5, 9).unwrap();
    let en = dates("en");
    assert_eq!(en.date(date, DateStyle::Full), "Friday, November 27, 2026");
    assert_eq!(en.date(date, DateStyle::Medium), "Nov 27, 2026");
    assert_eq!(en.date(date, DateStyle::Short), "11/27/26");
    assert_eq!(en.numeric_date(date), "11/27/2026");
    assert_eq!(en.time(time, TimeStyle::Short), "2:05\u{202f}PM");
    assert_eq!(en.time(time, TimeStyle::Medium), "2:05:09\u{202f}PM");
    assert_eq!(en.month_year(date), "November 2026");
    let de = dates("de");
    assert_eq!(de.date(date, DateStyle::Full), "Freitag, 27. November 2026");
    assert_eq!(de.numeric_date(date), "27.11.2026");
    assert_eq!(de.time(time, TimeStyle::Short), "14:05");
    assert_eq!(de.date_time(date, time), "27.11.2026, 14:05");
    assert_eq!(dates("ja").date(date, DateStyle::Long), "2026年11月27日");
    assert_eq!(dates("ja").numeric_date(date), "2026/11/27");
    assert_eq!(dates("fa").time(time, TimeStyle::Short), "۱۴:۰۵");
    assert_eq!(dates("pl").month_year(date), "listopad 2026");
    assert_eq!(dates("pl").date(date, DateStyle::Long), "27 listopada 2026");
    let ar = dates("ar");
    assert_eq!(ar.month_name(11), "نوفمبر");
    assert_eq!(ar.weekday_name(Weekday::Friday), "الجمعة");
    assert_eq!(ar.meridiem(Meridiem::Pm), "م");
    assert_eq!(en.weekday_short(Weekday::Friday), "Fr");
  }

  #[test]
  fn clocks_weeks_and_paper_follow_the_region() {
    for (tag, twelve, first, inches) in [
      ("en", true, Weekday::Sunday, true),
      ("en-US", true, Weekday::Sunday, true),
      ("en-GB", false, Weekday::Monday, false),
      ("en-CA", true, Weekday::Sunday, true),
      ("de", false, Weekday::Monday, false),
      ("ar-EG", true, Weekday::Saturday, false),
      ("fa", false, Weekday::Saturday, false),
      ("es-MX", true, Weekday::Sunday, true),
    ] {
      let f = dates(tag);
      assert_eq!(
        (f.twelve_hour(), f.first_day(), uses_inches(f.locale())),
        (twelve, first, inches),
        "{tag}"
      );
    }
    assert!(dates("ko").meridiem_first());
    assert!(!dates("en").meridiem_first());
  }

  #[test]
  fn dates_are_read_in_the_locales_order() {
    let date = Date::new(2026, 11, 27);
    assert_eq!(dates("en").parse_date("11/27/2026"), date);
    assert_eq!(dates("en-GB").parse_date("27/11/2026"), date);
    assert_eq!(dates("de").parse_date("27.11.26"), date);
    assert_eq!(dates("ja").parse_date("2026/11/27"), date);
    assert_eq!(dates("de").parse_date("2026-11-27"), date);
    assert_eq!(dates("fa").parse_date("۲۰۲۶/۱۱/۲۷"), date);
    assert_eq!(dates("en").parse_date("2/30/2026"), None);
    assert_eq!(dates("en").parse_date("11/27"), None);
    assert_eq!(
      dates("en").date_order(),
      [
        DatePart::Month,
        DatePart::Day,
        DatePart::Year
      ]
    );
  }
}
