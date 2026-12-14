//! Fonts, glyph rasterising, font fallback and text shaping for Dovetail UI
//! (M06). Everything here is Dovetail's own code ([D0002]).
//!
//! - [`Font`] reads a TrueType font file or one font of a collection
//!   (`.ttc`): metrics, the character map, advances and glyph outlines.
//! - [`rasterize`] turns a glyph outline into anti-aliased coverage.
//! - [`Fonts`] is an ordered list of fonts: the first is the main font, the
//!   rest are used, in order, for characters the main font does not have.
//!   [`Fonts::system`] finds the operating system's fonts.
//! - [`Fonts::shape`] places the glyphs of one line of text.
//!
//! - Arabic is shaped with `GSUB` and `GPOS` marks, and text that mixes
//!   directions is put in order by the bidirectional algorithm (M13,
//!   D0018).
//!
//! This shapes a word with the system's fonts. A system with no fonts
//! that can be read gives a line with no glyphs:
//!
//! ```
//! use dovetail_text::Fonts;
//!
//! let fonts = Fonts::system();
//! let line = fonts.shape("Hello", 16.0);
//! assert_eq!(line.len, 5);
//! if !fonts.is_empty() {
//!   assert_eq!(line.glyphs.len(), 5);
//!   assert!(line.width > 0.0);
//!   // The caret after the last letter is at the end of the line.
//!   assert_eq!(line.caret_x(5), line.width);
//! }
//! ```
//!
//! [D0002]: https://github.com/obsidianreachltd/dovetail-ui/blob/main/docs/decisions/D0002-build-own-stack.md

mod bidi;
mod cff;
mod edit;
mod font;
mod fonts;
mod kern;
mod language;
mod otl;
mod outline;
mod problems;
mod raster;
mod read;
mod shaping;
mod unicode;

pub use bidi::{
  BidiLevels, bracket_key, paragraph_level, resolve as resolve_bidi,
  visual_order,
};
pub use edit::{Direction, Extend, Step, TextBuffer, Visual};
pub use font::{Font, FontError, LineMetrics, WeakFont};
pub use fonts::{
  ClusterPlace, Family, Fonts, SYNTHETIC_SLANT, ShapedGlyph, ShapedLine,
};
pub use language::Language;
pub use outline::{Outline, Point, Segment};
pub use problems::{ProblemReporter, TextProblem, set_problem_reporter};
pub use raster::{GlyphBitmap, embolden, rasterize};
pub use unicode::{
  BidiClass, JoiningType, LineBreakClass, UNICODE_VERSION, bidi_class,
  grapheme_boundaries, joining_type, line_break_class, line_breaks, mirror,
  next_grapheme, previous_grapheme,
};
