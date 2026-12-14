//! The rich text editor and view (M26, D0031): a document shown as one
//! text box that wraps, with its caret, selection, keys, input methods and
//! links.

use dovetail::{
  AccessAction, Align, Border, Callback, CursorHandler, CursorIcon,
  CursorQuery, Edges, Element, ElementKind, ImeEvent, KeyCode, KeyEvent,
  KeyHandler, Length, NamedKey, PointerEvent, PointerHandler, PointerKind,
  Role, Style, TextCursor, View, open_url, use_state,
};
use dovetail_macros::component;
use dovetail_text::{Direction, Extend, Step};
use dovetail_theme::TextFieldLook;
use dovetail_theme::theme;

use crate::editor::{
  Composing, RichEditor, StyleToggle, word_after, word_before,
};
use crate::model::{RichDocument, RunStyle};
use crate::show::{Look, show};

/// Follows a link, through the control's handler.
fn follow(
  url: &str,
  on_link: &Callback<String>,
) {
  on_link.call(url.to_owned());
}

/// The keys of an editor or a view. True when used.
fn key(
  editor: RichEditor,
  event: &KeyEvent,
  read_only: bool,
  on_link: &Callback<String>,
) -> bool {
  let m = event.modifiers;
  let command = m.command();
  // Moving by word: Alt on macOS, Ctrl elsewhere.
  let step = Step::word_if(if cfg!(target_os = "macos") {
    m.alt
  } else {
    m.control
  });
  let extend = Extend::with_shift(m.shift);
  match &event.key {
    KeyCode::Named(NamedKey::ArrowLeft) => {
      editor.move_by(Direction::Backward, step, extend)
    },
    KeyCode::Named(NamedKey::ArrowRight) => {
      editor.move_by(Direction::Forward, step, extend)
    },
    // With the shortcut modifier, Home and End go to the ends of the
    // document; alone, the window moves by lines.
    KeyCode::Named(NamedKey::Home) if command => {
      let (anchor, _) = editor.selection();
      editor.set_selection(if m.shift { anchor } else { 0 }, 0);
    },
    KeyCode::Named(NamedKey::End) if command => {
      let end = editor.with_document(RichDocument::len);
      let (anchor, _) = editor.selection();
      editor.set_selection(if m.shift { anchor } else { end }, end);
    },
    KeyCode::Named(NamedKey::Enter) => {
      if read_only || command {
        // Enter follows the link the caret is in.
        match editor.link_at() {
          Some((url, _)) => follow(&url, on_link),
          None => return false,
        }
      } else {
        editor.new_paragraph();
      }
    },
    KeyCode::Named(NamedKey::Tab) => {
      if read_only {
        return next_link(editor, m.shift);
      }
      return editor.indent(m.shift);
    },
    KeyCode::Named(NamedKey::Backspace) if !read_only => editor.backspace(step),
    KeyCode::Named(NamedKey::Delete) if !read_only => {
      editor.delete_forward(step)
    },
    KeyCode::Character(c) if command => match c.to_lowercase().as_str() {
      "a" => editor.select_all(),
      "c" => {
        editor.copy();
      },
      "x" if !read_only => {
        editor.cut();
      },
      "v" if !read_only && m.shift => {
        editor.paste_plain();
      },
      "v" if !read_only => {
        editor.paste();
      },
      "z" if !read_only && m.shift => {
        editor.redo();
      },
      "z" if !read_only => {
        editor.undo();
      },
      "y" if !read_only => {
        editor.redo();
      },
      "b" if !read_only => editor.toggle(StyleToggle::Bold),
      "i" if !read_only => editor.toggle(StyleToggle::Italic),
      "u" if !read_only => editor.toggle(StyleToggle::Underline),
      _ => return false,
    },
    _ if read_only => return false,
    _ => match &event.text {
      Some(text) if !text.is_empty() && !command && !m.control => {
        editor.insert_text(text);
      },
      // A key that types, with no text while an input method composes,
      // is still the editor's (D0030).
      _ if matches!(event.key, KeyCode::Character(_))
        && !command
        && !m.alt
        && !m.control => {},
      _ => return false,
    },
  }
  true
}

/// Selects the next link after the selection, or with `back` the one
/// before. False when there is none, so Tab moves focus on.
fn next_link(
  editor: RichEditor,
  back: bool,
) -> bool {
  let range = editor.selected();
  let links: Vec<std::ops::Range<usize>> = editor.with_document(|d| {
    let mut out = Vec::new();
    let mut at = 0;
    for p in d.paragraphs() {
      let mut last: Option<(std::rc::Rc<str>, usize)> = None;
      for run in &p.runs {
        let end = at + run.text.len();
        match (&run.style.link, &mut last) {
          (Some(l), Some((prev, _))) if l == prev => {},
          (Some(l), _) => {
            if let Some((_, s)) = last.take() {
              out.push(s..at);
            }
            last = Some((l.clone(), at));
          },
          (None, _) => {
            if let Some((_, s)) = last.take() {
              out.push(s..at);
            }
          },
        }
        at = end;
      }
      if let Some((_, s)) = last.take() {
        out.push(s..at);
      }
      at += 1;
    }
    out
  });
  let found = if back {
    links
      .iter()
      .rev()
      .find(|l| l.end <= range.start && *l != &range)
  } else {
    links
      .iter()
      .find(|l| l.start >= range.end && *l != &range)
      .or_else(|| {
        links
          .iter()
          .find(|l| l.start > range.start && range.is_empty())
      })
  };
  match found {
    Some(l) => {
      editor.set_selection(l.start, l.end);
      true
    },
    None => false,
  }
}

/// The pointer in an editor or view: a press places the caret, a drag
/// selects, two clicks select a word and three a paragraph. A link is
/// followed by a click in a view, and by a click with the shortcut
/// modifier in an editor.
fn pointer(
  editor: RichEditor,
  event: &PointerEvent,
  read_only: bool,
  on_link: &Callback<String>,
) {
  let Some(at) = event.text_at else {
    return;
  };
  let (anchor, _) = editor.selection();
  match (event.kind, event.clicks) {
    (PointerKind::Down, 1) => {
      editor.set_selection(if event.modifiers.shift { anchor } else { at }, at);
    },
    (PointerKind::Down, 2) => {
      let text = editor.with_document(RichDocument::text);
      let start = word_before(&text, (at + 1).min(text.len()).max(at));
      let end = word_after(&text, at);
      editor.set_selection(start.min(at), end.max(at));
    },
    (PointerKind::Down, _) => {
      let (p, _) = editor.with_document(|d| d.locate(at));
      let (start, end) = editor.with_document(|d| {
        let s = d.paragraph_start(p);
        (s, s + d.paragraphs()[p].len())
      });
      editor.set_selection(start, end);
    },
    (PointerKind::Move, 1) => editor.set_selection(anchor, at),
    (PointerKind::Up, 1) => {
      let follows = read_only || event.modifiers.command();
      if follows
        && editor.selected().is_empty()
        && let Some(url) = link_at(editor, at)
      {
        follow(&url, on_link);
      }
    },
    _ => {},
  }
}

/// The link at byte `at`, where the pointer is: the one a press there
/// puts the caret into.
fn link_at(
  editor: RichEditor,
  at: usize,
) -> Option<String> {
  editor.with_document(|d| {
    let style: RunStyle = d.style_at((at + 1).min(d.len()));
    let before = d.style_at(at);
    style.link.or(before.link).map(|l| l.to_string())
  })
}

/// The pointer's shape (M32): the hand over a link a click would follow,
/// which in an editor is only while the shortcut modifier is held. The
/// I-beam elsewhere comes from the element's own cursor.
fn pointer_shape(
  editor: RichEditor,
  query: &CursorQuery,
  read_only: bool,
) -> Option<CursorIcon> {
  let follows = read_only || query.modifiers.command();
  let at = query.text_at.filter(|_| follows)?;
  link_at(editor, at).map(|_| CursorIcon::Pointer)
}

/// The text box both controls show.
#[allow(clippy::too_many_arguments)]
fn text_box(
  editor: RichEditor,
  label: String,
  height: Option<f32>,
  read_only: bool,
  focused: dovetail::Signal<bool>,
  on_link: Callback<String>,
  autofocus: bool,
  border: bool,
) -> View {
  let t = theme();
  let look = Look::from_theme(&t);
  // Undo steps are named in the locale the editor is shown in.
  editor.name_steps_in(dovetail_locale::locale());
  let (anchor, caret) = editor.selection();
  // While an input method composes, its text is shown at the caret.
  let composing = editor.composing();
  let (text, rich, cursor) = match &composing {
    Some(c) => {
      let mut doc = editor.document();
      let at = caret.min(anchor);
      let style = editor.typing_style();
      let end = doc.insert(at, &c.text.replace('\n', " "), &style);
      let (text, rich) = show(&doc, &look);
      let caret = c.cursor.map_or(end, |(_, b)| at + b);
      (
        text,
        rich,
        TextCursor {
          caret,
          anchor: caret,
          show_caret: focused.get(),
          composing: Some((at, end)),
        },
      )
    },
    None => {
      let (text, rich) = editor.with_document(|d| show(d, &look));
      (
        text,
        rich,
        TextCursor {
          caret,
          anchor,
          // A view shows its caret only while it has focus.
          show_caret: focused.get() && !(read_only && caret != anchor),
          composing: None,
        },
      )
    },
  };
  let keys = {
    let on_link = on_link.clone();
    KeyHandler::new(move |event| key(editor, event, read_only, &on_link))
  };
  let pointer = {
    let on_link = on_link.clone();
    PointerHandler::new(move |event| {
      pointer(editor, event, read_only, &on_link)
    })
  };
  let access = Callback::new(move |action: AccessAction| match action {
    AccessAction::SetSelection { anchor, caret } => {
      editor.set_selection(anchor, caret)
    },
    AccessAction::ReplaceSelection(text) if !read_only => {
      editor.insert_text(&text)
    },
    AccessAction::SetValue(text) if !read_only => {
      editor.set_document(RichDocument::plain(&text))
    },
    _ => {},
  });
  let ime = Callback::new(move |event: ImeEvent| match event {
    ImeEvent::Preedit { text, cursor } => {
      editor.set_composing(Some(Composing { text, cursor }));
    },
    ImeEvent::Commit(text) => {
      editor.set_composing(None);
      editor.insert_text(&text);
    },
    // Input-method events added later are not used here yet.
    _ => {},
  });
  let TextFieldLook {
    background,
    border: edge,
    focused_border: focused_edge,
    radius,
  } = t.text_field_look();
  let mut e = Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fill,
      height: height.map_or(Length::Fit, Length::Fixed),
      padding: Edges::xy(10.0, 8.0),
      align: Align::Stretch,
      background: if border {
        background
      } else {
        dovetail::Color::TRANSPARENT
      },
      border: Border {
        width: if border { 1.0 } else { 0.0 },
        color: if focused.get() && !read_only {
          focused_edge
        } else {
          edge
        },
      },
      radius: radius.into(),
      clip: height.is_some(),
      scroll: height.is_some(),
      font_size: Some(look.size),
      text_color: Some(t.colors.on_surface),
      wrap: Some(true),
      ..Style::default()
    })
    .role(Role::MultilineTextInput)
    .label(label)
    .read_only(read_only)
    .focusable(true)
    .autofocus(autofocus)
    .line_keys(true)
    .takes_tab(true)
    .text_cursor(cursor)
    .focus_target(editor.focus_target())
    .rich_text(rich)
    .on_key(keys)
    .on_pointer(pointer)
    .cursor(CursorIcon::Text)
    .cursor_at(CursorHandler::new(move |query| {
      pointer_shape(editor, query, read_only)
    }))
    .on_access(access)
    .on_focus(Callback::new(move |on: bool| focused.set(on)))
    .children([View::text(text)]);
  if !read_only {
    e = e.on_ime(ime);
  }
  e.into()
}

/// A rich text editor (M26): a document of styled paragraphs, typed into
/// and changed with the keyboard, the pointer and an input method.
///
/// Its state is a [`RichEditor`], which the formatting toolbar and the
/// formatting commands change too. Mod+B, Mod+I and Mod+U turn styles on
/// and off; Enter starts a paragraph or a list item; Tab and Shift+Tab
/// nest list items (outside a list, Tab moves focus on); Mod+Z and Mod+Y
/// undo and redo; Mod+C, Mod+X and Mod+V copy, cut and paste with styles,
/// and Mod+Shift+V pastes plain text. A click with the shortcut modifier,
/// or Mod+Enter, follows a link: `on_link` is given it. By default a web
/// address opens in the browser.
///
/// With a `height`, it scrolls; without, it grows with its text.
#[component]
pub fn RichTextEditor(
  editor: RichEditor,
  #[prop(into, default = "")] label: String,
  #[prop(default)] height: Option<f32>,
  // By default a web address opens in the user's browser.
  #[prop(default = Callback::new(|url: String| {
    open_url(&url);
  }))]
  on_link: Callback<String>,
  #[prop(default)] autofocus: bool,
) -> View {
  let focused = use_state(|| false);
  text_box(
    editor, label, height, false, focused, on_link, autofocus, true,
  )
}

/// Rich text shown read-only (M26), as release notes are: it wraps, can
/// be selected and copied, and its links followed with a click, or with
/// Tab to reach them and Enter to follow. `on_link` is given a followed
/// link; by default a web address opens in the browser.
///
/// This shows release notes read from Markdown, in a window with no
/// screen:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::Role;
/// use dovetail_macros::ui;
/// use dovetail_richtext::{RichDocument, RichTextView};
/// use dovetail_testing::{TestUi, role};
///
/// let notes =
///   RichDocument::from_markdown("# Version 2\n\nFaster **saving**.");
/// let ui = TestUi::new(ui! {
///   RichTextView { document: notes, label: "Release notes" }
/// });
///
/// let view = ui.find(role(Role::MultilineTextInput).label("Release notes"));
/// assert_eq!(view.value(), Some("Version 2\nFaster saving."));
/// ```
#[component]
pub fn RichTextView(
  document: RichDocument,
  #[prop(into, default = "")] label: String,
  #[prop(default)] height: Option<f32>,
  // By default a web address opens in the user's browser.
  #[prop(default = Callback::new(|url: String| {
    open_url(&url);
  }))]
  on_link: Callback<String>,
) -> View {
  let focused = use_state(|| false);
  let editor = use_state({
    let doc = document.clone();
    move || RichEditor::new(doc)
  })
  .get();
  if editor.with_document(|d| *d != document) {
    editor.load(document);
  }
  text_box(editor, label, height, true, focused, on_link, false, false)
}
