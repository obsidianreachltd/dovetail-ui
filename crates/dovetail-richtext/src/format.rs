//! Formatting commands and the formatting toolbar (M26).

use dovetail::{
  Align, Callback, CheckState, Edges, Element, ElementKind, KeyHandler, Layer,
  NamedKey, Role, Style, TextAlign, View, use_state,
};
use dovetail_commands::{CommandButton, CommandGroup, Commands, Toolbar};
use dovetail_controls::{Button, ColourButton, TextField};
use dovetail_image::icons;
use dovetail_locale::tr;
use dovetail_macros::{component, ui};
use dovetail_theme::DialogLook;
use dovetail_theme::theme;

use crate::editor::{RichEditor, StyleToggle};
use crate::model::Block;

/// The styles that are on or off, their commands, shortcuts and icons.
const TOGGLES: [(&str, Option<&str>, StyleToggle); 4] = [
  ("format.bold", Some("Mod+B"), StyleToggle::Bold),
  ("format.italic", Some("Mod+I"), StyleToggle::Italic),
  ("format.underline", Some("Mod+U"), StyleToggle::Underline),
  ("format.strikethrough", None, StyleToggle::Strikethrough),
];

/// The paragraph styles, as choices of one group.
const BLOCKS: [(&str, Block); 4] = [
  ("format.body", Block::Body),
  ("format.heading1", Block::Heading(1)),
  ("format.heading2", Block::Heading(2)),
  ("format.heading3", Block::Heading(3)),
];

/// The alignments, as choices of one group.
const ALIGNS: [(&str, TextAlign); 3] = [
  ("format.align_left", TextAlign::Start),
  ("format.align_centre", TextAlign::Centre),
  ("format.align_right", TextAlign::Right),
];

/// The commands [`define_format_commands`] makes.
const COMMANDS: [&str; 16] = [
  "format.bold",
  "format.italic",
  "format.underline",
  "format.strikethrough",
  "format.body",
  "format.heading1",
  "format.heading2",
  "format.heading3",
  "format.bullets",
  "format.numbers",
  "format.align_left",
  "format.align_centre",
  "format.align_right",
  "format.indent",
  "format.outdent",
  "format.clear",
];

/// The name of the formatting command `id`, in the locale of the
/// component that is building: the one showing the command.
fn command_name(id: &str) -> String {
  match id {
    "format.bold" => tr!("bold"),
    "format.italic" => tr!("italic"),
    "format.underline" => tr!("underline"),
    "format.strikethrough" => tr!("strikethrough"),
    "format.body" => tr!("body-text"),
    "format.heading1" => tr!("heading-1"),
    "format.heading2" => tr!("heading-2"),
    "format.heading3" => tr!("heading-3"),
    "format.bullets" => tr!("bulleted-list"),
    "format.numbers" => tr!("numbered-list"),
    "format.align_left" => tr!("align-left"),
    "format.align_centre" => tr!("align-centre"),
    "format.align_right" => tr!("align-right"),
    "format.indent" => tr!("indent-item"),
    "format.outdent" => tr!("outdent-item"),
    "format.clear" => tr!("clear-formatting"),
    "format.link" => tr!("link"),
    _ => id.to_owned(),
  }
}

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
///
/// Each is named in the locale of the component that shows it, so its
/// name follows the locale when that changes.
pub fn define_format_commands(
  commands: Commands,
  editor: RichEditor,
) -> Commands {
  let back = move || editor.focus_target().focus();
  let mut c = commands;
  for (id, key, toggle) in TOGGLES {
    let get = move |s: &crate::model::Styles| match toggle {
      StyleToggle::Bold => s.bold,
      StyleToggle::Italic => s.italic,
      StyleToggle::Underline => s.underline,
      StyleToggle::Strikethrough => s.strikethrough,
    };
    c = c
      .define_toggle(id, command_name(id), key, move |_| {
        editor.toggle(toggle);
        back();
      })
      .on_when(id, move || get(&editor.styles()) == CheckState::On)
      .mixed_when(id, move || get(&editor.styles()) == CheckState::Mixed)
      .with_icon(id, toggle_icon(toggle));
  }
  for (id, block) in BLOCKS {
    c = c
      .define_choice(id, "format.block", command_name(id), None, move || {
        if editor.styles().block != Some(block) {
          editor.toggle_block(block);
        }
        back();
      })
      .on_when(id, move || editor.styles().block == Some(block));
  }
  for (id, numbered, icon) in [
    ("format.bullets", false, icons::list_bullet()),
    ("format.numbers", true, icons::list_number()),
  ] {
    c = c
      .define_toggle(id, command_name(id), None, move |_| {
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
  for ((id, align), icon) in ALIGNS.into_iter().zip([
    icons::align_left(),
    icons::align_centre(),
    icons::align_right(),
  ]) {
    c = c
      .define_choice(id, "format.align", command_name(id), None, move || {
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
  c = c
    .define(
      "format.indent",
      command_name("format.indent"),
      None,
      move || {
        editor.indent(false);
        back();
      },
    )
    .define(
      "format.outdent",
      command_name("format.outdent"),
      None,
      move || {
        editor.indent(true);
        back();
      },
    )
    .define(
      "format.clear",
      command_name("format.clear"),
      None,
      move || {
        editor.clear_formatting();
        back();
      },
    );
  // Named when shown, in the locale of the component showing them.
  for id in COMMANDS {
    c = c.named_by(id, move || command_name(id));
  }
  c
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
      .define(
        "format.link",
        command_name("format.link"),
        Some("Mod+K"),
        move || {
          link_text.set(
            editor
              .link_at()
              .map(|(url, _)| url.to_string())
              .unwrap_or_default(),
          );
          link_open.set(true);
        },
      )
      .with_icon("format.link", icons::link())
      .named_by("format.link", || command_name("format.link"));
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
          radius: radius.into(),
          border: t.elevation_look(dovetail_theme::Elevation::Floating).border,
          shadow: t.elevation_look(dovetail_theme::Elevation::Floating).shadow,
          ..Style::default()
        })
        .role(Role::Group)
        .label(tr!("link"))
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
              label: tr!("link-address"),
              width: 260.0,
              autofocus: true,
              on_change: move |v| link_text.set(v),
            }
          },
          ui! { Button { text: tr!("apply-link"), on_click: move |_| apply(Some(link_text.get())) } },
          ui! { Button { text: tr!("remove-link"), on_click: move |_| apply(None) } },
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
        label: tr!("text-style"),
      }
      CommandGroup {
        commands: commands,
        ids: ids(&["format.body", "format.heading1", "format.heading2", "format.heading3"]),
        label: tr!("paragraph-style"),
      }
      CommandGroup {
        commands: commands,
        ids: ids(&["format.bullets", "format.numbers"]),
        icon_only: true,
        label: tr!("lists"),
      }
      CommandGroup {
        commands: commands,
        ids: ids(&["format.align_left", "format.align_centre", "format.align_right"]),
        icon_only: true,
        label: tr!("alignment"),
      }
      ColourButton {
        value: colour,
        label: tr!("text-colour"),
        alpha: false,
        swatches: vec![t.colors.on_surface, t.colors.primary, t.colors.error],
        on_change: move |c| editor.set_color(Some(c)),
      }
      { link }
    }
  }
}
