//! M15 example: every everyday control in one window, and M25's toggle
//! buttons, button groups and pickers.
//!
//! - `cargo run -p example-controls` opens it. The buttons at the top
//!   choose the light or dark theme. The list on the right scrolls, with a
//!   scrollbar, and right-clicking it (or Shift+F10 on its button) opens a
//!   context menu. The Pickers tab has a toggle button, button groups, and
//!   date, time and colour pickers. The Cursors tab has a tile for every
//!   pointer shape, which the pointer takes over it (M32). The status bar
//!   at the bottom shows what changed last.
//! - `cargo run -p example-controls -- --self-test` uses every control
//!   with the pointer and with the keyboard, drags the scrollbar, opens the
//!   context menu, and checks the theme's colours in light and dark.

mod self_test;

use std::cell::Cell;
use std::process::ExitCode;

use dovetail::commands::{CommandScope, Commands, ContextMenu, MenuItem};
use dovetail::controls::{
  ButtonGroup, CheckBox, Choose, Collapsible, ColourButton, DateField,
  GroupButton, Link, NumberField, RadioGroup, Select, Separator, Slider,
  StatusBar, Tabs, TimeField, ToggleButton, Tooltip,
};
use dovetail::prelude::*;
use dovetail::theme::{Theme, ThemeData, theme};
use dovetail::{
  CursorIcon, Date, Edges, Element, ElementKind, Length, Role, Style, Time,
};

/// Everything the window shows, kept together so the self-test can read
/// it.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct State {
  pub(crate) dark: Signal<bool>,
  pub(crate) wrap: Signal<bool>,
  pub(crate) size: Signal<Option<usize>>,
  pub(crate) fruit: Signal<Option<usize>>,
  pub(crate) copies: Signal<f32>,
  pub(crate) volume: Signal<f32>,
  pub(crate) tab: Signal<usize>,
  pub(crate) more: Signal<bool>,
  pub(crate) status: Signal<String>,
  pub(crate) bold: Signal<bool>,
  pub(crate) align: Signal<usize>,
  pub(crate) styles: Signal<Vec<usize>>,
  pub(crate) due: Signal<Option<Date>>,
  pub(crate) alarm: Signal<Time>,
  pub(crate) fill: Signal<Color>,
}

thread_local! {
  /// The state, for the self-test.
  pub(crate) static STATE: Cell<Option<State>> = const { Cell::new(None) };
}

pub(crate) const SIZES: [&str; 3] = ["Small", "Medium", "Large"];
pub(crate) const FRUIT: [&str; 4] = ["Apple", "Banana", "Blueberry", "Cherry"];
pub(crate) const ALIGN: [&str; 3] = ["Left", "Centre", "Right"];
/// The first date the date field takes.
pub(crate) const FIRST: Date = match Date::new(2026, 1, 1) {
  Some(d) => d,
  None => panic!("a date"),
};
/// Every pointer shape, in the order of [`CursorIcon`], for the Cursors
/// tab.
pub(crate) const SHAPES: [CursorIcon; 35] = {
  use CursorIcon::*;
  [
    Default,
    ContextMenu,
    Help,
    Pointer,
    Progress,
    Wait,
    Cell,
    Crosshair,
    Text,
    VerticalText,
    Alias,
    Copy,
    Move,
    NoDrop,
    NotAllowed,
    Grab,
    Grabbing,
    EResize,
    NResize,
    NeResize,
    NwResize,
    SResize,
    SeResize,
    SwResize,
    WResize,
    EwResize,
    NsResize,
    NeswResize,
    NwseResize,
    ColResize,
    RowResize,
    AllScroll,
    ZoomIn,
    ZoomOut,
    Hidden,
  ]
};
/// How many shapes the Cursors tab shows in a row.
const SHAPES_ACROSS: usize = 3;
/// How many rows the scrolling list has.
pub(crate) const ROWS: usize = 40;

fn strings(names: &[&str]) -> Vec<String> {
  names.iter().map(|s| s.to_string()).collect()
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

/// A card `width` wide: a column on a slightly raised surface.
fn card(
  width: f32,
  children: Vec<View>,
) -> View {
  let t = theme();
  Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fixed(width),
      gap: t.spacing.of(3.0),
      padding: Edges::all(t.spacing.of(4.0)),
      background: t.colors.surface_container_low,
      radius: t.shapes.large.into(),
      border: dovetail::Border {
        width: 1.0,
        color: t.colors.outline_variant,
      },
      ..Style::default()
    })
    .children(children)
    .into()
}

/// The controls on the left.
#[component]
fn Controls(state: State) -> View {
  let s = state;
  let say = move |what: String| s.status.set(what);
  card(
    440.0,
    vec![
      ui! { Heading { text: "Choices" } },
      ui! {
        CheckBox {
          value: s.wrap.get(),
          label: "Wrap lines",
          on_change: move |on| { s.wrap.set(on); say(format!("Wrap lines: {on}")); },
        }
      },
      ui! {
        CheckBox {
          value: CheckState::from(s.wrap.get()).with(s.more.get()),
          label: "Everything",
          on_change: move |on| { s.wrap.set(on); s.more.set(on); },
        }
      },
      ui! { CheckBox { value: true, enabled: false, label: "Locked" } },
      ui! {
        RadioGroup {
          options: strings(&SIZES),
          selected: s.size.get(),
          label: "Size",
          across: true,
          on_change: move |i| { s.size.set(Some(i)); say(format!("Size: {}", SIZES[i])); },
        }
      },
      ui! {
        Select {
          options: strings(&FRUIT),
          selected: s.fruit.get(),
          label: "Fruit",
          placeholder: "Choose a fruit",
          on_change: move |i| { s.fruit.set(Some(i)); say(format!("Fruit: {}", FRUIT[i])); },
        }
      },
      ui! { Separator {} },
      ui! { Heading { text: "Values" } },
      ui! {
        Row {
          NumberField {
            value: s.copies.get(),
            min: 1.0,
            max: 99.0,
            label: "Copies",
            on_change: move |v| { s.copies.set(v); say(format!("Copies: {v}")); },
          }
          Slider {
            value: s.volume.get(),
            step: 5.0,
            width: 216.0,
            label: "Volume",
            on_change: move |v| { s.volume.set(v); say(format!("Volume: {v}")); },
          }
        }
      },
      ui! {
        Row {
          Tooltip {
            text: "Saves the settings",
            Button { text: "Save", kind: ButtonKind::Filled, on_click: move |_| say("Saved".into()) }
          }
          Link { text: "Read the help", on_click: move |_| say("Help opened".into()) }
        }
      },
      ui! {
        Collapsible {
          title: "More options",
          open: s.more.get(),
          on_change: move |o| s.more.set(o),
          Text { value: "Shown while the section is open." }
        }
      },
    ],
  )
}

/// M25's controls, on the Pickers tab.
#[component]
fn Pickers(state: State) -> View {
  let s = state;
  let say = move |what: String| s.status.set(what);
  let icons = |pairs: &[(dovetail::image::Icon, &str)]| -> Vec<GroupButton> {
    pairs
      .iter()
      .map(|(icon, name)| GroupButton::icon(icon.clone(), *name))
      .collect()
  };
  use dovetail::image::icons;
  ui! {
    Column {
      Row {
        ToggleButton {
          value: s.bold.get(),
          text: "Bold",
          on_change: move |on| { s.bold.set(on); say(format!("Bold: {on}")); },
        }
        ButtonGroup {
          buttons: icons(&[
            (icons::align_left(), ALIGN[0]),
            (icons::align_centre(), ALIGN[1]),
            (icons::align_right(), ALIGN[2]),
          ]),
          selected: vec![s.align.get()],
          label: "Alignment",
          on_press: move |i| { s.align.set(i); say(format!("Alignment: {}", ALIGN[i])); },
        }
      }
      ButtonGroup {
        buttons: vec![GroupButton::text("Italic"), GroupButton::text("Underline")],
        selected: s.styles.get(),
        choose: Choose::Many,
        label: "Styles",
        on_press: move |i| s.styles.update(|v| {
          if let Some(p) = v.iter().position(|&x| x == i) { v.remove(p); } else { v.push(i); v.sort(); }
        }),
      }
      DateField {
        value: s.due.get(),
        first: Some(FIRST),
        label: "Due",
        on_change: move |d: Date| { s.due.set(Some(d)); say(format!("Due: {d}")); },
      }
      TimeField {
        value: s.alarm.get(),
        label: "Alarm",
        on_change: move |t: Time| { s.alarm.set(t); say(format!("Alarm: {t}")); },
      }
      Row {
        Text { value: "Fill" }
        ColourButton {
          value: s.fill.get(),
          label: "Fill",
          swatches: vec![theme().colors.primary, theme().colors.error],
          on_change: move |c| s.fill.set(c),
        }
      }
    }
  }
}

/// The Cursors tab: a tile for every pointer shape, named as in CSS, which
/// the pointer takes over it. They scroll, as there are many.
#[component]
fn Cursors() -> View {
  let t = theme();
  let tile = |shape: CursorIcon| -> View {
    Element::new(ElementKind::Box)
      .style(Style {
        width: Length::Fixed(80.0),
        padding: Edges::all(t.spacing.of(1.0)),
        font_size: Some(t.text.label.size),
        radius: t.shapes.small.into(),
        border: dovetail::Border {
          width: 1.0,
          color: t.colors.outline_variant,
        },
        ..Style::default()
      })
      .role(Role::Group)
      .label(shape.name())
      .cursor(shape)
      .children([View::text(shape.name())])
      .into()
  };
  let rows: Vec<View> = SHAPES
    .chunks(SHAPES_ACROSS)
    .map(|row| {
      Element::new(ElementKind::Row)
        .style(Style {
          gap: t.spacing.of(1.0),
          ..Style::default()
        })
        .children(
          row
            .iter()
            .map(|&shape| tile(shape))
            .collect::<Vec<_>>(),
        )
        .into()
    })
    .collect();
  Element::new(ElementKind::Column)
    .style(Style {
      height: Length::Fixed(160.0),
      gap: t.spacing.of(1.0),
      clip: true,
      scroll: true,
      ..Style::default()
    })
    .role(Role::Group)
    .label("Pointer shapes")
    .children(rows)
    .into()
}

/// The tabs and the scrolling list with a context menu, on the right.
#[component]
fn Side(
  state: State,
  commands: Commands,
) -> View {
  let s = state;
  let rows: Vec<View> = (1..=ROWS)
    .map(|i| View::text(format!("Row {i}")))
    .collect();
  let mut inside = vec![ui! {
    Button { text: "First item", on_click: move |_| s.status.set("First item".into()) }
  }];
  inside.extend(rows);
  let list: View = Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fixed(220.0),
      height: Length::Fixed(220.0),
      padding: Edges::all(8.0),
      gap: 4.0,
      clip: true,
      scroll: true,
      border: dovetail::Border {
        width: 1.0,
        color: theme().colors.outline_variant,
      },
      radius: 6.0.into(),
      ..Style::default()
    })
    .role(Role::Group)
    .label("Rows")
    .children(inside)
    .into();
  let items = vec![
    MenuItem::Command("row.copy".into()),
    MenuItem::Separator,
    MenuItem::Command("row.paste".into()),
  ];
  card(
    300.0,
    vec![
      ui! {
        Tabs {
          tabs: strings(&["General", "Advanced", "Pickers", "Cursors"]),
          selected: s.tab.get(),
          on_change: move |i| s.tab.set(i),
          {
            match s.tab.get() {
              0 => ui! { Text { value: "General settings" } },
              1 => ui! { Text { value: "Advanced settings" } },
              2 => ui! { Pickers { state: s } },
              _ => ui! { Cursors {} },
            }
          }
        }
      },
      ui! { Heading { text: "A list" } },
      ui! {
        ContextMenu {
          commands: commands,
          items: items,
          label: "Row menu",
          { list }
        }
      },
    ],
  )
}

#[component]
fn App() -> View {
  let state = State {
    dark: use_state(|| false),
    wrap: use_state(|| false),
    size: use_state(|| Some(1)),
    fruit: use_state(|| None),
    copies: use_state(|| 1.0),
    volume: use_state(|| 50.0),
    tab: use_state(|| 0),
    more: use_state(|| false),
    status: use_state(|| "Ready".to_string()),
    bold: use_state(|| false),
    align: use_state(|| 0),
    styles: use_state(Vec::new),
    due: use_state(|| Date::new(2026, 1, 20)),
    alarm: use_state(|| Time::new(9, 30, 0).unwrap_or_default()),
    fill: use_state(|| theme().colors.primary),
  };
  STATE.set(Some(state));
  let status = state.status;
  let commands = use_state(move || {
    let c = Commands::new()
      .define("row.copy", "Copy", Some("Mod+C"), move || {
        status.set("Copied".into())
      })
      .define("row.paste", "Paste", Some("Mod+V"), || {});
    // Nothing has been copied yet, so Paste is greyed out.
    c.set_enabled("row.paste", false);
    c
  })
  .get();
  let data = if state.dark.get() {
    ThemeData::dark()
  } else {
    ThemeData::light()
  };
  let chooser = ui! {
    Row {
      Button { text: "Light", on_click: move |_| state.dark.set(false) }
      Button { text: "Dark", on_click: move |_| state.dark.set(true) }
    }
  };
  let body: View = Element::new(ElementKind::Row)
    .style(Style {
      gap: 16.0,
      align: dovetail::Align::Start,
      ..Style::default()
    })
    .children([
      ui! { Controls { state: state } },
      ui! { Side { state: state, commands: commands } },
    ])
    .into();
  let content: View = Element::new(ElementKind::Column)
    .style(Style {
      gap: 16.0,
      padding: Edges::all(20.0),
      width: Length::Fill,
      grow: 1.0,
      ..Style::default()
    })
    .children([chooser, body])
    .into();
  let status_text = state.status.get();
  let window: View = Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fill,
      height: Length::Fill,
      ..Style::default()
    })
    .children([
      content,
      ui! { StatusBar { Text { value: status_text } } },
    ])
    .into();
  ui! {
    Theme {
      data: data,
      CommandScope { commands: commands, { window } }
    }
  }
}

fn main() -> ExitCode {
  if std::env::args().any(|a| a == "--self-test") {
    return self_test::run();
  }
  match dovetail::run("Controls", ui! { App {} }) {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("controls: {e}");
      ExitCode::FAILURE
    },
  }
}
