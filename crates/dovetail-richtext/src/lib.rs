//! Rich text for Dovetail UI (M26, D0031): text with styles in paragraphs,
//! shown and edited in one text box.
//!
//! - [`RichDocument`] holds paragraphs of runs. Each run has a style, and
//!   each paragraph a format: a heading, a list item, an alignment.
//! - [`show`] turns a document into the text and spans an element shows.
//! - [`RichTextEditor`] edits a document, and [`RichTextView`] shows one.
//!
//! This makes a word bold and writes the document as Markdown:
//!
//! ```
//! use dovetail_richtext::RichDocument;
//!
//! let mut doc = RichDocument::plain("Hello world");
//! doc.restyle(0..5, |s| s.bold = true);
//! assert_eq!(doc.paragraphs()[0].runs.len(), 2);
//! assert_eq!(doc.to_markdown(), "**Hello** world\n");
//!
//! let read = RichDocument::from_markdown(&doc.to_markdown());
//! assert_eq!(read, doc);
//! ```

// The macros refer to the core as `::dovetail`.
extern crate dovetail_core as dovetail;

dovetail_locale::messages!(complete);

mod controls;
mod editor;
mod format;
mod html;
mod markdown;
mod model;
mod native;
mod rtf;
mod show;

pub use controls::{RichTextEditor, RichTextView};
pub use dovetail_text::{Direction, Extend, Step};
pub use editor::{Composing, RichEditor, StyleToggle};
pub use format::{FormattingToolbar, define_format_commands};
pub use model::{
  Block, Paragraph, ParagraphFormat, RichDocument, Run, RunStyle, Styles,
};
pub use native::RichTextReadError;
pub use show::{Look, bullet, show};

impl RichDocument {
  /// The document as an HTML fragment.
  pub fn to_html(&self) -> String {
    html::to_html(self)
  }

  /// A document read from HTML, keeping the styles the model has.
  pub fn from_html(html: &str) -> RichDocument {
    html::from_html(html)
  }

  /// The document as Markdown.
  pub fn to_markdown(&self) -> String {
    markdown::to_markdown(self)
  }

  /// A document read from Markdown.
  pub fn from_markdown(text: &str) -> RichDocument {
    markdown::from_markdown(text)
  }

  /// The document in Dovetail's own format.
  pub fn to_native(&self) -> String {
    native::to_native(self)
  }

  /// A document read from Dovetail's own format.
  ///
  /// # Errors
  ///
  /// [`RichTextReadError`], with the line, when the text is not a document
  /// in this format, or has a line that cannot be read.
  pub fn from_native(text: &str) -> Result<RichDocument, RichTextReadError> {
    native::from_native(text)
  }

  /// The document as RTF.
  pub fn to_rtf(&self) -> String {
    rtf::to_rtf(self)
  }

  /// A document read from RTF, keeping the styles the model has.
  pub fn from_rtf(rtf: &str) -> RichDocument {
    rtf::from_rtf(rtf)
  }
}

/// State for unit tests: made while a component builds, as all state must
/// be, and kept while the returned tree lives.
#[cfg(test)]
pub(crate) mod tests_support {
  use std::any::Any;
  use std::cell::RefCell;

  type Maker = Box<dyn FnOnce() -> Box<dyn Any>>;
  thread_local! {
    static MAKE: RefCell<Option<Maker>> = RefCell::new(None);
    static MADE: RefCell<Option<Box<dyn Any>>> = RefCell::new(None);
  }
  struct Host;
  impl dovetail::Component for Host {
    type Props = ();

    fn build(
      _: &(),
      _: &mut dovetail::BuildContext<'_>,
    ) -> dovetail::View {
      if let Some(make) = MAKE.with_borrow_mut(Option::take) {
        let made = make();
        MADE.with_borrow_mut(|m| *m = Some(made));
      }
      dovetail::View::Empty
    }
  }

  pub(crate) fn owned<T: Clone + 'static>(
    make: impl FnOnce() -> T + 'static
  ) -> (dovetail::Tree, T) {
    MAKE.with_borrow_mut(|m| {
      *m = Some(Box::new(move || Box::new(make()) as Box<dyn Any>));
    });
    let mut tree = dovetail::Tree::new();
    tree.mount(dovetail::View::component::<Host>(()));
    let made = MADE
      .with_borrow_mut(Option::take)
      .expect("made while building")
      .downcast::<T>()
      .expect("the type asked for");
    (tree, *made)
  }
}
