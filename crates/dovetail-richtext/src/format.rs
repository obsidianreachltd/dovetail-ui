//! Formatting commands and the formatting toolbar (M26).

use dovetail::{
  Align, Border, Callback, CheckState, Edges, Element, ElementKind, KeyHandler,
  Layer, NamedKey, Role, Style, TextAlign, View, use_state,
};
use dovetail_commands::{CommandButton, CommandGroup, Commands, Toolbar};
use dovetail_controls::{Button, ColourButton, TextField};
use dovetail_image::icons;
use dovetail_macros::{component, ui};
use dovetail_theme::DialogLook;
use dovetail_theme::theme;

use crate::editor::{RichEditor, StyleToggle};
use crate::model::Block;

/// The styles that are on or off, their commands, names, shortcuts and
/// icons.
const TOGGLES: [(&str, &str, Option<&str>, StyleToggle); 4] = [
  ("format.bold", "Bold", Some("Mod+B"), StyleToggle::Bold),
  (
    "format.italic",
    "Italic",
    Some("Mod+I"),
    StyleToggle::Italic,
  ),
  (
    "format.underline",
    "Underline",
    Some("Mod+U"),
    StyleToggle::Underline,
  ),
  (
    "format.strikethrough",
    "Strikethrough",
    None,
    StyleToggle::Strikethrough,
  ),
];

/// The paragraph styles, as choices of one group.
const BLOCKS: [(&str, &str, Block); 4] = [
  ("format.body", "Body text", Block::Body),
  ("format.heading1", "Heading 1", Block::Heading(1)),
  ("format.heading2", "Heading 2", Block::Heading(2)),
  ("format.heading3", "Heading 3", Block::Heading(3)),
];

/// The alignments, as choices of one group.
const ALIGNS: [(&str, &str, TextAlign); 3] = [
  ("format.align_left", "Align left", TextAlign::Start),
  ("format.align_centre", "Centre", TextAlign::Centre),
  ("format.align_right", "Align right", TextAlign::Right),
];

fn toggle_icon(t: StyleToggle) -> dovetail_image::Icon {
  match t {
    StyleToggle::Bold => icons::bold(),
    StyleToggle::Italic => icons::italic(),
    StyleToggle::Underline => icons::underline(),
    StyleToggle::Strikethrough => icons::strikethrough(),
  }
}

/// Defines the formatting commands for `editor` (M26): bold, italic,
/// underline and strikethrough, which are on or off (and mixed) for the
/// selection; body text and headings, as one group; lists with bullets
/// and numbers; alignment, as one group; indenting list items; and
/// clearing formatting. Every one sends focus back to the editor.
pub fn define_format_commands(
  commands: Commands,
  editor: RichEditor,
) -> Commands {
  let back = move || editor.focus_target().focus();
  let mut c = commands;
  for (id, name, key, toggle) in TOGGLES {
    let get = move |s: &crate::model::Styles| match toggle {
      StyleToggle::Bold => s.bold,
      StyleToggle::Italic => s.italic,
      StyleToggle::Underline => s.underline,
      StyleToggle::Strikethrough => s.strikethrough,
    };
    c = c
      .define_toggle(id, name, key, move |_| {
        editor.toggle(toggle);
        back();
      })
      .on_when(id, move || get(&editor.styles()) == CheckState::On)
      .mixed_when(id, move || get(&editor.styles()) == CheckState::Mixed)
      .with_icon(id, toggle_icon(toggle));
  }
  for (id, name, block) in BLOCKS {
    c = c
      .define_choice(id, "format.block", name, None, move || {
        if editor.styles().block != Some(block) {
          editor.toggle_block(block);
        }
        back();
      })
      .on_when(id, move || editor.styles().block == Some(block));
  }
  for (id, name, numbered, icon) in [
    (
      "format.bullets",
      "Bulleted list",
      false,
      icons::list_bullet(),
    ),
    (
      "format.numbers",
      "Numbered list",
      true,
      icons::list_number(),
    ),
  ] {
    c = c
      .define_toggle(id, name, None, move |_| {
        let depth = editor
          .styles()
          .block
          .and_then(|b| b.depth())
          .unwrap_or(0);
        editor.toggle_block(if numbered {
          Block::Numbered(depth)
        } else {
          Block::Bullet(depth)
        });
        back();
      })
      .on_when(id, move || {
        matches!(
          (editor.styles().block, numbered),
          (Some(Block::Numbered(_)), true) | (Some(Block::Bullet(_)), false)
        )
      })
      .with_icon(id, icon);
  }
  for ((id, name, align), icon) in ALIGNS.into_iter().zip([
    icons::align_left(),
    icons::align_centre(),
    icons::align_right(),
  ]) {
    c = c
      .define_choice(id, "format.align", name, None, move || {
        editor.set_align(align);
        back();
      })
      .on_when(id, move || {
        // Left is shown as the start.
        let now = editor.styles().align.map(|a| {
          if a == TextAlign::Left {
            TextAlign::Start
          } else {
            a
          }
        });
        now == Some(align)
      })
      .with_icon(id, icon);
  }
  c.define("format.indent", "Indent list item", None, move || {
    editor.indent(false);
    back();
  })
  .define("format.outdent", "Outdent list item", None, move || {
    editor.indent(true);
    back();
  })
  .define("format.clear", "Clear formatting", None, move || {
    editor.clear_formatting();
    back();
  })
}

/// A formatting toolbar for `editor` (M26), from the commands
/// [`define_format_commands`] made: bold, italic, underline and
/// strikethrough, paragraph styles, lists, alignment, the text colour, and
/// a link. It follows the selection, shows a style that is on for part of
/// it as half pressed, and puts what does not fit behind a More button.
#[component]
pub fn FormattingToolbar(
  commands: Commands,
  editor: RichEditor,
) -> View {
  let t = theme();
  let link_open = use_state(|| false);
  let link_text = use_state(String::new);
  // The link command opens the box for the address.
  use_state(move || {
    commands
      .define("format.link", "Link", Some("Mod+K"), move || {
        link_text.set(
          editor
            .link_at()
            .map(|(url, _)| url.to_string())
            .unwrap_or_default(),
        );
        link_open.set(true);
      })
      .with_icon("format.link", icons::link());
  });
  let ids = |list: &[&str]| {
    list
      .iter()
      .map(|s| s.to_string())
      .collect::<Vec<_>>()
  };
  let styles = editor.styles();
  let colour = styles.color.unwrap_or(t.colors.on_surface);
  let mut link: Vec<View> = vec![ui! {
    CommandButton { commands: commands, id: "format.link", icon_only: true }
  }];
  if link_open.get() {
    let apply = move |url: Option<String>| {
      editor.set_link(url.as_deref().filter(|u| !u.trim().is_empty()));
      link_open.set(false);
      editor.focus_target().focus();
    };
    let DialogLook { background, radius, .. } = t.dialog_look();
    link.push(
      Element::new(ElementKind::Box)
        .style(Style {
          layer: Some(Layer::Fill),
          ..Style::default()
        })
        .on_press(Callback::new(move |()| link_open.set(false)))
        .into(),
    );
    link.push(
      Element::new(ElementKind::Row)
        .style(Style {
          layer: Some(Layer::Below),
          padding: Edges::all(t.spacing.of(2.0)),
          gap: t.spacing.of(1.5),
          align: Align::Center,
          background,
          radius,
          border: Border { width: 1.0, color: t.colors.outline_variant },
          ..Style::default()
        })
        .role(Role::Group)
        .label("Link")
        .on_press(Callback::new(|()| {}))
        .on_key(KeyHandler::new(move |e| {
          if e.is(NamedKey::Enter) {
            apply(Some(link_text.get()));
            true
          } else if e.is(NamedKey::Escape) {
            link_open.set(false);
            editor.focus_target().focus();
            true
          } else {
            false
          }
        }))
        .children([
          ui! {
            TextField {
              value: link_text.get(),
              label: "Link address",
              width: 260.0,
              autofocus: true,
              on_change: move |v| link_text.set(v),
            }
          },
          ui! { Button { text: "Apply", on_click: move |_| apply(Some(link_text.get())) } },
          ui! { Button { text: "Remove", on_click: move |_| apply(None) } },
        ])
        .into(),
    );
  }
  let link: View = Element::new(ElementKind::Box)
    .children(link)
    .into();
  ui! {
    Toolbar {
      overflow: true,
      CommandGroup {
        commands: commands,
        ids: ids(&["format.bold", "format.italic", "format.underline", "format.strikethrough"]),
        icon_only: true,
        label: "Text style",
      }
      CommandGroup {
        commands: commands,
        ids: ids(&["format.body", "format.heading1", "format.heading2", "format.heading3"]),
        label: "Paragraph style",
      }
      CommandGroup {
        commands: commands,
        ids: ids(&["format.bullets", "format.numbers"]),
        icon_only: true,
        label: "Lists",
      }
      CommandGroup {
        commands: commands,
        ids: ids(&["format.align_left", "format.align_centre", "format.align_right"]),
        icon_only: true,
        label: "Alignment",
      }
      ColourButton {
        value: colour,
        label: "Text colour",
        alpha: false,
        swatches: vec![t.colors.on_surface, t.colors.primary, t.colors.error],
        on_change: move |c| editor.set_color(Some(c)),
      }
      { link }
    }
  }
}
