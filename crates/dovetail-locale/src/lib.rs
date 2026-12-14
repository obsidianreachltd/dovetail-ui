//! Localisation for Dovetail UI (M22, D0037): the user's locale, plural
//! rules, and the CLDR's data for numbers and dates in about 40 languages.
//!
//! - [`Localised`] gives a locale to everything inside it: the system's,
//!   or one the application chooses. [`locale()`], [`format_locale()`]
//!   and [`layout_direction()`] read it.
//! - [`PluralRules`] says which form of a word a number takes, such as
//!   "1 file" and "2 files", or Arabic's six forms.
//! - [`messages!`] embeds a package's messages, written in a subset of
//!   Fluent, and [`tr!`] gives one in the current locale. The build checks
//!   each `tr!` against the English messages.
//! - [`NumberFormat`] and [`DateFormat`] write and read numbers, dates and
//!   times in a locale's way.
//! - The data comes from the Unicode CLDR, version [`CLDR_VERSION`],
//!   through `tools/cldr-gen`.
//!
//! A message in English and German, with a form for one and for more.
//! A package usually writes its messages in files and embeds them with
//! [`messages!`]:
//!
//! ```
//! use dovetail_locale::{Arg, Locale, Messages};
//!
//! const EN: &str = "
//! files = { $count ->
//!     [one] One file
//!    *[other] { $count } files
//! }
//! ";
//! const DE: &str = "
//! files = { $count ->
//!     [one] Eine Datei
//!    *[other] { $count } Dateien
//! }
//! ";
//! static MESSAGES: Messages = Messages::new("example", &[("en", EN), ("de", DE)]);
//!
//! let (en, de) = (Locale::parse("en").unwrap(), Locale::parse("de").unwrap());
//! let files = |locale, count: u32| {
//!   MESSAGES.format(locale, "files", &[("count", Arg::from(count))])
//! };
//! assert_eq!(files(en, 1), "One file");
//! assert_eq!(files(de, 1200), "1.200 Dateien");
//! ```

// The macros refer to the core as `::dovetail`.
extern crate dovetail_core as dovetail;

mod cldr;
mod fluent;
mod format;
mod localised;
mod messages;
mod plural;

pub use cldr::CLDR_VERSION;
pub use dovetail_core::{LayoutDirection, Locale, LocaleError};
pub use fluent::MessageFileError;
pub use format::{
  DateFormat, DatePart, DateStyle, NumberFormat, ParseNumberError, TimeStyle,
  uses_inches,
};
pub use localised::{
  Localised, LocalisedProps, direction_of, format_locale, layout_direction,
  locale, mirror_key,
};
pub use messages::{Arg, Messages};
pub use plural::{
  ParseOperandsError, PluralCategory, PluralOperands, PluralRules,
};

/// What the macros call. Not part of the API.
#[doc(hidden)]
pub mod __private {
  pub use crate::messages::{assert_messages, translate};
  pub use dovetail_macros::{check_message, embed_messages};
}

/// Embeds the package's messages: one file for each language in its
/// `messages` folder, such as `messages/en.ftl` and `messages/de.ftl`.
/// Call it once, at the root of the crate, before using [`tr!`]. The
/// example is not run, as this package has no `messages` folder.
///
/// ```ignore
/// dovetail::locale::messages!();
/// ```
///
/// It makes a static, `MESSAGES`, with the package's [`Messages`], and a
/// test that fails when a file cannot be read, or has a message or a
/// placeholder that English lacks. English, `en.ftl`, must be there: other
/// languages fall back to it.
///
/// `messages!(complete)` also fails the test when a language lacks one of
/// English's messages. Dovetail's own packages use it.
#[macro_export]
macro_rules! messages {
  () => {
    $crate::messages!(@make false);
  };
  (complete) => {
    $crate::messages!(@make true);
  };
  (@make $complete:literal) => {
    /// This package's messages, from its `messages` folder.
    pub(crate) static MESSAGES: $crate::Messages = $crate::Messages::new(
      ::core::env!("CARGO_PKG_NAME"),
      $crate::__private::embed_messages!(),
    );

    #[cfg(test)]
    #[test]
    fn messages_are_read_and_match_english() {
      $crate::__private::assert_messages(&MESSAGES, $complete);
    }
  };
}

/// Makes the message files in `folder`, relative to the package, override
/// `package`'s, such as `dovetail-controls`. Call it when the application
/// starts. A message the files lack comes from the package as before.
/// The example is not run, as this package has no such folder.
///
/// ```ignore
/// dovetail::locale::override_messages!("dovetail-controls", "messages/controls");
/// ```
#[macro_export]
macro_rules! override_messages {
  ($package:literal, $folder:literal) => {{
    static OVERRIDE: $crate::Messages = $crate::Messages::new(
      $package,
      $crate::__private::embed_messages!($folder),
    );
    OVERRIDE.override_package();
  }};
}

/// The text of one of the package's messages in the locale of the
/// component that is building, with values for its placeholders. The
/// example is not run, as this package has no `messages` folder.
///
/// ```ignore
/// tr!("save")
/// tr!("save.tooltip")
/// tr!("files", count = files.len())
/// ```
///
/// The build fails when `messages/en.ftl` has no such message, or when the
/// names given are not its placeholders. A value is text or a number;
/// numbers choose a variant by their plural category. The crate must call
/// [`messages!`] at its root.
#[macro_export]
#[allow(
  clippy::crate_in_macro_def,
  reason = "MESSAGES is the calling crate's, made by messages!()"
)]
macro_rules! tr {
  ($key:literal $(, $name:ident = $value:expr)* $(,)?) => {{
    $crate::__private::check_message!($key $(, $name)*);
    $crate::__private::translate(
      &crate::MESSAGES,
      $key,
      &[$((::core::stringify!($name), $crate::Arg::from($value))),*],
    )
  }};
}
