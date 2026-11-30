//! Rich text for Dovetail UI (M26, D0031): text with styles in paragraphs,
//! shown and edited in one text box.
//!
//! - [`RichDocument`] holds paragraphs of runs. Each run has a style, and
//!   each paragraph a format: a heading, a list item, an alignment.
//! - [`show`] turns a document into the text and spans an element shows.

// The macros refer to the core as `::dovetail`.
extern crate dovetail_core as dovetail;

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
pub use editor::{Composing, RichEditor, Toggle};
pub use format::{FormattingToolbar, define_format_commands};
pub use html::{from_html, to_html};
pub use markdown::{from_markdown, to_markdown};
pub use model::{
  Block, Paragraph, ParagraphFormat, RichDocument, Run, RunStyle, State, Styles,
};
pub use native::{ReadError, from_native, to_native};
pub use rtf::{from_rtf, to_rtf};
pub use show::{Look, bullet, show};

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
