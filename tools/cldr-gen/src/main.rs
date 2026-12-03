//! Generates Dovetail's locale tables from the Unicode CLDR (decision
//! D0037).
//!
//! 1. Download `cldr-<version>-json-full.zip` from
//!    <https://github.com/unicode-org/cldr-json/releases>, and unpack
//!    `cldr-core`, and the `numbers.json`, `ca-gregorian.json` and
//!    `layout.json` files of `cldr-numbers-full`, `cldr-dates-full` and
//!    `cldr-misc-full`, into `tools/cldr/data/<version>/` (git ignores that
//!    folder).
//! 2. Run `cargo run -p cldr-gen -- <version>` from the workspace root.
//!
//! It writes:
//! - `crates/dovetail-locale/src/cldr/tables.rs`: plural rules, and each
//!   locale's number symbols and patterns, date and time patterns, month
//!   and day names, direction, parent and plural rules; the first day of
//!   the week for each region; the regions that measure paper in inches;
//!   and the likely subtags for the languages kept.
//! - `crates/dovetail-locale/tests/data/plural_samples.txt`: CLDR's samples
//!   for every plural rule, with the category each must give.
//!
//! It runs `rustfmt` on the tables, so they are the same as the committed
//! copy. Never edit the generated files by hand: change this tool and run
//! it.

mod json;
mod plural;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use json::Json;

/// The languages kept (D0037), by their CLDR codes. `no` is Norwegian, of
/// which `nb` is the written standard CLDR names apart.
const LANGUAGES: [&str; 44] = [
  "ar", "bn", "ca", "cs", "da", "de", "el", "en", "es", "et", "fa", "fi",
  "fil", "fr", "he", "hi", "hr", "hu", "id", "it", "ja", "ko", "lt", "lv",
  "ms", "nb", "nl", "no", "pl", "pt", "ro", "ru", "sk", "sl", "sr", "sv", "sw",
  "ta", "th", "tr", "uk", "ur", "vi", "zh",
];

/// Plural categories in the order CLDR lists them, with their names in
/// `PluralCategory`.
const CATEGORIES: [(&str, &str); 6] = [
  ("zero", "Zero"),
  ("one", "One"),
  ("two", "Two"),
  ("few", "Few"),
  ("many", "Many"),
  ("other", "Other"),
];

/// CLDR's day keys, from Monday, as Dovetail counts them.
const DAYS: [&str; 7] = [
  "mon", "tue", "wed", "thu", "fri", "sat", "sun",
];

fn main() -> ExitCode {
  let Some(version) = std::env::args().nth(1) else {
    eprintln!("usage: cargo run -p cldr-gen -- <CLDR version, such as 49.0.0>");
    return ExitCode::FAILURE;
  };
  match run(&version) {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("cldr-gen: {e}");
      ExitCode::FAILURE
    },
  }
}

/// Reads the JSON file at `path` under the data folder.
fn read(
  data: &Path,
  path: &str,
) -> Result<Json, String> {
  let file = data.join(path);
  let text = std::fs::read_to_string(&file).map_err(|e| {
    format!(
      "cannot read {} ({e}); see this tool's notes on downloading CLDR",
      file.display()
    )
  })?;
  json::parse(&text).map_err(|e| format!("{}: {e}", file.display()))
}

/// The text at `path`, or an error that names the file's locale.
fn text<'a>(
  value: &'a Json,
  path: &[&str],
  tag: &str,
) -> Result<&'a str, String> {
  value
    .at(path)
    .and_then(Json::text)
    .ok_or_else(|| format!("{tag}: no {}", path.join("/")))
}

/// What one locale holds. Equal records are stored once.
#[derive(Clone, PartialEq)]
struct Record {
  strings: Vec<String>,
  rtl: bool,
  min_grouping: u8,
  cardinal: usize,
  ordinal: usize,
}

/// The names of the string fields, in order, as `field` constants. Fields
/// that are lists name their first entry and their length.
fn field_names() -> Vec<(&'static str, usize)> {
  vec![
    ("DIGITS", 1),
    ("DECIMAL", 1),
    ("GROUP", 1),
    ("MINUS", 1),
    ("PLUS", 1),
    ("PERCENT", 1),
    ("DECIMAL_PATTERN", 1),
    ("PERCENT_PATTERN", 1),
    ("DATE_FULL", 1),
    ("DATE_LONG", 1),
    ("DATE_MEDIUM", 1),
    ("DATE_SHORT", 1),
    ("TIME_MEDIUM", 1),
    ("TIME_SHORT", 1),
    ("DATE_TIME", 1),
    ("MONTH_YEAR", 1),
    ("MONTHS_WIDE", 12),
    ("MONTHS_ABBREVIATED", 12),
    ("MONTHS_ALONE_WIDE", 12),
    ("MONTHS_ALONE_ABBREVIATED", 12),
    ("DAYS_WIDE", 7),
    ("DAYS_ABBREVIATED", 7),
    ("DAYS_ALONE_SHORT", 7),
    ("AM", 1),
    ("PM", 1),
  ]
}

/// The record for `tag`, read from its files.
fn record(
  data: &Path,
  tag: &str,
  systems: &Json,
  cardinal: usize,
  ordinal: usize,
) -> Result<Record, String> {
  let numbers =
    read(data, &format!("cldr-numbers-full/main/{tag}/numbers.json"))?;
  let numbers = numbers
    .at(&["main", tag, "numbers"])
    .ok_or(format!("{tag}: no numbers"))?;
  let system = text(numbers, &["defaultNumberingSystem"], tag)?;
  let digits = text(systems, &[system, "_digits"], tag)?;
  let symbols = format!("symbols-numberSystem-{system}");
  let decimal = format!("decimalFormats-numberSystem-{system}");
  let percent = format!("percentFormats-numberSystem-{system}");
  let mut strings = vec![
    digits.to_owned(),
    text(numbers, &[&symbols, "decimal"], tag)?.to_owned(),
    text(numbers, &[&symbols, "group"], tag)?.to_owned(),
    text(numbers, &[&symbols, "minusSign"], tag)?.to_owned(),
    text(numbers, &[&symbols, "plusSign"], tag)?.to_owned(),
    text(numbers, &[&symbols, "percentSign"], tag)?.to_owned(),
    text(numbers, &[&decimal, "standard"], tag)?.to_owned(),
    text(numbers, &[&percent, "standard"], tag)?.to_owned(),
  ];
  let min_grouping: u8 = text(numbers, &["minimumGroupingDigits"], tag)?
    .parse()
    .map_err(|e| format!("{tag}: minimumGroupingDigits: {e}"))?;

  let dates = read(
    data,
    &format!("cldr-dates-full/main/{tag}/ca-gregorian.json"),
  )?;
  let g = dates
    .at(&[
      "main",
      tag,
      "dates",
      "calendars",
      "gregorian",
    ])
    .ok_or(format!("{tag}: no Gregorian calendar"))?;
  for size in ["full", "long", "medium", "short"] {
    strings.push(text(g, &["dateFormats", size], tag)?.to_owned());
  }
  for size in ["medium", "short"] {
    strings.push(text(g, &["timeFormats", size], tag)?.to_owned());
  }
  strings.push(text(g, &["dateTimeFormats", "medium"], tag)?.to_owned());
  strings.push(
    text(
      g,
      &[
        "dateTimeFormats",
        "availableFormats",
        "yMMMM",
      ],
      tag,
    )?
    .to_owned(),
  );
  for (context, width) in [
    ("format", "wide"),
    ("format", "abbreviated"),
    ("stand-alone", "wide"),
    ("stand-alone", "abbreviated"),
  ] {
    for month in 1..=12 {
      strings.push(
        text(
          g,
          &[
            "months",
            context,
            width,
            &month.to_string(),
          ],
          tag,
        )?
        .to_owned(),
      );
    }
  }
  for (context, width) in [
    ("format", "wide"),
    ("format", "abbreviated"),
    ("stand-alone", "short"),
  ] {
    for day in DAYS {
      strings.push(text(g, &["days", context, width, day], tag)?.to_owned());
    }
  }
  strings.push(
    text(
      g,
      &[
        "dayPeriods",
        "format",
        "abbreviated",
        "am",
      ],
      tag,
    )?
    .to_owned(),
  );
  strings.push(
    text(
      g,
      &[
        "dayPeriods",
        "format",
        "abbreviated",
        "pm",
      ],
      tag,
    )?
    .to_owned(),
  );
  let count: usize = field_names().iter().map(|(_, n)| n).sum();
  assert_eq!(
    strings.len(),
    count,
    "{tag}: the fields and field_names differ"
  );

  let layout = read(data, &format!("cldr-misc-full/main/{tag}/layout.json"))?;
  let order = text(
    &layout,
    &[
      "main",
      tag,
      "layout",
      "orientation",
      "characterOrder",
    ],
    tag,
  )?;
  Ok(Record {
    strings,
    rtl: order == "right-to-left",
    min_grouping,
    cardinal,
    ordinal,
  })
}

/// Plural rule sets for the languages kept: each key (such as `pt` or
/// `pt-PT`) with its rules as Rust, in CLDR's order of categories.
fn rule_sets(
  rules: &Json,
  samples: &mut String,
  kind: &str,
) -> Result<Vec<(String, String)>, String> {
  let mut sets = Vec::new();
  for (key, set) in rules.fields() {
    if !LANGUAGES.contains(&key.split('-').next().unwrap_or("")) {
      continue;
    }
    let mut out = String::from("&[");
    for (name, category) in CATEGORIES {
      let Some(rule) = set
        .get(&format!("pluralRule-count-{name}"))
        .and_then(Json::text)
      else {
        continue;
      };
      for sample in plural::samples(rule) {
        writeln!(samples, "{key}\t{kind}\t{name}\t{sample}").unwrap();
      }
      if let Some(condition) =
        plural::condition(rule).map_err(|e| format!("{key}: {e}"))?
      {
        write!(
          out,
          "Rule {{ category: PluralCategory::{category}, or: {condition} }}, "
        )
        .unwrap();
      }
    }
    out.push(']');
    sets.push((key.clone(), out));
  }
  sets.sort();
  Ok(sets)
}

/// The rule set for `tag`: its own, or its language's.
fn rule_set_for(
  sets: &[(String, String)],
  tag: &str,
) -> Result<usize, String> {
  let mut t = tag;
  loop {
    if let Some(i) = sets.iter().position(|(k, _)| k == t) {
      return Ok(i);
    }
    match t.rfind('-') {
      Some(cut) => t = &t[..cut],
      None => return Err(format!("{tag}: no plural rules")),
    }
  }
}

fn run(version: &str) -> Result<(), String> {
  let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
  let data = root.join("tools/cldr/data").join(version);

  let available = read(&data, "cldr-core/availableLocales.json")?;
  let coverage = read(&data, "cldr-core/coverageLevels.json")?;
  let parents = read(&data, "cldr-core/supplemental/parentLocales.json")?;
  let cardinals = read(&data, "cldr-core/supplemental/plurals.json")?;
  let ordinals = read(&data, "cldr-core/supplemental/ordinals.json")?;
  let weeks = read(&data, "cldr-core/supplemental/weekData.json")?;
  let likely = read(&data, "cldr-core/supplemental/likelySubtags.json")?;
  let measures = read(&data, "cldr-core/supplemental/measurementData.json")?;
  let systems = read(&data, "cldr-core/supplemental/numberingSystems.json")?;
  let systems = systems
    .at(&["supplemental", "numberingSystems"])
    .ok_or("no numberingSystems")?;

  // The locales kept: the languages' locales with modern coverage.
  let Some(Json::List(full)) = available.at(&["availableLocales", "full"])
  else {
    return Err("no availableLocales/full".into());
  };
  let levels = coverage
    .get("effectiveCoverageLevels")
    .ok_or("no effectiveCoverageLevels")?;
  let kept: BTreeSet<String> = full
    .iter()
    .filter_map(Json::text)
    .filter(|t| LANGUAGES.contains(&t.split('-').next().unwrap_or("")))
    .filter(|t| levels.get(t).and_then(Json::text) == Some("modern"))
    .map(str::to_owned)
    .collect();

  // Plural rules.
  let mut samples = String::new();
  let cardinal = rule_sets(
    cardinals
      .at(&["supplemental", "plurals-type-cardinal"])
      .ok_or("no cardinal plurals")?,
    &mut samples,
    "cardinal",
  )?;
  let ordinal = rule_sets(
    ordinals
      .at(&["supplemental", "plurals-type-ordinal"])
      .ok_or("no ordinal plurals")?,
    &mut samples,
    "ordinal",
  )?;

  // Each locale's record and parent.
  let explicit = parents
    .at(&[
      "supplemental",
      "parentLocales",
      "parentLocale",
    ])
    .ok_or("no parentLocale")?;
  let parent_of = |tag: &str| -> Option<String> {
    let mut t = tag.to_owned();
    loop {
      let next = match explicit.get(&t).and_then(Json::text) {
        Some("root") => return None,
        Some(p) => p.to_owned(),
        None => t[..t.rfind('-')?].to_owned(),
      };
      if kept.contains(&next) {
        return Some(next);
      }
      t = next;
    }
  };
  let mut records = BTreeMap::new();
  for tag in &kept {
    let r = record(
      &data,
      tag,
      systems,
      rule_set_for(&cardinal, tag)?,
      rule_set_for(&ordinal, tag)?,
    )?;
    records.insert(tag.clone(), r);
  }

  // A locale whose record is its parent's is stored only as an alias.
  let depth = |tag: &str| -> usize {
    let mut n = 0;
    let mut t = tag.to_owned();
    while let Some(p) = parent_of(&t) {
      n += 1;
      t = p;
    }
    n
  };
  let mut order: Vec<&String> = kept.iter().collect();
  order.sort_by_key(|t| (depth(t), (*t).clone()));
  let mut stored_as: HashMap<String, String> = HashMap::new();
  for tag in order {
    let target = match parent_of(tag) {
      Some(p) => {
        let p = stored_as[&p].clone();
        if records[&p] == records[tag] {
          p
        } else {
          tag.clone()
        }
      },
      None => tag.clone(),
    };
    stored_as.insert(tag.clone(), target);
  }
  let stored: Vec<&String> = kept
    .iter()
    .filter(|t| stored_as[*t] == **t)
    .collect();
  let index: HashMap<&str, usize> = stored
    .iter()
    .enumerate()
    .map(|(i, t)| (t.as_str(), i))
    .collect();

  // One copy of each string.
  let mut pool: Vec<String> = Vec::new();
  let mut pooled: HashMap<String, usize> = HashMap::new();
  let mut id = |s: &str| -> usize {
    if let Some(&i) = pooled.get(s) {
      return i;
    }
    pool.push(s.to_owned());
    pooled.insert(s.to_owned(), pool.len() - 1);
    pool.len() - 1
  };
  let mut rows = String::new();
  for tag in &stored {
    let r = &records[*tag];
    let parent = match parent_of(tag) {
      Some(p) => format!("Some({})", index[stored_as[&p].as_str()]),
      None => "None".into(),
    };
    let ids: Vec<String> = r
      .strings
      .iter()
      .map(|s| id(s).to_string())
      .collect();
    writeln!(
      rows,
      "  LocaleData {{ tag: {tag:?}, parent: {parent}, rtl: {}, min_grouping: {}, cardinal: {}, ordinal: {}, strings: [{}] }},",
      r.rtl,
      r.min_grouping,
      r.cardinal,
      r.ordinal,
      ids.join(", ")
    )
    .unwrap();
  }
  if pool.len() > usize::from(u16::MAX) {
    return Err(format!("{} strings do not fit a u16", pool.len()));
  }
  let mut aliases: Vec<(&String, usize)> = kept
    .iter()
    .filter(|t| stored_as[*t] != **t)
    .map(|t| (t, index[stored_as[t].as_str()]))
    .collect();
  // A tag with no data of its own whose parent CLDR names, such as `nb`,
  // whose data is `no`'s.
  for (child, parent) in explicit.fields() {
    let language = child.split('-').next().unwrap_or("");
    if kept.contains(child) || !LANGUAGES.contains(&language) {
      continue;
    }
    if let Some(p) = parent.text().filter(|p| kept.contains(*p)) {
      aliases.push((child, index[stored_as[p].as_str()]));
    }
  }
  aliases.sort();

  // The first day of the week for each region, from Monday as 0.
  let mut first_day: Vec<(String, usize)> = Vec::new();
  for (region, day) in weeks
    .at(&["supplemental", "weekData", "firstDay"])
    .ok_or("no firstDay")?
    .fields()
  {
    if region.contains('-') {
      continue;
    }
    let day = day.text().unwrap_or("");
    let n = DAYS
      .iter()
      .position(|d| *d == day)
      .ok_or(format!("firstDay {region}: {day:?}"))?;
    first_day.push((region.clone(), n));
  }
  first_day.sort();

  // The regions that measure paper in inches: those on the US system,
  // and those whose paper is US Letter.
  let mut inches: Vec<String> = Vec::new();
  for (key, value) in [
    ("measurementSystem", "US"),
    ("paperSize", "US-Letter"),
  ] {
    for (region, system) in measures
      .at(&["supplemental", "measurementData", key])
      .ok_or(format!("no {key}"))?
      .fields()
    {
      if system.text() == Some(value) && !inches.contains(region) {
        inches.push(region.clone());
      }
    }
  }
  inches.sort();

  // Likely subtags for the languages kept, and for `und` with a script or
  // region, which a bare script or region needs.
  let mut likely_rows: Vec<(String, String)> = Vec::new();
  for (from, to) in likely
    .at(&["supplemental", "likelySubtags"])
    .ok_or("no likelySubtags")?
    .fields()
  {
    let language = from.split('-').next().unwrap_or("");
    let to_language = to
      .text()
      .unwrap_or("")
      .split('-')
      .next()
      .unwrap_or("");
    if LANGUAGES.contains(&language)
      || (language == "und" && LANGUAGES.contains(&to_language))
    {
      likely_rows.push((from.clone(), to.text().unwrap_or("").to_owned()));
    }
  }
  likely_rows.sort();

  // The tables.
  let mut out = String::new();
  writeln!(
    out,
    "//! Generated by `tools/cldr-gen` from the Unicode CLDR, version"
  )
  .unwrap();
  writeln!(
    out,
    "//! {version}. Do not edit: change the tool and run it (D0037)."
  )
  .unwrap();
  writeln!(out, "//!").unwrap();
  writeln!(
    out,
    "//! CLDR data is © Unicode, Inc., under the Unicode License v3: see"
  )
  .unwrap();
  writeln!(
    out,
    "//! `NOTICE` and <https://www.unicode.org/license.txt>."
  )
  .unwrap();
  writeln!(out).unwrap();
  writeln!(out, "use super::LocaleData;").unwrap();
  writeln!(
    out,
    "use crate::plural::{{Operand, PluralCategory, Relation, Rule}};"
  )
  .unwrap();
  writeln!(out).unwrap();
  writeln!(out, "/// The CLDR version the tables come from.").unwrap();
  writeln!(out, "pub const CLDR_VERSION: &str = {version:?};").unwrap();
  writeln!(out).unwrap();
  writeln!(
    out,
    "/// Where each of a locale's strings is in `LocaleData::strings`. A list"
  )
  .unwrap();
  writeln!(
    out,
    "/// (months from January, days from Monday) starts at its constant."
  )
  .unwrap();
  writeln!(out, "pub(crate) mod field {{").unwrap();
  let mut at = 0;
  for (name, len) in field_names() {
    writeln!(out, "  pub(crate) const {name}: usize = {at};").unwrap();
    at += len;
  }
  writeln!(out, "}}").unwrap();
  writeln!(out).unwrap();
  writeln!(out, "/// How many strings each locale has.").unwrap();
  writeln!(out, "pub(crate) const FIELDS: usize = {at};").unwrap();
  writeln!(out).unwrap();
  writeln!(out, "/// Every string, once.").unwrap();
  writeln!(out, "pub(crate) static STRINGS: [&str; {}] = [", pool.len())
    .unwrap();
  for s in &pool {
    writeln!(out, "  {s:?},").unwrap();
  }
  writeln!(out, "];").unwrap();
  for (name, doc, sets) in [
    (
      "CARDINAL",
      "Cardinal plural rules (one book, two books)",
      &cardinal,
    ),
    ("ORDINAL", "Ordinal plural rules (1st, 2nd)", &ordinal),
  ] {
    writeln!(out).unwrap();
    writeln!(
      out,
      "/// {doc}, by language. A number no rule takes is `Other`."
    )
    .unwrap();
    writeln!(
      out,
      "pub(crate) static {name}: [(&str, &[Rule]); {}] = [",
      sets.len()
    )
    .unwrap();
    for (key, rules) in sets.iter() {
      writeln!(out, "  ({key:?}, {rules}),").unwrap();
    }
    writeln!(out, "];").unwrap();
  }
  writeln!(out).unwrap();
  writeln!(
    out,
    "/// The locales, sorted by tag. `parent` and the rules are indexes."
  )
  .unwrap();
  writeln!(
    out,
    "pub(crate) static LOCALES: [LocaleData; {}] = [",
    stored.len()
  )
  .unwrap();
  out.push_str(&rows);
  writeln!(out, "];").unwrap();
  writeln!(out).unwrap();
  writeln!(
    out,
    "/// Locales whose data is another's, with that one's index."
  )
  .unwrap();
  writeln!(
    out,
    "pub(crate) static ALIASES: [(&str, u16); {}] = [",
    aliases.len()
  )
  .unwrap();
  for (tag, i) in &aliases {
    writeln!(out, "  ({tag:?}, {i}),").unwrap();
  }
  writeln!(out, "];").unwrap();
  writeln!(out).unwrap();
  writeln!(
    out,
    "/// The first day of the week in each region, from Monday as 0. A region"
  )
  .unwrap();
  writeln!(out, "/// not listed uses `001`'s.").unwrap();
  writeln!(
    out,
    "pub(crate) static FIRST_DAY: [(&str, u8); {}] = [",
    first_day.len()
  )
  .unwrap();
  for (region, day) in &first_day {
    writeln!(out, "  ({region:?}, {day}),").unwrap();
  }
  writeln!(out, "];").unwrap();
  writeln!(out).unwrap();
  writeln!(
    out,
    "/// The regions that measure paper in inches: on the US system, or using"
  )
  .unwrap();
  writeln!(out, "/// US Letter paper.").unwrap();
  writeln!(
    out,
    "pub(crate) static INCH_REGIONS: [&str; {}] = [",
    inches.len()
  )
  .unwrap();
  for region in &inches {
    writeln!(out, "  {region:?},").unwrap();
  }
  writeln!(out, "];").unwrap();
  writeln!(out).unwrap();
  writeln!(
    out,
    "/// Likely subtags: the script and region a tag most likely means."
  )
  .unwrap();
  writeln!(
    out,
    "pub(crate) static LIKELY: [(&str, &str); {}] = [",
    likely_rows.len()
  )
  .unwrap();
  for (from, to) in &likely_rows {
    writeln!(out, "  ({from:?}, {to:?}),").unwrap();
  }
  writeln!(out, "];").unwrap();

  let tables = root.join("crates/dovetail-locale/src/cldr/tables.rs");
  std::fs::create_dir_all(tables.parent().unwrap())
    .map_err(|e| e.to_string())?;
  std::fs::write(&tables, out)
    .map_err(|e| format!("{}: {e}", tables.display()))?;
  let fmt = Command::new("rustfmt")
    .arg("--edition")
    .arg("2024")
    .arg(&tables)
    .status()
    .map_err(|e| format!("cannot run rustfmt: {e}"))?;
  if !fmt.success() {
    return Err("rustfmt failed on the tables".into());
  }
  let tests = root.join("crates/dovetail-locale/tests/data/plural_samples.txt");
  std::fs::create_dir_all(tests.parent().unwrap())
    .map_err(|e| e.to_string())?;
  let header = format!(
    "# CLDR {version}'s plural samples: language, cardinal or ordinal, category,\n# number. Generated by tools/cldr-gen (D0037); do not edit.\n"
  );
  std::fs::write(&tests, header + &samples)
    .map_err(|e| format!("{}: {e}", tests.display()))?;

  let size = std::fs::metadata(&tables)
    .map(|m| m.len())
    .unwrap_or(0);
  println!(
    "{} locales ({} stored, {} aliases), {} strings, {} cardinal and {} ordinal rule sets; {} KB of source",
    kept.len(),
    stored.len(),
    aliases.len(),
    pool.len(),
    cardinal.len(),
    ordinal.len(),
    size / 1024
  );
  Ok(())
}
