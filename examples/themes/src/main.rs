//! M14 example: one window shown in the light, dark, a custom and the
//! system's theme.
//!
//! - `cargo run -p example-themes` opens it. The buttons at the top choose
//!   the theme. "System" follows the system's light or dark mode, and its
//!   high-contrast setting, while the example runs. One section overrides
//!   part of the theme, and a badge uses a theme extension.
//! - Three switches change the look (M35): compact density, docked panels
//!   as islands, shown on a small dock, and the flat look, with no
//!   shadows.
//! - The theme and the switches are kept between runs with `Settings`
//!   (M34), in `settings.txt` in the settings folder, or in the folder
//!   given with `--settings <folder>`.
//! - `cargo run -p example-themes -- --self-test` chooses each theme,
//!   checks the colours of the window and its controls, checks that the
//!   override changes only its own section, and switches the system mode
//!   from inside the program. It then chooses a theme, closes the window,
//!   and opens the example again to see that the choice was kept.

mod self_test;

use std::cell::Cell;
use std::fmt;
use std::path::PathBuf;
use std::process::ExitCode;
use std::str::FromStr;

use dovetail::docking::{
  Axis, Dock, DockArea, DockLayout, Node, PanelInfo, TabStack, placeholder,
};
use dovetail::prelude::*;
use dovetail::theme::{
  Brightness, Density, Theme, ThemeData, ThemeMode, theme,
};
use dovetail::{
  Edges, Element, ElementKind, Length, Role, Setting, Settings, Style,
};

/// The themes the window can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
  Light,
  Dark,
  Custom,
  System,
}

/// Each choice with the name it is kept as.
const CHOICES: [(&str, Choice); 4] = [
  ("light", Choice::Light),
  ("dark", Choice::Dark),
  ("custom", Choice::Custom),
  ("system", Choice::System),
];

/// A choice is kept by name, such as `theme = dark`.
impl fmt::Display for Choice {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    let (name, _) = CHOICES
      .iter()
      .find(|(_, c)| c == self)
      .expect("every choice has a name");
    f.write_str(name)
  }
}

impl FromStr for Choice {
  type Err = String;

  fn from_str(text: &str) -> Result<Choice, String> {
    CHOICES
      .iter()
      .find(|(name, _)| *name == text)
      .map(|(_, c)| *c)
      .ok_or_else(|| format!("`{text}` is not a theme"))
  }
}

/// The theme chosen, kept as `theme`.
pub(crate) fn chosen(settings: Settings) -> Setting<Choice> {
  settings.setting("theme", Choice::Light)
}

/// An application's own value in its theme: a badge's colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Badge {
  pub(crate) background: Color,
  pub(crate) text: Color,
}

/// The custom theme's seed: a green.
pub(crate) const CUSTOM_SEED: Color = Color::hex(0x2e8b57);

/// How the switches change the look (M35).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Look {
  /// Compact density.
  pub(crate) compact: bool,
  /// Docked panels as islands.
  pub(crate) islands: bool,
  /// The flat look: no shadows, and lines round raised things.
  pub(crate) flat: bool,
}

impl Look {
  /// The switches kept in `settings`, as `look.compact`, `look.islands`
  /// and `look.flat`. Reading them makes the component a reader.
  pub(crate) fn kept(settings: Settings) -> Look {
    Look {
      compact: settings.setting("look.compact", false).get(),
      islands: settings.setting("look.islands", false).get(),
      flat: settings.setting("look.flat", false).get(),
    }
  }

  /// Keeps the switches in `settings`.
  pub(crate) fn keep(
    self,
    settings: Settings,
  ) {
    settings.set("look.compact", self.compact);
    settings.set("look.islands", self.islands);
    settings.set("look.flat", self.flat);
  }

  fn apply(
    self,
    mut t: ThemeData,
  ) -> ThemeData {
    if self.compact {
      t = t.with_density(Density::Compact);
    }
    t.dock.islands = self.islands;
    t.elevation.flat |= self.flat;
    t
  }
}

/// The theme for each choice and look: its data, its dark data, and its
/// mode.
pub(crate) fn themes(
  choice: Choice,
  look: Look,
) -> (ThemeData, Option<ThemeData>, ThemeMode) {
  let badge = |t: &ThemeData| Badge {
    background: t.colors.secondary_container,
    text: t.colors.on_secondary_container,
  };
  let with_badge = |t: ThemeData| {
    let b = badge(&t);
    look.apply(t.with_extension(b))
  };
  match choice {
    Choice::Light => (with_badge(ThemeData::light()), None, ThemeMode::Light),
    Choice::Dark => (with_badge(ThemeData::dark()), None, ThemeMode::Light),
    Choice::Custom => {
      let mut t = ThemeData::from_seed(CUSTOM_SEED, Brightness::Light);
      // Roomier, rounder controls.
      t.shapes.medium = 12.0;
      t.spacing.density = 1.25;
      (with_badge(t), None, ThemeMode::Light)
    },
    Choice::System => (
      with_badge(ThemeData::light()),
      Some(with_badge(ThemeData::dark())),
      ThemeMode::System,
    ),
  }
}

thread_local! {
  /// The settings, for the self-test.
  pub(crate) static SETTINGS: Cell<Option<Settings>> = const { Cell::new(None) };
}

/// A small label in the theme extension's colours.
#[component]
fn BadgeView(#[prop(into)] text: String) -> View {
  let t = theme();
  let b = t
    .extensions
    .get::<Badge>()
    .copied()
    .unwrap_or(Badge {
      background: t.colors.secondary_container,
      text: t.colors.on_secondary_container,
    });
  Element::new(ElementKind::Box)
    .style(Style {
      padding: Edges::xy(8.0, 2.0),
      radius: 10.0.into(),
      background: b.background,
      text_color: Some(b.text),
      font_size: Some(t.text.body_small.size),
      ..Style::default()
    })
    .role(Role::Label)
    .label("Badge")
    .children([View::text(text)])
    .into()
}

/// A heading in the theme's title style.
#[component]
fn Heading(#[prop(into)] text: String) -> View {
  let t = theme();
  Element::new(ElementKind::Box)
    .style(Style {
      font_size: Some(t.text.title.size),
      font_weight: Some(t.text.title.weight),
      ..Style::default()
    })
    .role(Role::Heading)
    .children([View::text(text)])
    .into()
}

/// A section that overrides the theme's primary colour with its error
/// colour, for buttons that delete things.
#[component]
fn Danger() -> View {
  let mut data = theme();
  data.colors.primary = data.colors.error;
  data.colors.on_primary = data.colors.on_error;
  ui! {
    Theme {
      data: data,
      Row {
        Button { text: "Delete everything", kind: ButtonKind::Filled }
        Text { value: "This section overrides the primary colour." }
      }
    }
  }
}

/// A small dock of two panels side by side, to show islands and the flat
/// look.
#[component]
fn SmallDock() -> View {
  let dock = use_state(|| {
    Dock::new(
      vec![
        PanelInfo::new("files", "Files"),
        PanelInfo::new("board", "Board"),
        PanelInfo::new("layers", "Layers"),
      ],
      DockLayout::new(Node::split(
        Axis::Horizontal,
        vec![
          (0.35, Node::Tabs(TabStack::of(&["files", "layers"]))),
          (0.65, Node::Tabs(TabStack::one("board"))),
        ],
      )),
      placeholder,
    )
  })
  .get();
  let area: View = ui! { DockArea { dock: dock } };
  Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fill,
      height: Length::Fixed(140.0),
      align: dovetail::Align::Stretch,
      ..Style::default()
    })
    .children([area])
    .into()
}

/// Switches for density, islands and the flat look, kept in `settings`.
#[component]
fn LookSwitches(settings: Settings) -> View {
  let compact = settings.setting("look.compact", false);
  let islands = settings.setting("look.islands", false);
  let flat = settings.setting("look.flat", false);
  ui! {
    Row {
      Toggle {
        value: compact.get(),
        label: "Compact",
        on_change: move |v| compact.set(v),
      }
      Toggle {
        value: islands.get(),
        label: "Islands",
        on_change: move |v| islands.set(v),
      }
      Toggle {
        value: flat.get(),
        label: "Flat",
        on_change: move |v| flat.set(v),
      }
    }
  }
}

#[component]
fn Sample() -> View {
  let on = use_state(|| true);
  let name = use_state(|| "Dovetail".to_string());
  let t = theme();
  let card: View = Element::new(ElementKind::Column)
    .style(Style {
      gap: t.spacing.of(3.0),
      padding: Edges::all(t.spacing.of(4.0)),
      background: t.colors.surface_container_low,
      radius: t.shapes.large.into(),
      border: dovetail::Border { width: 1.0, color: t.colors.outline_variant },
      width: Length::Fill,
      ..Style::default()
    })
    .children([
      ui! { Heading { text: "Controls" } },
      ui! { Text { value: "Body text, in the theme's body style." } },
      ui! {
        Row {
          Button { text: "Primary", kind: ButtonKind::Filled }
          Button { text: "Disabled", enabled: false }
          BadgeView { text: "Extension" }
        }
      },
      ui! { Toggle { value: on.get(), label: "A switch", on_change: move |v| on.set(v) } },
      ui! { TextField { value: name.get(), label: "Name", on_change: move |v| name.set(v) } },
      ui! { dovetail::controls::ProgressBar { value: Some(0.6), label: "Progress" } },
      ui! { Danger {} },
      ui! { SmallDock {} },
    ])
    .into();
  card
}

#[component]
fn Chooser(choice: Setting<Choice>) -> View {
  let button = |label: &'static str, c: Choice| {
    let chosen = choice.get() == c;
    ui! {
      Button {
        text: if chosen { format!("{label} \u{2713}") } else { label.to_string() },
        on_click: move |_| choice.set(c),
      }
    }
  };
  Element::new(ElementKind::Row)
    .style(Style { gap: 8.0, ..Style::default() })
    .role(Role::Toolbar)
    .label("Themes")
    .children([
      button("Light", Choice::Light),
      button("Dark", Choice::Dark),
      button("Custom", Choice::Custom),
      button("System", Choice::System),
    ])
    .into()
}

/// The window. Its theme and switches are kept in `settings.txt` in
/// `folder`, or only while it runs with `None`.
#[component]
pub(crate) fn App(folder: Option<PathBuf>) -> View {
  let settings = use_state(|| {
    let settings = Settings::new();
    if let Some(folder) = &folder
      && let Err(e) = settings.keep_in_file(folder.join("settings.txt"))
    {
      eprintln!("themes: the settings could not all be read: {e}");
    }
    settings
  })
  .get();
  SETTINGS.set(Some(settings));
  let choice = chosen(settings);
  let (data, dark, mode) = themes(choice.get(), Look::kept(settings));
  let content: View = Element::new(ElementKind::Column)
    .style(Style {
      gap: 16.0,
      padding: Edges::all(20.0),
      width: Length::Fill,
      ..Style::default()
    })
    .children([
      ui! { Chooser { choice: choice } },
      ui! { LookSwitches { settings: settings } },
      ui! { Sample {} },
    ])
    .into();
  ui! {
    Theme {
      data: data,
      dark: dark,
      mode: mode,
      { content }
    }
  }
}

/// The folder given with `--settings <folder>`, or the settings folder.
fn settings_folder() -> Option<PathBuf> {
  let args = dovetail::args();
  let given = std::env::args()
    .skip_while(|a| a != "--settings")
    .nth(1)
    .map(|f| args.folder.join(f));
  given.or_else(|| dovetail::settings_dir("dovetail-themes"))
}

fn main() -> ExitCode {
  if std::env::args().any(|a| a == "--self-test") {
    return self_test::run();
  }
  let folder = settings_folder();
  match dovetail::run("Themes", ui! { App { folder: folder } }) {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("themes: {e}");
      ExitCode::FAILURE
    },
  }
}
