//! The rich text editor's state (M26): a document, a selection, and the
//! style the next typing takes, with every change made through `History`.

use std::cell::Cell;
use std::rc::Rc;

use dovetail::{
  CheckState, ClipFormat, Color, Signal, TextAlign, clipboard_format,
  create_signal, set_clipboard_formats,
};
use dovetail_commands::History;
use dovetail_locale::Locale;
use dovetail_text::{
  Direction, Extend, Step, next_grapheme, previous_grapheme,
};

use crate::model::{Block, RichDocument, RunStyle, Styles};

/// A style that can be on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StyleToggle {
  /// Bold.
  Bold,
  /// Italic.
  Italic,
  /// Underlined.
  Underline,
  /// Struck through.
  Strikethrough,
}

impl StyleToggle {
  fn get(
    self,
    s: &RunStyle,
  ) -> bool {
    match self {
      StyleToggle::Bold => s.bold,
      StyleToggle::Italic => s.italic,
      StyleToggle::Underline => s.underline,
      StyleToggle::Strikethrough => s.strikethrough,
    }
  }

  fn set(
    self,
    s: &mut RunStyle,
    on: bool,
  ) {
    match self {
      StyleToggle::Bold => s.bold = on,
      StyleToggle::Italic => s.italic = on,
      StyleToggle::Underline => s.underline = on,
      StyleToggle::Strikethrough => s.strikethrough = on,
    }
  }
}

/// The kinds of undo step the editor makes, each named by a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Undo {
  Replace,
  Typing,
  EndList,
  NewParagraph,
  Delete,
  Format,
  Align,
  Indent,
  Link,
  Colour,
  ClearFormatting,
  Cut,
  Paste,
}

impl Undo {
  /// Every kind, for the test that each has a message.
  #[cfg(test)]
  const ALL: [Undo; 13] = [
    Undo::Replace,
    Undo::Typing,
    Undo::EndList,
    Undo::NewParagraph,
    Undo::Delete,
    Undo::Format,
    Undo::Align,
    Undo::Indent,
    Undo::Link,
    Undo::Colour,
    Undo::ClearFormatting,
    Undo::Cut,
    Undo::Paste,
  ];

  /// The message that names the step.
  fn key(self) -> &'static str {
    match self {
      Undo::Replace => "undo-replace",
      Undo::Typing => "undo-typing",
      Undo::EndList => "undo-end-list",
      Undo::NewParagraph => "undo-new-paragraph",
      Undo::Delete => "undo-delete",
      Undo::Format => "undo-format",
      Undo::Align => "undo-align",
      Undo::Indent => "undo-indent",
      Undo::Link => "undo-link",
      Undo::Colour => "undo-colour",
      Undo::ClearFormatting => "undo-clear-formatting",
      Undo::Cut => "undo-cut",
      Undo::Paste => "undo-paste",
    }
  }

  /// The step's name in `locale`.
  fn name(
    self,
    locale: Locale,
  ) -> String {
    crate::MESSAGES.format(locale, self.key(), &[])
  }
}

/// Text an input method is composing, at the caret.
#[derive(Clone, Debug, PartialEq)]
pub struct Composing {
  /// The text.
  pub text: String,
  /// The input method's caret in it, if it shows one.
  pub cursor: Option<(usize, usize)>,
}

/// What is behind the editor's handle.
pub struct EditorState {
  doc: RichDocument,
  anchor: usize,
  caret: usize,
  /// The style the next typing takes, when it was changed with nothing
  /// selected.
  typing: Option<RunStyle>,
  composing: Option<Composing>,
  history: History,
  /// Names the editor's text box, so focus can go back to it.
  id: u64,
  /// The locale undo steps are named in: the one the editor's controls
  /// were last built in. Edits are made in event handlers, where there is
  /// no component to read it from. A cell, so setting it while a control
  /// builds does not build the control again.
  locale: Rc<Cell<Locale>>,
}

impl std::fmt::Debug for EditorState {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    write!(f, "RichEditor({} bytes)", self.doc.len())
  }
}

/// A rich text editor's state: a small handle that can be copied into
/// closures. Make it while a component builds, with `use_state`, and give
/// it to a [`RichTextEditor`](crate::RichTextEditor), the formatting
/// toolbar and the formatting commands.
///
/// This tests an editor, with the toolbar and the commands that change
/// it, in a window with no screen:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Role, View, use_state};
/// use dovetail_commands::{CommandScope, Commands};
/// use dovetail_controls::Column;
/// use dovetail_macros::{component, ui};
/// use dovetail_richtext::{
///   FormattingToolbar, RichDocument, RichEditor, RichTextEditor,
///   define_format_commands,
/// };
/// use dovetail_testing::{TestUi, role};
///
/// #[component]
/// fn Notes() -> View {
///   let editor = use_state(|| RichEditor::new(RichDocument::new())).get();
///   let commands =
///     use_state(move || define_format_commands(Commands::new(), editor))
///       .get();
///   ui! {
///     CommandScope {
///       commands: commands,
///       Column {
///         FormattingToolbar { commands: commands, editor: editor }
///         RichTextEditor { editor: editor, label: "Notes" }
///       }
///     }
///   }
/// }
///
/// let mut ui = TestUi::new(ui! { Notes {} });
/// let notes = role(Role::MultilineTextInput).label("Notes");
/// ui.focus(notes.clone());
/// ui.type_text("Hello");
/// assert_eq!(ui.find(notes).value(), Some("Hello"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RichEditor(Signal<EditorState>);

/// A snapshot for undo: the document and the selection.
type Snapshot = (Rc<RichDocument>, usize, usize);

impl RichEditor {
  /// An editor of `doc`, with a history of its own.
  pub fn new(doc: RichDocument) -> RichEditor {
    RichEditor::with_history(doc, History::new())
  }

  /// An editor of `doc` whose changes go into `history`, as a document's
  /// own history (M11).
  pub fn with_history(
    doc: RichDocument,
    history: History,
  ) -> RichEditor {
    RichEditor(create_signal(EditorState {
      doc,
      anchor: 0,
      caret: 0,
      typing: None,
      composing: None,
      history,
      id: {
        static NEXT: std::sync::atomic::AtomicU64 =
          std::sync::atomic::AtomicU64::new(1);
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
      },
      locale: Rc::new(Cell::new(dovetail_locale::locale())),
    }))
  }

  /// Names later undo steps in `locale`: the editor's controls call it as
  /// they build.
  pub(crate) fn name_steps_in(
    self,
    locale: Locale,
  ) {
    self.0.map(|s| s.locale.set(locale));
  }

  /// Where focus goes to reach the editor's text: a toolbar sends it back
  /// there after a button is pressed.
  pub fn focus_target(self) -> dovetail::FocusTarget {
    dovetail::FocusTarget::named(&format!(
      "dovetail-richtext:{}",
      self.0.map(|s| s.id)
    ))
  }

  /// The document.
  pub fn document(self) -> RichDocument {
    self.0.map(|s| s.doc.clone())
  }

  /// Reads the document without copying it.
  pub fn with_document<R>(
    self,
    read: impl FnOnce(&RichDocument) -> R,
  ) -> R {
    self.0.map(|s| read(&s.doc))
  }

  /// The history changes go into.
  pub fn history(self) -> History {
    self.0.map(|s| s.history)
  }

  /// The selection: where it started and where the caret is, as bytes.
  pub fn selection(self) -> (usize, usize) {
    self.0.map(|s| (s.anchor, s.caret))
  }

  /// The selected bytes, in order.
  pub fn selected(self) -> std::ops::Range<usize> {
    let (a, c) = self.selection();
    a.min(c)..a.max(c)
  }

  /// Text an input method is composing, if any.
  pub fn composing(self) -> Option<Composing> {
    self.0.map(|s| s.composing.clone())
  }

  /// Replaces the document, as an edit that can be undone.
  pub fn set_document(
    self,
    doc: RichDocument,
  ) {
    self.edit(Undo::Replace, None, |d, a, c| {
      *d = doc;
      *a = 0;
      *c = 0;
    });
  }

  /// Replaces the document with no undo step, as a view showing a new
  /// document does.
  pub fn load(
    self,
    doc: RichDocument,
  ) {
    self.0.update(|s| {
      let end = doc.len();
      s.doc = doc;
      s.anchor = s.anchor.min(end);
      s.caret = s.caret.min(end);
      s.typing = None;
    });
  }

  /// Selects from `anchor` to `caret`, kept inside the text and on
  /// character boundaries. Ends the run of typing that undoes as one.
  pub fn set_selection(
    self,
    anchor: usize,
    caret: usize,
  ) {
    self.0.update(|s| {
      let text = s.doc.text();
      let fit = |mut at: usize| {
        at = at.min(text.len());
        while !text.is_char_boundary(at) {
          at -= 1;
        }
        at
      };
      let (a, c) = (fit(anchor), fit(caret));
      if (a, c) != (s.anchor, s.caret) {
        s.typing = None;
      }
      s.anchor = a;
      s.caret = c;
    });
    self.history().seal();
  }

  /// Selects everything.
  pub fn select_all(self) {
    let end = self.with_document(RichDocument::len);
    self.set_selection(0, end);
  }

  fn snapshot(&self) -> Snapshot {
    self
      .0
      .map(|s| (Rc::new(s.doc.clone()), s.anchor, s.caret))
  }

  fn restore(
    self,
    snap: &Snapshot,
  ) {
    let (doc, a, c) = snap;
    self.0.update(|s| {
      s.doc = (**doc).clone();
      s.anchor = *a;
      s.caret = *c;
      s.typing = None;
      s.composing = None;
    });
  }

  /// Makes a change through the history: `change` gets the document, the
  /// anchor and the caret. With a `join` key, it joins the last step made
  /// with the same key, as typing does.
  fn edit(
    self,
    step: Undo,
    join: Option<&str>,
    change: impl FnOnce(&mut RichDocument, &mut usize, &mut usize),
  ) {
    let name = step.name(self.0.map(|s| s.locale.get()));
    let before = self.snapshot();
    let typing = self.0.map(|s| s.typing.clone());
    self.0.update(|s| {
      let (mut a, mut c) = (s.anchor, s.caret);
      change(&mut s.doc, &mut a, &mut c);
      s.anchor = a;
      s.caret = c;
    });
    let after = self.snapshot();
    if after.0 == before.0 && join.is_none() {
      // Nothing changed in the document: only the selection moved.
      return;
    }
    // The typing style lasts while typing goes on.
    let keep_typing = join == Some("typing");
    let (redo, undo) = (after.clone(), before.clone());
    let history = self.history();
    let me = self;
    let redo_fn = move || me.restore(&redo);
    let undo_fn = move || me.restore(&undo);
    match join {
      Some(key) => history.apply_joined(name, key, redo_fn, undo_fn),
      None => history.apply(name, redo_fn, undo_fn),
    }
    if keep_typing {
      self.0.update(|s| s.typing = typing);
    }
  }

  /// The style typing at the caret takes now.
  pub fn typing_style(self) -> RunStyle {
    self.0.map(|s| {
      s.typing.clone().unwrap_or_else(|| {
        let at = s.anchor.min(s.caret);
        s.doc.style_at(at)
      })
    })
  }

  /// Types `text` over the selection, in the typing style. A `\n` starts
  /// a new paragraph.
  pub fn insert_text(
    self,
    text: &str,
  ) {
    if text.is_empty() {
      return;
    }
    let style = self.typing_style();
    let join = if text.contains('\n') || text.chars().count() > 1 {
      None
    } else {
      Some("typing")
    };
    self.edit(Undo::Typing, join, |d, a, c| {
      let (start, end) = ((*a).min(*c), (*a).max(*c));
      d.delete(start..end);
      let at = d.insert(start, text, &style);
      *a = at;
      *c = at;
    });
  }

  /// Starts a new paragraph at the caret, as Enter does. In an empty list
  /// item it ends the list instead; after a heading, the new paragraph is
  /// body text.
  pub fn new_paragraph(self) {
    let (p, empty, block, at_end) = self.0.map(|s| {
      let (p, o) = s.doc.locate(s.caret);
      let para = &s.doc.paragraphs()[p];
      (p, para.is_empty(), para.format.block, o == para.len())
    });
    if empty && block.depth().is_some() && self.selected().is_empty() {
      self.edit(Undo::EndList, None, |d, _, _| {
        d.paragraphs_mut()[p].format.block = Block::Body;
      });
      return;
    }
    let style = self.typing_style();
    self.edit(Undo::NewParagraph, None, |d, a, c| {
      let (start, end) = ((*a).min(*c), (*a).max(*c));
      d.delete(start..end);
      let at = d.insert(start, "\n", &style);
      if matches!(block, Block::Heading(_)) && at_end {
        let (q, _) = d.locate(at);
        d.paragraphs_mut()[q].format.block = Block::Body;
        d.paragraphs_mut()[q].runs[0].style = RunStyle::default();
      }
      *a = at;
      *c = at;
    });
  }

  /// Deletes the selection, or the character (or with `word`, the word)
  /// before the caret, as Backspace does. At the start of a list item it
  /// ends the item's list instead.
  pub fn backspace(
    self,
    step: Step,
  ) {
    let word = step == Step::Word;
    if !self.selected().is_empty() {
      self.delete_selection(Undo::Delete);
      return;
    }
    let (caret, list_start) = self.0.map(|s| {
      let (p, o) = s.doc.locate(s.caret);
      (
        s.caret,
        o == 0
          && s.doc.paragraphs()[p]
            .format
            .block
            .depth()
            .is_some(),
      )
    });
    if list_start {
      self.edit(Undo::EndList, None, |d, _, c| {
        let (p, _) = d.locate(*c);
        d.paragraphs_mut()[p].format.block = Block::Body;
      });
      return;
    }
    if caret == 0 {
      return;
    }
    let text = self.with_document(RichDocument::text);
    let from = if word {
      word_before(&text, caret)
    } else {
      previous_grapheme(&text, caret)
    };
    self.edit(Undo::Delete, Some("deleting"), |d, a, c| {
      d.delete(from..caret);
      *a = from;
      *c = from;
    });
  }

  /// Deletes the selection, or the character (or word) after the caret,
  /// as Delete does.
  pub fn delete_forward(
    self,
    step: Step,
  ) {
    let word = step == Step::Word;
    if !self.selected().is_empty() {
      self.delete_selection(Undo::Delete);
      return;
    }
    let text = self.with_document(RichDocument::text);
    let caret = self.selection().1;
    if caret >= text.len() {
      return;
    }
    let to = if word {
      word_after(&text, caret)
    } else {
      next_grapheme(&text, caret)
    };
    self.edit(Undo::Delete, Some("deleting"), |d, a, c| {
      d.delete(caret..to);
      *a = caret;
      *c = caret;
    });
  }

  fn delete_selection(
    self,
    step: Undo,
  ) {
    let range = self.selected();
    self.edit(step, None, |d, a, c| {
      d.delete(range.clone());
      *a = range.start;
      *c = range.start;
    });
  }

  /// Moves the caret one `step` towards the start or end of the text.
  /// With [`Extend::Select`], the selection grows.
  pub fn move_by(
    self,
    direction: Direction,
    step: Step,
    extend: Extend,
  ) {
    let forward = direction == Direction::Forward;
    let word = step == Step::Word;
    let extend = extend == Extend::Select;
    let (anchor, caret) = self.selection();
    let text = self.with_document(RichDocument::text);
    let range = self.selected();
    let to = if !extend && !range.is_empty() && !word {
      // A selection collapses to its end that way.
      if forward { range.end } else { range.start }
    } else if forward {
      if word {
        word_after(&text, caret)
      } else {
        next_grapheme(&text, caret)
      }
    } else if word {
      word_before(&text, caret)
    } else {
      previous_grapheme(&text, caret)
    };
    self.set_selection(if extend { anchor } else { to }, to);
  }

  /// Turns `toggle` on or off for the selection: on unless it is on for
  /// all of it. With nothing selected, it changes what typing takes.
  pub fn toggle(
    self,
    toggle: StyleToggle,
  ) {
    let range = self.selected();
    if range.is_empty() {
      let mut style = self.typing_style();
      let on = !toggle.get(&style);
      toggle.set(&mut style, on);
      self.0.update(|s| s.typing = Some(style));
      return;
    }
    let on = self.with_document(|d| d.state(range.clone(), |s| toggle.get(s)))
      != CheckState::On;
    self.edit(Undo::Format, None, |d, _, _| {
      d.restyle(range.clone(), |s| toggle.set(s, on));
    });
  }

  /// The styles of the selection, with what typing takes at a caret.
  pub fn styles(self) -> Styles {
    let range = self.selected();
    let mut styles = self.with_document(|d| d.styles(range.clone()));
    if range.is_empty() {
      let t = self.typing_style();
      let state = CheckState::from;
      styles.bold = state(t.bold);
      styles.italic = state(t.italic);
      styles.underline = state(t.underline);
      styles.strikethrough = state(t.strikethrough);
      styles.link = t.link.clone();
      styles.color = t.color;
    }
    styles
  }

  /// Makes every paragraph the selection touches a `block`, or body text
  /// if they all are one already.
  pub fn toggle_block(
    self,
    block: Block,
  ) {
    let range = self.selected();
    let all = self.with_document(|d| {
      d.paragraphs()[d.paragraphs_in(range.clone())]
        .iter()
        .all(|p| p.format.block == block)
    });
    let block = if all { Block::Body } else { block };
    self.edit(Undo::Format, None, |d, _, _| {
      d.reformat(range.clone(), |f| f.block = block);
    });
  }

  /// Lines up every paragraph the selection touches.
  pub fn set_align(
    self,
    align: TextAlign,
  ) {
    let range = self.selected();
    self.edit(Undo::Align, None, |d, _, _| {
      d.reformat(range.clone(), |f| f.align = align);
    });
  }

  /// Nests the list items the selection touches one level deeper, or with
  /// `out`, one level out; an item at the top level goes out of its list.
  /// Returns false when the selection is not in a list, so Tab can move
  /// focus on.
  pub fn indent(
    self,
    out: bool,
  ) -> bool {
    let range = self.selected();
    let in_list = self.with_document(|d| {
      d.paragraphs()[d.paragraphs_in(range.clone())]
        .iter()
        .all(|p| p.format.block.depth().is_some())
    });
    if !in_list {
      return false;
    }
    self.edit(Undo::Indent, None, |d, _, _| {
      d.reformat(range.clone(), |f| {
        f.block = match (f.block, out) {
          (Block::Bullet(0) | Block::Numbered(0), true) => Block::Body,
          (Block::Bullet(n), true) => Block::Bullet(n - 1),
          (Block::Numbered(n), true) => Block::Numbered(n - 1),
          (Block::Bullet(n), false) => Block::Bullet((n + 1).min(8)),
          (Block::Numbered(n), false) => Block::Numbered((n + 1).min(8)),
          (other, _) => other,
        };
      });
    });
    true
  }

  /// The link the caret or selection is in, and the bytes it covers.
  pub fn link_at(self) -> Option<(Rc<str>, std::ops::Range<usize>)> {
    let range = self.selected();
    self.with_document(|d| {
      let (p, o) = d.locate(range.start);
      let start = d.paragraph_start(p);
      let mut at = 0;
      let runs = &d.paragraphs()[p].runs;
      for (i, run) in runs.iter().enumerate() {
        let end = at + run.text.len();
        // At a caret, the run before it; with a selection, the run its
        // start is in.
        let inside = if range.is_empty() {
          (at < o && o <= end) || (o == 0 && at == 0 && end > 0)
        } else {
          at <= o && o < end
        };
        if inside && let Some(link) = &run.style.link {
          // The whole link: the runs with it around this one.
          let mut a = at;
          let mut b = end;
          let mut k = i;
          while k > 0 && runs[k - 1].style.link.as_ref() == Some(link) {
            k -= 1;
            a -= runs[k].text.len();
          }
          let mut k = i;
          while k + 1 < runs.len()
            && runs[k + 1].style.link.as_ref() == Some(link)
          {
            k += 1;
            b += runs[k].text.len();
          }
          return Some((link.clone(), start + a..start + b));
        }
        at = end;
      }
      None
    })
  }

  /// Links the selection to `url`, or with `None` takes the link away.
  /// With nothing selected, it changes the whole link the caret is in.
  pub fn set_link(
    self,
    url: Option<&str>,
  ) {
    let mut range = self.selected();
    if range.is_empty() {
      match self.link_at() {
        Some((_, r)) => range = r,
        None => return,
      }
    }
    let url: Option<Rc<str>> = url.map(Rc::from);
    self.edit(Undo::Link, None, |d, _, _| {
      d.restyle(range.clone(), |s| s.link = url.clone());
    });
  }

  /// Colours the selection, or with `None` gives it the text's own colour.
  pub fn set_color(
    self,
    color: Option<Color>,
  ) {
    let range = self.selected();
    if range.is_empty() {
      let mut style = self.typing_style();
      style.color = color;
      self.0.update(|s| s.typing = Some(style));
      return;
    }
    self.edit(Undo::Colour, None, |d, _, _| {
      d.restyle(range.clone(), |s| s.color = color);
    });
  }

  /// Takes every style off the selection, and makes its paragraphs body
  /// text.
  pub fn clear_formatting(self) {
    let range = self.selected();
    self.edit(Undo::ClearFormatting, None, |d, _, _| {
      d.restyle(range.clone(), |s| *s = RunStyle::default());
      d.reformat(range.clone(), |f| *f = Default::default());
    });
  }

  /// Puts the selection on the clipboard as plain text, HTML and RTF.
  /// Returns false with nothing selected, or when the clipboard could not
  /// be written.
  pub fn copy(self) -> bool {
    let range = self.selected();
    if range.is_empty() {
      return false;
    }
    let piece = self.with_document(|d| d.slice(range));
    set_clipboard_formats(&[
      (ClipFormat::Text, piece.text()),
      (ClipFormat::Html, piece.to_html()),
      (ClipFormat::Rtf, piece.to_rtf()),
    ])
    .is_ok()
  }

  /// Copies the selection and deletes it.
  pub fn cut(self) -> bool {
    if self.copy() {
      self.delete_selection(Undo::Cut);
      true
    } else {
      false
    }
  }

  /// Pastes what is on the clipboard over the selection, keeping its
  /// styles: HTML first, then RTF, then plain text. Returns false when the
  /// clipboard holds none of them.
  pub fn paste(self) -> bool {
    let piece = clipboard_format(ClipFormat::Html)
      .map(|h| RichDocument::from_html(&h))
      .filter(|d| !d.is_empty())
      .or_else(|| {
        clipboard_format(ClipFormat::Rtf)
          .map(|r| RichDocument::from_rtf(&r))
          .filter(|d| !d.is_empty())
      });
    match piece {
      Some(piece) => {
        self.edit(Undo::Paste, None, |d, a, c| {
          let (start, end) = ((*a).min(*c), (*a).max(*c));
          d.delete(start..end);
          let at = d.insert_document(start, &piece, false);
          *a = at;
          *c = at;
        });
        true
      },
      None => self.paste_plain(),
    }
  }

  /// Pastes the clipboard's plain text, in the typing style.
  pub fn paste_plain(self) -> bool {
    match clipboard_format(ClipFormat::Text) {
      Some(text) if !text.is_empty() => {
        let style = self.typing_style();
        self.edit(Undo::Paste, None, |d, a, c| {
          let (start, end) = ((*a).min(*c), (*a).max(*c));
          d.delete(start..end);
          let at = d.insert(start, &text, &style);
          *a = at;
          *c = at;
        });
        true
      },
      _ => false,
    }
  }

  /// Shows `composing` at the caret, as an input method composes: the
  /// selection goes first.
  pub fn set_composing(
    self,
    composing: Option<Composing>,
  ) {
    let starting = composing.is_some() && self.composing().is_none();
    if starting && !self.selected().is_empty() {
      self.delete_selection(Undo::Typing);
    }
    self
      .0
      .update(|s| s.composing = composing.filter(|c| !c.text.is_empty()));
  }

  /// Undoes the last change.
  pub fn undo(self) -> bool {
    self.history().undo()
  }

  /// Does the last undone change again.
  pub fn redo(self) -> bool {
    self.history().redo()
  }
}

/// The start of the word before `at`: spaces first, then the word.
pub(crate) fn word_before(
  text: &str,
  at: usize,
) -> usize {
  let before = &text[..at];
  let trimmed = before.trim_end();
  let start = trimmed
    .char_indices()
    .rev()
    .find(|(_, c)| c.is_whitespace() || is_stop(*c))
    .map_or(0, |(i, c)| i + c.len_utf8());
  if start == trimmed.len() && !trimmed.is_empty() {
    // Stopped at punctuation: take it alone.
    previous_grapheme(text, trimmed.len())
  } else {
    start
  }
}

/// The end of the word after `at`, and the spaces after it.
pub(crate) fn word_after(
  text: &str,
  at: usize,
) -> usize {
  let after = &text[at..];
  let word_end = after
    .char_indices()
    .find(|(_, c)| c.is_whitespace() || is_stop(*c))
    .map_or(after.len(), |(i, _)| i);
  let word_end = if word_end == 0 {
    next_grapheme(text, at) - at
  } else {
    word_end
  };
  let rest = &after[word_end..];
  let spaces = rest.len() - rest.trim_start_matches([' ', '\t']).len();
  at + word_end + spaces
}

/// Punctuation that ends a word.
fn is_stop(c: char) -> bool {
  c.is_ascii_punctuation() || c == '\n'
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn every_undo_step_has_a_message() {
    let german = Locale::parse("de").unwrap();
    for step in Undo::ALL {
      assert_ne!(step.name(Locale::ENGLISH), step.key(), "{step:?}");
      assert_ne!(step.name(german), step.key(), "{step:?}");
    }
    assert_eq!(Undo::Typing.name(Locale::ENGLISH), "Typing");
    assert_eq!(Undo::Typing.name(german), "Eingabe");
  }

  fn editor(text: &str) -> (dovetail::Tree, RichEditor) {
    crate::tests_support::owned({
      let text = text.to_owned();
      move || RichEditor::new(RichDocument::plain(&text))
    })
  }

  #[test]
  fn typing_undoes_as_one_step_and_takes_the_typing_style() {
    let (_tree, e) = editor("");
    e.toggle(StyleToggle::Bold);
    for c in "Hi".chars() {
      e.insert_text(&c.to_string());
    }
    e.toggle(StyleToggle::Bold);
    e.insert_text(" there");
    let d = e.document();
    assert_eq!(d.text(), "Hi there");
    assert!(d.paragraphs()[0].runs[0].style.bold);
    assert_eq!(d.paragraphs()[0].runs[0].text, "Hi");
    assert!(e.undo());
    assert_eq!(
      e.document().text(),
      "Hi",
      "the pasted-like insert is a step"
    );
    assert!(e.undo());
    assert_eq!(e.document().text(), "", "typing undoes as one step");
    assert!(e.redo());
    assert_eq!(e.document().text(), "Hi");
  }

  #[test]
  fn formatting_a_selection_and_reading_its_styles() {
    let (_tree, e) = editor("one two");
    e.set_selection(0, 3);
    e.toggle(StyleToggle::Italic);
    assert_eq!(e.styles().italic, CheckState::On);
    e.set_selection(0, 7);
    assert_eq!(e.styles().italic, CheckState::Mixed);
    e.toggle(StyleToggle::Italic);
    assert_eq!(e.styles().italic, CheckState::On, "mixed turns on");
    e.toggle_block(Block::Heading(1));
    assert_eq!(e.styles().block, Some(Block::Heading(1)));
    e.toggle_block(Block::Heading(1));
    assert_eq!(e.styles().block, Some(Block::Body), "again turns it off");
  }

  #[test]
  fn enter_and_backspace_in_lists() {
    let (_tree, e) = editor("item");
    e.toggle_block(Block::Bullet(0));
    e.set_selection(4, 4);
    e.new_paragraph();
    assert_eq!(e.document().paragraphs()[1].format.block, Block::Bullet(0));
    assert!(e.indent(false));
    assert_eq!(e.document().paragraphs()[1].format.block, Block::Bullet(1));
    // Enter in an empty item ends the list.
    e.new_paragraph();
    assert_eq!(e.document().paragraphs()[1].format.block, Block::Body);
    assert_eq!(e.document().paragraphs().len(), 2);
    e.set_selection(0, 0);
    e.backspace(Step::Character);
    assert_eq!(e.document().paragraphs()[0].format.block, Block::Body);
    assert!(!e.indent(false), "not in a list any more");
  }

  #[test]
  fn deleting_by_characters_and_words() {
    let (_tree, e) = editor("hello big world");
    e.set_selection(15, 15);
    e.backspace(Step::Word);
    assert_eq!(e.document().text(), "hello big ");
    e.backspace(Step::Character);
    assert_eq!(e.document().text(), "hello big");
    e.set_selection(0, 0);
    e.delete_forward(Step::Word);
    assert_eq!(e.document().text(), "big");
    e.move_by(Direction::Forward, Step::Character, Extend::Select);
    assert_eq!(e.selected(), 0..1);
  }

  #[test]
  fn copy_and_paste_keep_styles_through_the_clipboard() {
    dovetail::host::set_clipboard(None);
    let (_tree, e) = editor("plain bold");
    e.set_selection(6, 10);
    e.toggle(StyleToggle::Bold);
    e.set_selection(0, 10);
    assert!(e.copy());
    e.set_selection(10, 10);
    e.insert_text("\n");
    assert!(e.paste());
    let d = e.document();
    assert_eq!(d.text(), "plain bold\nplain bold");
    assert!(
      d.paragraphs()[1].runs[1].style.bold,
      "{:?}",
      d.paragraphs()[1]
    );
    // A plain paste takes the text alone.
    e.set_selection(0, 0);
    assert!(e.paste_plain());
    assert!(!e.document().paragraphs()[0].runs[0].style.bold);
  }

  #[test]
  fn links_are_made_changed_and_taken_away_whole() {
    let (_tree, e) = editor("see the site now");
    e.set_selection(4, 12);
    e.set_link(Some("https://example.com"));
    e.set_selection(6, 6);
    let (url, range) = e.link_at().expect("in the link");
    assert_eq!((&*url, range), ("https://example.com", 4..12));
    e.set_link(None);
    assert!(e.link_at().is_none());
    assert!(
      e.document().paragraphs()[0]
        .runs
        .iter()
        .all(|r| r.style.link.is_none())
    );
  }
}
