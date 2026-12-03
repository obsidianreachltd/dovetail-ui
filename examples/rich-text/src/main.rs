//! M26 example: rich text.
//!
//! - `cargo run -p example-rich-text` opens it. On the left, release notes
//!   in a read-only view: select and copy them, click a link, or press Tab
//!   to reach the links and Enter to follow one. On the right, an editor
//!   with its formatting toolbar: Mod+B, Mod+I and Mod+U, headings, lists
//!   (Tab and Shift+Tab nest them), alignment, a text colour and links.
//!   Below it, the editor's Markdown, kept up to date; "Read Markdown"
//!   reads what is typed there back into the editor. The buttons at the top
//!   choose the light or dark theme.
//! - `cargo run -p example-rich-text -- --self-test` types, formats, copies
//!   and pastes in a real window, and checks each step.

mod self_test;

use std::cell::Cell;
use std::process::ExitCode;

use dovetail::commands::{CommandScope, Commands};
use dovetail::controls::{Button, Row, TextField};
use dovetail::prelude::*;
use dovetail::richtext::{
  FormattingToolbar, RichDocument, RichEditor, RichTextEditor, RichTextView,
  define_format_commands,
};
use dovetail::theme::{Theme, ThemeData, theme};
use dovetail::{Edges, Element, ElementKind, Length, Role, Style};

/// The release notes the view shows.
pub(crate) const NOTES: &str = "# Dovetail 0.2\n\nThis release brings **rich text**: a view, an editor, and *Markdown* in and out. Text wraps at the places Unicode allows, in either direction, as in العربية والإنجليزية.\n\n## What is new\n\n- Bold, italic, underline and ~~strikethrough~~\n- Headings, lists and links\n  - Copy and paste with other applications\n\nRead more at [the project's site](https://example.com/dovetail) or in [the guide](https://example.com/dovetail/guide).\n";

/// The application's state, for the self-test.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct State {
  pub(crate) editor: RichEditor,
  pub(crate) dark: Signal<bool>,
  pub(crate) links: Signal<Vec<String>>,
}

thread_local! {
  /// The state, for the self-test.
  pub(crate) static STATE: Cell<Option<State>> = const { Cell::new(None) };
}

/// A heading in the theme's title style.
fn heading(text: &str) -> View {
  let t = theme();
  Element::new(ElementKind::Box)
    .style(Style {
      font_size: Some(t.text.title.size),
      font_weight: Some(t.text.title.weight),
      ..Style::default()
    })
    .role(Role::Heading)
    .children([View::text(text.to_owned())])
    .into()
}

#[component]
pub(crate) fn App() -> View {
  let editor = use_state(|| {
    RichEditor::new(RichDocument::from_markdown(
      "Write here. Select text and use the toolbar.\n",
    ))
  })
  .get();
  let commands =
    use_state(move || define_format_commands(Commands::new(), editor)).get();
  let state = State {
    editor,
    dark: use_state(|| false),
    links: use_state(Vec::new),
  };
  STATE.set(Some(state));
  let notes = use_state(|| RichDocument::from_markdown(NOTES)).get();
  // The Markdown follows the editor, unless it is being typed into.
  let markdown_now = editor.with_document(RichDocument::to_markdown);
  let typed = use_state(|| None::<String>);
  let shown_markdown = typed.get().unwrap_or(markdown_now);
  let t = theme();
  let column = |width: f32, children: Vec<View>| -> View {
    Element::new(ElementKind::Column)
      .style(Style {
        width: Length::Fixed(width),
        gap: t.spacing.of(2.0),
        ..Style::default()
      })
      .children(children)
      .into()
  };
  let links = state.links;
  let left = column(
    340.0,
    vec![
      heading("Release notes"),
      ui! {
        RichTextView {
          document: notes,
          label: "Release notes",
          on_link: move |url: String| links.update(|l| l.push(url)),
        }
      },
    ],
  );
  let right = column(
    560.0,
    vec![
      heading("Editor"),
      ui! { FormattingToolbar { commands: commands, editor: editor } },
      ui! {
        RichTextEditor {
          editor: editor,
          label: "Editor",
          height: Some(240.0),
          on_link: move |url: String| links.update(|l| l.push(url)),
        }
      },
      heading("Markdown"),
      ui! {
        TextField {
          value: shown_markdown,
          multiline: true,
          rows: Some(6),
          width: 560.0,
          label: "Markdown",
          on_change: move |v| typed.set(Some(v)),
        }
      },
      ui! {
        Button {
          text: "Read Markdown",
          on_click: move |_| {
            if let Some(md) = typed.get() {
              editor.set_document(RichDocument::from_markdown(&md));
              typed.set(None);
            }
          },
        }
      },
    ],
  );
  let body: View = Element::new(ElementKind::Row)
    .style(Style { gap: 24.0, ..Style::default() })
    .children([left, right])
    .into();
  let dark = state.dark;
  let content: View = Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fill,
      height: Length::Fill,
      padding: Edges::all(20.0),
      gap: 16.0,
      ..Style::default()
    })
    .children([
      ui! {
        Row {
          Button { text: "Light", on_click: move |_| dark.set(false) }
          Button { text: "Dark", on_click: move |_| dark.set(true) }
        }
      },
      body,
    ])
    .into();
  let data = if dark.get() {
    ThemeData::dark()
  } else {
    ThemeData::light()
  };
  ui! {
    Theme {
      data: data,
      CommandScope { commands: commands, { content } }
    }
  }
}

fn main() -> ExitCode {
  if std::env::args().any(|a| a == "--self-test") {
    return self_test::run();
  }
  match dovetail::run("Rich text", ui! { App {} }) {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("rich-text: {e}");
      ExitCode::FAILURE
    },
  }
}
