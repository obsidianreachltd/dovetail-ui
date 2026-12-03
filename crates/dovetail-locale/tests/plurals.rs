//! Every sample CLDR gives for every plural rule takes that rule's
//! category (M22). The samples are in `data/plural_samples.txt`, written
//! by `tools/cldr-gen`.

use dovetail_locale::{PluralCategory, PluralOperands, PluralRules};

#[test]
fn cldr_samples_take_their_categories() {
  let samples = include_str!("data/plural_samples.txt");
  let mut checked = 0;
  let mut wrong = Vec::new();
  for line in samples
    .lines()
    .filter(|l| !l.starts_with('#') && !l.is_empty())
  {
    let fields: Vec<&str> = line.split('\t').collect();
    let [language, kind, category, number] = fields[..] else {
      panic!("bad line {line:?}");
    };
    let rules = match kind {
      "cardinal" => PluralRules::cardinal(language),
      "ordinal" => PluralRules::ordinal(language),
      _ => panic!("bad kind in {line:?}"),
    };
    let expected = PluralCategory::from_name(category).expect(category);
    let n: PluralOperands = number
      .parse()
      .unwrap_or_else(|e| panic!("{line:?}: {e}"));
    let got = rules.category(n);
    if got != expected {
      wrong.push(format!("{language} {kind} {number}: {got}, not {expected}"));
    }
    checked += 1;
  }
  assert!(checked > 3000, "only {checked} samples");
  assert!(
    wrong.is_empty(),
    "{} of {checked} wrong:\n{}",
    wrong.len(),
    wrong.join("\n")
  );
}
