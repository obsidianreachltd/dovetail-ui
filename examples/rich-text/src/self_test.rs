//! The self-test, in a real window (M20, `TestWindows`). Input goes
//! through the window's own test functions, so no key presses reach the
//! system, and the clipboard stays inside the test. It checks:
//!
//! - the release notes show, wrapped, with Arabic laid out right to left;
//! - typing in the editor with Mod+B, and making a heading and a numbered
//!   list from the toolbar, which the Markdown follows;
//! - the toolbar following the selection, mixed included;
//! - undo;
//! - copying from the view and pasting into the editor, styles kept;
//! - following a link with Tab and Enter;
//! - the pointer's shape: an I-beam over text, and a hand over links in
//!   the view, and in the editor only with Ctrl or Command held (M32);
//! - the dark theme's colours on the editor.

use std::process::ExitCode;

use dovetail::layout::Content;
use dovetail::prelude::*;
use dovetail::richtext::{Block, RichDocument};
use dovetail::theme::ThemeData;
use dovetail::{CursorIcon, KeyEvent, Modifiers, NamedKey, PointerKind, Role};
use dovetail_testing::windows::TestWindows;
use dovetail_testing::{role, text};

use crate::{STATE, State};

fn state() -> State {
  STATE.get().expect("the app is built")
}

fn markdown() -> String {
  state()
    .editor
    .with_document(RichDocument::to_markdown)
}

/// Waits until `check` is true, then says it passed.
fn expect(
  t: &mut TestWindows,
  says: &str,
  mut check: impl FnMut(&mut TestWindows) -> bool,
) {
  t.wait_until(says, |t| check(t));
  println!("PASS  {says}");
}

/// The pointer's shapes seen as it sweeps across the text box `label`
/// with `modifiers` held, every 8 pixels, then leaves the window.
fn shapes_over(
  t: &mut TestWindows,
  label: &'static str,
  modifiers: Modifiers,
) -> Vec<CursorIcon> {
  t.with(move |cx| {
    let id = cx.windows()[0];
    let Some(rect) = cx
      .ui_boxes(id)
      .iter()
      .find_map(|b| match &b.content {
        Content::Element(e)
          if e.role == Role::MultilineTextInput
            && e.label.as_deref() == Some(label) =>
        {
          Some(b.rect)
        },
        _ => None,
      })
    else {
      return Vec::new();
    };
    let mut seen = Vec::new();
    let mut y = rect.y + 4.0;
    while y < rect.y + rect.height - 4.0 {
      let mut x = rect.x + 4.0;
      while x < rect.x + rect.width - 4.0 {
        cx.pointer(id, PointerKind::Move, x, y, modifiers);
        if let Some(shape) = cx.ui_session(id).and_then(|s| s.cursor_icon())
          && !seen.contains(&shape)
        {
          seen.push(shape);
        }
        x += 8.0;
      }
      y += 8.0;
    }
    cx.pointer_leave(id);
    seen
  })
}

fn with(
  modifiers: Modifiers,
  key: NamedKey,
) -> KeyEvent {
  KeyEvent::named(key).with(modifiers)
}

fn steps(t: &mut TestWindows) {
  let w = t.open(
    "Rich text self-test",
    (1000.0, 720.0),
    ui! { crate::App {} },
  );
  expect(t, "the release notes show in a view that wraps", |t| {
    t.try_find(w, role(Role::MultilineTextInput).label("Release notes"))
      .is_ok_and(|v| v.node().read_only && v.rect().height > 200.0)
  });
  expect(t, "Arabic in the notes is laid out right to left", |t| {
    t.with(|cx| {
      let id = cx.windows()[0];
      cx.ui_boxes(id).iter().any(|b| {
        matches!(&b.content, Content::Text { text, .. } if text.starts_with("Dovetail 0.2"))
          && b.lines.as_ref().is_some_and(|l| {
            l.lines.iter().flat_map(|line| &line.pieces).any(|p| p.rtl)
          })
      })
    })
  });

  // Typing, with Mod+B.
  t.click(w, role(Role::MultilineTextInput).label("Editor"));
  t.press(w, with(Modifiers::COMMAND, NamedKey::End));
  t.key(w, NamedKey::Enter);
  t.type_text(w, "Some ");
  t.shortcut(w, 'b');
  t.type_text(w, "bold");
  t.shortcut(w, 'b');
  t.type_text(w, " text");
  expect(
    t,
    "typed text with Mod+B is bold, and the Markdown follows",
    |t| {
      markdown().contains("Some **bold** text")
        && t
          .try_find(w, role(Role::MultilineTextInput).label("Markdown"))
          .is_ok_and(|f| f.value().is_some_and(|v| v.contains("**bold**")))
    },
  );

  // A heading from the toolbar, on the first paragraph.
  t.press(w, with(Modifiers::COMMAND, NamedKey::Home));
  // Where the system's fonts are wider, the headings are behind the
  // toolbar's More button too.
  if !t.has(w, role(Role::RadioButton).label("Heading 1")) {
    t.click(w, role(Role::Button).label("More tools"));
  }
  t.click(w, role(Role::RadioButton).label("Heading 1"));
  expect(t, "the toolbar makes the first paragraph a heading", |_| {
    markdown().starts_with("# Write here.")
  });

  // The toolbar follows the selection: "Some bold" is partly bold.
  let editor = state().editor;
  let start = editor.with_document(|d| d.paragraph_start(1));
  t.with(move |_| editor.set_selection(start, start + 9));
  expect(t, "Bold shows as mixed for a selection partly bold", |t| {
    t.try_find(w, role(Role::Button).label("Bold"))
      // Mixed: toggled, but neither on nor off.
      .is_ok_and(|b| b.node().toggled.is_some() && b.is_on().is_none())
  });

  // A numbered list from the toolbar, then undo.
  // At this width the lists are behind the toolbar's More button.
  if !t.has(w, role(Role::Button).label("Numbered list")) {
    t.click(w, role(Role::Button).label("More tools"));
  }
  t.click(w, role(Role::Button).label("Numbered list"));
  expect(t, "the toolbar makes a numbered list", |_| {
    markdown().contains("1. Some **bold** text")
  });
  // The command sent focus back to the editor.
  expect(t, "focus is back in the editor", |t| {
    t.focused(w)
      .is_some_and(|f| f.label() == Some("Editor"))
  });
  t.shortcut(w, 'z');
  expect(t, "undo takes the list away", |_| {
    state()
      .editor
      .with_document(|d| d.paragraphs()[1].format.block == Block::Body)
  });

  // Copy from the view, paste into the editor: the heading comes too.
  t.click(w, role(Role::MultilineTextInput).label("Release notes"));
  t.shortcut(w, 'a');
  t.shortcut(w, 'c');
  t.click(w, role(Role::MultilineTextInput).label("Editor"));
  t.press(w, with(Modifiers::COMMAND, NamedKey::End));
  t.key(w, NamedKey::Enter);
  t.shortcut(w, 'v');
  expect(
    t,
    "the notes pasted into the editor keep their styles",
    |_| {
      let md = markdown();
      md.contains("# Dovetail 0.2")
        && md.contains("**rich text**")
        && md.contains("~~strikethrough~~")
    },
  );

  // The pointer's shapes. The pasted notes put links in the editor too:
  // the caret goes to the first, so it scrolls into sight.
  let editor = state().editor;
  t.with(move |_| {
    let link = editor.with_document(|d| {
      let mut at = 0;
      for p in d.paragraphs() {
        for run in &p.runs {
          if run.style.link.is_some() {
            return Some(at);
          }
          at += run.text.len();
        }
        at += 1;
      }
      None
    });
    let at = link.expect("a link in the editor");
    editor.set_selection(at, at);
  });
  expect(
    t,
    "the view shows an I-beam over text and a hand over links",
    |t| {
      let seen = shapes_over(t, "Release notes", Modifiers::default());
      seen.contains(&CursorIcon::Text) && seen.contains(&CursorIcon::Pointer)
    },
  );
  expect(
    t,
    "the editor shows a hand over links only with the modifier",
    |t| {
      let plain = shapes_over(t, "Editor", Modifiers::default());
      let held = shapes_over(t, "Editor", Modifiers::COMMAND);
      plain.contains(&CursorIcon::Text)
        && !plain.contains(&CursorIcon::Pointer)
        && held.contains(&CursorIcon::Pointer)
    },
  );

  // A link in the view, with Tab and Enter.
  t.click(w, role(Role::MultilineTextInput).label("Release notes"));
  t.press(w, with(Modifiers::COMMAND, NamedKey::Home));
  t.key(w, NamedKey::Tab);
  t.key(w, NamedKey::Enter);
  expect(t, "Tab reaches the first link and Enter follows it", |_| {
    state().links.get() == ["https://example.com/dovetail"]
  });

  // The dark theme.
  t.click(w, role(Role::Button).label("Dark"));
  let ink = ThemeData::dark().colors.on_surface;
  expect(t, "the editor takes the dark theme's colours", |t| {
    t.with(move |cx| {
      let id = cx.windows()[0];
      cx.ui_boxes(id).iter().any(|b| match &b.content {
        Content::Element(e) => {
          e.role == Role::MultilineTextInput
            && e.label.as_deref() == Some("Editor")
            && e.style.text_color == Some(ink)
        },
        _ => false,
      })
    })
  });
  assert!(t.has(w, text("Markdown")));
  t.close_all();
}

pub fn run() -> ExitCode {
  let mut t = TestWindows::new();
  // A failed check panics with what it waited for, and the program fails.
  steps(&mut t);
  println!("PASS  rich text works with the pointer and the keyboard");
  ExitCode::SUCCESS
}
