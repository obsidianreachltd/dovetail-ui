//! CLDR's plural rules (UTS #35, part 3, "Language Plural Rules"), turned
//! into Rust data for `dovetail-locale`, and their samples turned into test
//! cases.

use std::fmt::Write as _;

/// A rule's condition as a Rust expression for `&[&[Relation]]`: relations
/// joined by `and` inside, and the groups joined by `or`. `None` for a rule
/// with no condition, which is always the last, `other`.
pub(crate) fn condition(rule: &str) -> Result<Option<String>, String> {
  let condition = rule.split('@').next().unwrap_or("").trim();
  if condition.is_empty() {
    return Ok(None);
  }
  let mut out = String::from("&[");
  for and in condition.split(" or ") {
    out.push_str("&[");
    for relation in and.split(" and ") {
      out.push_str(&self::relation(relation.trim())?);
      out.push_str(", ");
    }
    out.push_str("], ");
  }
  out.push(']');
  Ok(Some(out))
}

/// One relation, such as `n % 100 = 3..10` or `i != 0`, as a `Relation`.
fn relation(text: &str) -> Result<String, String> {
  let (expr, equal, ranges) = if let Some((a, b)) = text.split_once("!=") {
    (a, false, b)
  } else if let Some((a, b)) = text.split_once('=') {
    (a, true, b)
  } else {
    return Err(format!("no = or != in {text:?}"));
  };
  let expr = expr.trim();
  let (operand, modulo) = match expr.split_once('%') {
    Some((o, m)) => (
      o.trim(),
      m.trim()
        .parse::<u64>()
        .map_err(|e| format!("{text:?}: {e}"))?,
    ),
    None => (expr, 0),
  };
  let operand = match operand {
    "n" => "N",
    "i" => "I",
    "v" => "V",
    "w" => "W",
    "f" => "F",
    "t" => "T",
    "c" | "e" => "E",
    other => return Err(format!("unknown operand {other:?} in {text:?}")),
  };
  let mut list = String::new();
  for range in ranges.split(',') {
    let range = range.trim();
    let (a, b) = range.split_once("..").unwrap_or((range, range));
    let a: u64 = a
      .trim()
      .parse()
      .map_err(|e| format!("{text:?}: {e}"))?;
    let b: u64 = b
      .trim()
      .parse()
      .map_err(|e| format!("{text:?}: {e}"))?;
    write!(list, "({a}, {b}), ").unwrap();
  }
  Ok(format!(
    "Relation {{ operand: Operand::{operand}, modulo: {modulo}, equal: {equal}, ranges: &[{}] }}",
    list.trim_end_matches(", ")
  ))
}

/// The samples a rule lists after `@integer` and `@decimal`, with ranges
/// such as `2~16` or `0.0~1.5` written out.
pub(crate) fn samples(rule: &str) -> Vec<String> {
  let mut out = Vec::new();
  for part in rule.split('@').skip(1) {
    let part = part
      .trim_start_matches("integer")
      .trim_start_matches("decimal");
    for item in part.split(',') {
      let item = item.trim();
      if item.is_empty() || item == "…" {
        continue;
      }
      match item.split_once('~') {
        Some((a, b)) if !a.contains('c') && !b.contains('c') => {
          out.extend(range(a, b))
        },
        Some((a, b)) => {
          out.push(a.to_owned());
          out.push(b.to_owned());
        },
        None => out.push(item.to_owned()),
      }
    }
  }
  out
}

/// Every number from `a` to `b`, in steps of the last digit `a` shows.
fn range(
  a: &str,
  b: &str,
) -> Vec<String> {
  let places = a.split_once('.').map_or(0, |(_, f)| f.len());
  let scale = 10u64.pow(places as u32);
  let whole = |s: &str| -> u64 {
    let (i, f) = s.split_once('.').unwrap_or((s, ""));
    let f = format!("{f:0<places$}");
    i.parse::<u64>().unwrap() * scale
      + if places == 0 {
        0
      } else {
        f.parse::<u64>().unwrap()
      }
  };
  (whole(a)..=whole(b))
    .map(|n| {
      if places == 0 {
        n.to_string()
      } else {
        format!("{}.{:0places$}", n / scale, n % scale)
      }
    })
    .collect()
}
