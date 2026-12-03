//! The clipboard, as controls see it (M06).
//!
//! Controls call [`clipboard_text`] and [`set_clipboard_text`]. The desktop
//! crate installs the system clipboard with [`set_clipboard`]. Until it
//! does, as in tests, the clipboard is a string inside the application.
//!
//! Styled text also goes as HTML and RTF (M26, D0031), with
//! [`clipboard_format`] and [`set_clipboard_formats`].

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

/// The clipboard could not be written: the system refused, or another
/// application held it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ClipboardError(());

impl ClipboardError {
  /// The error, for a [`Clipboard`] to return.
  pub fn new() -> ClipboardError {
    ClipboardError(())
  }
}

impl fmt::Display for ClipboardError {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str("the clipboard could not be written")
  }
}

impl std::error::Error for ClipboardError {}

/// A form text can take on the clipboard (M26).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClipFormat {
  /// Plain text.
  Text,
  /// An HTML fragment.
  Html,
  /// Rich Text Format.
  Rtf,
}

/// A place to copy plain text to and paste it from.
pub trait Clipboard {
  /// The text on the clipboard, or `None` when it holds no text or cannot
  /// be read.
  fn text(&self) -> Option<String>;

  /// Puts `text` on the clipboard.
  ///
  /// # Errors
  ///
  /// [`ClipboardError`] when the clipboard could not be written.
  fn set_text(
    &self,
    text: &str,
  ) -> Result<(), ClipboardError>;

  /// What is on the clipboard in `format`, if anything (M26). Without an
  /// implementation of its own, a clipboard has only plain text.
  fn format(
    &self,
    format: ClipFormat,
  ) -> Option<String> {
    match format {
      ClipFormat::Text => self.text(),
      ClipFormat::Html | ClipFormat::Rtf => None,
    }
  }

  /// Puts the same content on the clipboard in several formats at once,
  /// replacing what was there (M26). Without an implementation of its own,
  /// a clipboard takes only the plain text.
  ///
  /// # Errors
  ///
  /// [`ClipboardError`] when the clipboard could not be written, or
  /// `items` has no plain text and the clipboard takes nothing else.
  fn set_formats(
    &self,
    items: &[(ClipFormat, String)],
  ) -> Result<(), ClipboardError> {
    match items.iter().find(|(f, _)| *f == ClipFormat::Text) {
      Some((_, t)) => self.set_text(t),
      None => Err(ClipboardError::new()),
    }
  }
}

/// A clipboard that lives inside the application, with every format.
#[derive(Debug, Default)]
pub struct MemoryClipboard {
  items: RefCell<Vec<(ClipFormat, String)>>,
}

impl Clipboard for MemoryClipboard {
  fn text(&self) -> Option<String> {
    self.format(ClipFormat::Text)
  }

  fn set_text(
    &self,
    text: &str,
  ) -> Result<(), ClipboardError> {
    self.set_formats(&[(ClipFormat::Text, text.to_owned())])
  }

  fn format(
    &self,
    format: ClipFormat,
  ) -> Option<String> {
    self
      .items
      .borrow()
      .iter()
      .find(|(f, _)| *f == format)
      .map(|(_, t)| t.clone())
  }

  fn set_formats(
    &self,
    items: &[(ClipFormat, String)],
  ) -> Result<(), ClipboardError> {
    *self.items.borrow_mut() = items.to_vec();
    Ok(())
  }
}

thread_local! {
  static CLIPBOARD: RefCell<Rc<dyn Clipboard>> =
    RefCell::new(Rc::new(MemoryClipboard::default()));
}

/// Makes `clipboard` the clipboard for this thread, or a fresh
/// [`MemoryClipboard`] with `None`.
pub fn set_clipboard(clipboard: Option<Rc<dyn Clipboard>>) {
  let clipboard =
    clipboard.unwrap_or_else(|| Rc::new(MemoryClipboard::default()));
  CLIPBOARD.with_borrow_mut(|c| *c = clipboard);
}

/// The text on the clipboard. Line breaks are always `\n`.
pub fn clipboard_text() -> Option<String> {
  // The clipboard is cloned out first, so it may itself use this module.
  let clipboard = CLIPBOARD.with_borrow(Rc::clone);
  clipboard
    .text()
    .map(|t| t.replace("\r\n", "\n").replace('\r', "\n"))
}

/// Puts `text` on the clipboard.
///
/// # Errors
///
/// [`ClipboardError`] when the clipboard could not be written.
pub fn set_clipboard_text(text: &str) -> Result<(), ClipboardError> {
  let clipboard = CLIPBOARD.with_borrow(Rc::clone);
  clipboard.set_text(text)
}

/// What is on the clipboard in `format`, if anything (M26). Line breaks in
/// plain text are always `\n`.
pub fn clipboard_format(format: ClipFormat) -> Option<String> {
  if format == ClipFormat::Text {
    return clipboard_text();
  }
  let clipboard = CLIPBOARD.with_borrow(Rc::clone);
  clipboard.format(format)
}

/// Puts the same content on the clipboard in several formats at once
/// (M26): plain text should always be one of them.
///
/// # Errors
///
/// [`ClipboardError`] when the clipboard could not be written.
pub fn set_clipboard_formats(
  items: &[(ClipFormat, String)]
) -> Result<(), ClipboardError> {
  let clipboard = CLIPBOARD.with_borrow(Rc::clone);
  clipboard.set_formats(items)
}

/// Opens web addresses in the user's browser (M26).
pub type UrlOpener = Rc<dyn Fn(&str) -> bool>;

thread_local! {
  static OPENER: RefCell<Option<UrlOpener>> = const { RefCell::new(None) };
}

/// Installs what opens web addresses, or removes it with `None`. The
/// desktop crate installs the system's.
pub fn set_url_opener(opener: Option<UrlOpener>) {
  OPENER.with_borrow_mut(|o| *o = opener);
}

/// Opens `url` in the user's browser, if it is a web or mail address
/// (`http`, `https` or `mailto`) and something can open it. True when it
/// was opened.
pub fn open_url(url: &str) -> bool {
  let lower = url.trim().to_ascii_lowercase();
  let web = ["http://", "https://", "mailto:"]
    .iter()
    .any(|p| lower.starts_with(p));
  if !web {
    return false;
  }
  let opener = OPENER.with_borrow(Clone::clone);
  opener.is_some_and(|o| o(url.trim()))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_memory_clipboard_is_used_until_another_is_set() {
    set_clipboard(None);
    assert_eq!(clipboard_text(), None);
    assert_eq!(set_clipboard_text("a\r\nb"), Ok(()));
    assert_eq!(clipboard_text().as_deref(), Some("a\nb"));

    struct Fixed;
    impl Clipboard for Fixed {
      fn text(&self) -> Option<String> {
        Some("fixed".into())
      }
      fn set_text(
        &self,
        _: &str,
      ) -> Result<(), ClipboardError> {
        Err(ClipboardError::new())
      }
    }
    set_clipboard(Some(Rc::new(Fixed)));
    assert_eq!(clipboard_text().as_deref(), Some("fixed"));
    assert_eq!(set_clipboard_text("x"), Err(ClipboardError::new()));
    assert_eq!(clipboard_format(ClipFormat::Html), None, "text alone");
    set_clipboard(None);
  }

  #[test]
  fn formats_go_on_together_and_replace_what_was_there() {
    set_clipboard(None);
    assert!(
      set_clipboard_formats(&[
        (ClipFormat::Text, "hi".into()),
        (ClipFormat::Html, "<b>hi</b>".into()),
      ])
      .is_ok()
    );
    assert_eq!(
      clipboard_format(ClipFormat::Html).as_deref(),
      Some("<b>hi</b>")
    );
    assert_eq!(clipboard_text().as_deref(), Some("hi"));
    set_clipboard_text("plain").unwrap();
    assert_eq!(clipboard_format(ClipFormat::Html), None);
  }

  #[test]
  fn only_web_addresses_open() {
    use std::cell::Cell;
    let opened = Rc::new(Cell::new(0));
    let o = Rc::clone(&opened);
    set_url_opener(Some(Rc::new(move |_| {
      o.set(o.get() + 1);
      true
    })));
    assert!(open_url("https://example.com"));
    assert!(open_url("mailto:a@example.com"));
    assert!(!open_url("file:///etc/passwd"));
    assert!(!open_url("javascript:alert(1)"));
    assert_eq!(opened.get(), 2);
    set_url_opener(None);
    assert!(!open_url("https://example.com"));
  }
}
