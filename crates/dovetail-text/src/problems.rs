//! Problems with fonts, told to the host so it can log them (M29). This
//! crate depends on nothing, so it has no log of its own: the desktop sets
//! a reporter that writes to Dovetail's log.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

/// Something this crate could not do with fonts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextProblem {
  /// A font file could not be read, so its characters come from the
  /// next font in the list.
  FontUnreadable {
    /// The file.
    path: PathBuf,
    /// Which font in a collection.
    index: u32,
    /// Why, as the system or the font reader said.
    why: String,
  },
  /// No font in the list has a character, so the main font's "missing"
  /// glyph is drawn. Told once for each block of 128 characters, so a
  /// page of text in a script with no font is told once, not for every
  /// letter.
  NoFont {
    /// The first such character found in its block.
    character: char,
  },
}

/// What is told of problems. Called on the thread that found them.
pub type ProblemReporter = Arc<dyn Fn(&TextProblem) + Send + Sync>;

static REPORTER: RwLock<Option<ProblemReporter>> = RwLock::new(None);
static TOLD: Mutex<Option<HashSet<Told>>> = Mutex::new(None);

#[derive(Hash, PartialEq, Eq)]
enum Told {
  Font(PathBuf, u32),
  Block(u32),
}

/// Sets what is told of problems with fonts, for every thread. With
/// `None`, nothing is told. Each problem is told once while the program
/// runs.
pub fn set_problem_reporter(reporter: Option<ProblemReporter>) {
  *REPORTER
    .write()
    .unwrap_or_else(PoisonError::into_inner) = reporter;
}

pub(crate) fn tell(problem: TextProblem) {
  let reporter = REPORTER
    .read()
    .unwrap_or_else(PoisonError::into_inner)
    .clone();
  let Some(reporter) = reporter else {
    return;
  };
  let key = match &problem {
    TextProblem::FontUnreadable { path, index, .. } => {
      Told::Font(path.clone(), *index)
    },
    TextProblem::NoFont { character } => Told::Block(*character as u32 / 128),
  };
  let first = TOLD
    .lock()
    .unwrap_or_else(PoisonError::into_inner)
    .get_or_insert_default()
    .insert(key);
  if first {
    reporter(&problem);
  }
}
