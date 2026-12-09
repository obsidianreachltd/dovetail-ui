//! Names for the theme's choices, so they can be kept as text, such as
//! in `Settings` (M34): `ThemeMode` as `system`, `light` or `dark`, and
//! `Density` as `comfortable` or `compact`. Each reads back what it
//! writes, in any case.

use std::fmt;
use std::str::FromStr;

use crate::ThemeMode;
use crate::data::Density;

/// Text that is not the name of one of a choice's values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseChoiceError {
  /// The text that was read.
  pub text: String,
  /// The names that would have been read.
  pub expected: &'static [&'static str],
}

impl fmt::Display for ParseChoiceError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    write!(
      f,
      "`{}` is not one of: {}",
      self.text,
      self.expected.join(", ")
    )
  }
}

impl std::error::Error for ParseChoiceError {}

/// The value of `values` named `text`, in any case.
fn parse<T: Copy>(
  text: &str,
  values: &[(&'static str, T)],
  expected: &'static [&'static str],
) -> Result<T, ParseChoiceError> {
  values
    .iter()
    .find(|(name, _)| name.eq_ignore_ascii_case(text))
    .map(|(_, value)| *value)
    .ok_or_else(|| ParseChoiceError { text: text.to_owned(), expected })
}

const MODES: [(&str, ThemeMode); 3] = [
  ("system", ThemeMode::System),
  ("light", ThemeMode::Light),
  ("dark", ThemeMode::Dark),
];

impl ThemeMode {
  /// The mode's name: `system`, `light` or `dark`.
  pub fn name(self) -> &'static str {
    match self {
      ThemeMode::System => "system",
      ThemeMode::Light => "light",
      ThemeMode::Dark => "dark",
    }
  }
}

impl fmt::Display for ThemeMode {
  /// Writes the mode's [`name`](ThemeMode::name).
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str(self.name())
  }
}

impl FromStr for ThemeMode {
  type Err = ParseChoiceError;

  /// Reads `system`, `light` or `dark`, in any case.
  fn from_str(text: &str) -> Result<ThemeMode, ParseChoiceError> {
    parse(text, &MODES, &["system", "light", "dark"])
  }
}

const DENSITIES: [(&str, Density); 2] = [
  ("comfortable", Density::Comfortable),
  ("compact", Density::Compact),
];

impl Density {
  /// The density's name: `comfortable` or `compact`.
  pub fn name(self) -> &'static str {
    match self {
      Density::Comfortable => "comfortable",
      Density::Compact => "compact",
    }
  }
}

impl fmt::Display for Density {
  /// Writes the density's [`name`](Density::name).
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str(self.name())
  }
}

impl FromStr for Density {
  type Err = ParseChoiceError;

  /// Reads `comfortable` or `compact`, in any case.
  fn from_str(text: &str) -> Result<Density, ParseChoiceError> {
    parse(text, &DENSITIES, &["comfortable", "compact"])
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn every_mode_reads_back_as_written() {
    for (name, mode) in MODES {
      assert_eq!(mode.to_string(), name);
      assert_eq!(name.parse::<ThemeMode>(), Ok(mode));
    }
    assert_eq!("Dark".parse::<ThemeMode>(), Ok(ThemeMode::Dark));
  }

  #[test]
  fn every_density_reads_back_as_written() {
    for (name, density) in DENSITIES {
      assert_eq!(density.to_string(), name);
      assert_eq!(name.parse::<Density>(), Ok(density));
    }
    assert_eq!("COMPACT".parse::<Density>(), Ok(Density::Compact));
  }

  #[test]
  fn other_text_says_what_was_expected() {
    let error = "dim".parse::<ThemeMode>().unwrap_err();
    assert_eq!(
      error.to_string(),
      "`dim` is not one of: system, light, dark"
    );
    assert!("".parse::<Density>().is_err());
    assert!(" compact".parse::<Density>().is_err(), "not trimmed");
  }
}
