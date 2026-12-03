//! The state of something that is on, off, or partly on (M30).

/// Whether something is on, off, or on for part of what it applies to,
/// as a check box over a list that is partly chosen, or bold over a
/// selection that is partly bold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CheckState {
  /// Off. The default.
  #[default]
  Off,
  /// On.
  On,
  /// On for some of what it applies to, and off for the rest.
  Mixed,
}

impl CheckState {
  /// True when it is on, not off or mixed.
  pub fn is_on(self) -> bool {
    self == CheckState::On
  }

  /// True when it is mixed.
  pub fn is_mixed(self) -> bool {
    self == CheckState::Mixed
  }

  /// The state of the whole, with one more part that is `on` or not: the
  /// same when the part agrees, and mixed when it does not.
  #[must_use]
  pub fn with(
    self,
    on: bool,
  ) -> CheckState {
    match (self, on) {
      (CheckState::On, true) | (CheckState::Off, false) => self,
      _ => CheckState::Mixed,
    }
  }
}

impl From<bool> for CheckState {
  fn from(on: bool) -> Self {
    if on { CheckState::On } else { CheckState::Off }
  }
}

#[cfg(test)]
mod tests {
  use super::CheckState;

  #[test]
  fn parts_that_disagree_are_mixed() {
    assert_eq!(CheckState::from(true).with(true), CheckState::On);
    assert_eq!(CheckState::from(false).with(false), CheckState::Off);
    assert_eq!(CheckState::On.with(false), CheckState::Mixed);
    assert_eq!(CheckState::Mixed.with(true), CheckState::Mixed);
    assert!(CheckState::On.is_on() && !CheckState::Mixed.is_on());
  }
}
