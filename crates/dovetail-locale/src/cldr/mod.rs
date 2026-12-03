//! The CLDR's data for the locales Dovetail knows (D0037), and finding a
//! locale's data by its tag.

#![allow(
  dead_code,
  reason = "the locale in the tree, the formats and mirroring (M22's steps 3, 5 and 7) read the rest of the data"
)]

pub(crate) mod tables;

pub use tables::CLDR_VERSION;

/// One locale's data. Its strings are indexes into `tables::STRINGS`, at
/// the places `tables::field` names.
#[derive(Debug)]
pub(crate) struct LocaleData {
  /// Its tag, such as `en-GB`.
  pub(crate) tag: &'static str,
  /// The locale it falls back to, as an index into `tables::LOCALES`.
  pub(crate) parent: Option<u16>,
  /// Its writing runs right to left.
  pub(crate) rtl: bool,
  /// How many digits a number must have before the first group mark,
  /// beyond the group's own: 2 writes 1000 but 10 000 in Polish.
  pub(crate) min_grouping: u8,
  /// Its cardinal rules, as an index into `tables::CARDINAL`.
  pub(crate) cardinal: u16,
  /// Its ordinal rules, as an index into `tables::ORDINAL`.
  pub(crate) ordinal: u16,
  /// Its strings.
  pub(crate) strings: [u16; tables::FIELDS],
}

impl LocaleData {
  /// The string at `field`, from [`tables::field`].
  pub(crate) fn string(
    &self,
    field: usize,
  ) -> &'static str {
    tables::STRINGS[usize::from(self.strings[field])]
  }
}

/// `tag` written as CLDR writes it: `-` between parts, the language in
/// lower case, a script capitalised and a region in upper case, with no
/// encoding or variant from a POSIX locale such as `ar_EG.UTF-8@latin`.
pub(crate) fn canonical(tag: &str) -> String {
  let tag = tag.split(['.', '@']).next().unwrap_or("");
  let mut out = String::new();
  for (i, part) in tag
    .split(['-', '_'])
    .filter(|p| !p.is_empty())
    .enumerate()
  {
    if i > 0 {
      out.push('-');
    }
    if i == 0 {
      out.push_str(&part.to_ascii_lowercase());
    } else if part.len() == 4 && part.bytes().all(|b| b.is_ascii_alphabetic()) {
      out.push_str(&part[..1].to_ascii_uppercase());
      out.push_str(&part[1..].to_ascii_lowercase());
    } else {
      out.push_str(&part.to_ascii_uppercase());
    }
  }
  out
}

/// The data for exactly `tag`, as CLDR writes it, if Dovetail has it.
fn exact(tag: &str) -> Option<&'static LocaleData> {
  if let Ok(i) = tables::LOCALES.binary_search_by(|l| l.tag.cmp(tag)) {
    return Some(&tables::LOCALES[i]);
  }
  let i = tables::ALIASES
    .binary_search_by(|(t, _)| t.cmp(&tag))
    .ok()?;
  Some(&tables::LOCALES[usize::from(tables::ALIASES[i].1)])
}

/// The likely subtags for `tag`, such as `zh-Hant-TW` for `zh-TW`.
fn likely(tag: &str) -> Option<&'static str> {
  let i = tables::LIKELY
    .binary_search_by(|(t, _)| t.cmp(&tag))
    .ok()?;
  Some(tables::LIKELY[i].1)
}

/// The data that suits `tag` best: its own, then that of the tag with its
/// likely script added (so `zh-TW` finds `zh-Hant-TW`), then shorter tags,
/// and English when nothing matches.
pub(crate) fn find(tag: &str) -> &'static LocaleData {
  let tag = canonical(tag);
  let parts: Vec<&str> = tag.split('-').collect();
  let mut tries = vec![tag.clone()];
  // With the likely script: `zh-TW` is `zh-Hant-TW`, and `sr-ME` is
  // `sr-Latn-ME`.
  for key in [tag.clone(), parts[0].to_owned()] {
    if let Some(full) = likely(&key) {
      let script = full.split('-').nth(1).unwrap_or("");
      if parts.len() == 2 && parts[1].len() != 4 {
        tries.push(format!("{}-{script}-{}", parts[0], parts[1]));
      }
      tries.push(full.to_owned());
      tries.push(format!("{}-{script}", parts[0]));
    }
  }
  let mut t = tag.as_str();
  while let Some(cut) = t.rfind('-') {
    t = &t[..cut];
    tries.push(t.to_owned());
  }
  tries
    .iter()
    .find_map(|t| exact(t))
    .unwrap_or_else(|| exact("en").expect("English is in the tables"))
}

/// The region `tag` names, or the one its language most likely means:
/// `de` gives `DE`, and `en` gives `US`.
pub(crate) fn region(tag: &str) -> Option<String> {
  let tag = canonical(tag);
  let parts: Vec<&str> = tag.split('-').collect();
  let given = parts
    .iter()
    .skip(1)
    .find(|p| p.len() == 2 || p.len() == 3);
  if let Some(r) = given {
    return Some((*r).to_owned());
  }
  let full = likely(&tag).or_else(|| likely(parts[0]))?;
  full
    .split('-')
    .skip(1)
    .find(|p| p.len() == 2 || p.len() == 3)
    .map(str::to_owned)
}

/// True when `region` measures paper in inches.
pub(crate) fn uses_inches(region: &str) -> bool {
  tables::INCH_REGIONS
    .binary_search(&region)
    .is_ok()
}

/// The first day of the week in `region`, from Monday as 0.
pub(crate) fn first_day(region: &str) -> u8 {
  let day = |r: &str| {
    tables::FIRST_DAY
      .binary_search_by(|(t, _)| t.cmp(&r))
      .ok()
      .map(|i| tables::FIRST_DAY[i].1)
  };
  day(&region.to_ascii_uppercase())
    .or_else(|| day("001"))
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
  use super::tables::{self, field};
  use super::*;

  #[test]
  fn every_table_loads() {
    let sorted = |tags: Vec<&str>| tags.windows(2).all(|w| w[0] < w[1]);
    assert!(sorted(tables::LOCALES.iter().map(|l| l.tag).collect()));
    assert!(sorted(tables::ALIASES.iter().map(|a| a.0).collect()));
    assert!(sorted(tables::FIRST_DAY.iter().map(|a| a.0).collect()));
    assert!(sorted(tables::LIKELY.iter().map(|a| a.0).collect()));
    for l in &tables::LOCALES {
      if let Some(p) = l.parent {
        assert!(usize::from(p) < tables::LOCALES.len(), "{}", l.tag);
      }
      assert!(usize::from(l.cardinal) < tables::CARDINAL.len());
      assert!(usize::from(l.ordinal) < tables::ORDINAL.len());
      assert_eq!(l.string(field::DIGITS).chars().count(), 10, "{}", l.tag);
      assert!(l.string(field::DECIMAL_PATTERN).contains('0'), "{}", l.tag);
      assert!(l.string(field::PERCENT_PATTERN).contains('0'), "{}", l.tag);
      for f in 0..tables::FIELDS {
        assert!(!l.string(f).is_empty(), "{} field {f}", l.tag);
      }
    }
    for (tag, i) in &tables::ALIASES {
      assert!(usize::from(*i) < tables::LOCALES.len(), "{tag}");
    }
    assert!(tables::FIRST_DAY.iter().any(|(r, _)| *r == "001"));
  }

  #[test]
  fn tags_find_their_data() {
    assert_eq!(canonical("zh_hant_tw.UTF-8"), "zh-Hant-TW");
    assert_eq!(find("de-AT").tag, "de-AT");
    assert_eq!(find("zh-TW").tag, "zh-Hant");
    assert_eq!(find("zh-CN").tag, "zh");
    assert!(find("he-IL").rtl);
    assert!(find("ar").rtl);
    assert!(!find("en-GB").rtl);
    assert_eq!(find("xx-YY").tag, "en");
    assert_eq!(find("C").tag, "en");
    assert_eq!(find("en-US").string(field::MONTHS_WIDE), "January");
    assert_eq!(find("de").string(field::MONTHS_WIDE + 2), "März");
    assert_eq!(find("de").string(field::DAYS_WIDE), "Montag");
    assert_eq!(first_day("US"), 6);
    assert_eq!(first_day("gb"), 0);
    assert_eq!(first_day("ZZ"), first_day("001"));
  }
}
