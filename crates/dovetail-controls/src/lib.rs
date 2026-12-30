//! Buttons, toggles, check boxes, radio buttons, drop-downs, number
//! fields, sliders, tooltips, tabs, text, text fields and layout
//! containers for Dovetail UI.
//!
//! These are written with `#[component]`, the same way as any third-party
//! component, and are built on elements (`dovetail_core::Element`). Their
//! colours, text and shapes come from the nearest theme (M14,
//! `dovetail_theme::theme`).
//!
//! This form asks for a name and greets it. The test drives it as a user
//! would, with no window, through `dovetail-testing`:
//!
//! ```
//! # extern crate dovetail_core as dovetail;
//! use dovetail::{Role, View, use_state};
//! use dovetail_controls::{Button, Column, Text, TextField};
//! use dovetail_macros::{component, ui};
//! use dovetail_testing::{TestUi, role, text};
//!
//! #[component]
//! fn Greeting() -> View {
//!   let name = use_state(String::new);
//!   let greeting = use_state(String::new);
//!   let greet = move |()| greeting.set(format!("Hello, {}", name.get()));
//!   ui! {
//!     Column {
//!       TextField { label: "Name", bind: name }
//!       Button { text: "Greet", on_click: greet }
//!       Text { value: greeting.get() }
//!     }
//!   }
//! }
//!
//! let mut ui = TestUi::new(ui! { Greeting {} });
//! ui.focus(role(Role::TextInput).label("Name"));
//! ui.type_text("Ada");
//! ui.click(role(Role::Button).label("Greet"));
//! assert!(ui.has(text("Hello, Ada")));
//! ```

// The macros refer to the core as `::dovetail`.
extern crate dovetail_core as dovetail;

use dovetail::Animate;
use dovetail::{
  Align, Binding, Border, Callback, Color, Edges, Element, ElementKind,
  Justify, Length, Role, Style, View, use_animated,
};
use dovetail_macros::component;
use dovetail_theme::theme;
use dovetail_theme::{ButtonLook, DisabledLook, ToggleLook};

dovetail_locale::messages!(complete);

mod canvas;
mod choice;
mod colour;
mod crash;
mod date;
mod dialog;
mod group;
mod layout;
mod media;
mod pieces;
mod press;
mod select;
mod tab_strip;
mod text_field;
mod tooltip;
mod values;

pub use canvas::{Camera, SelectionBox};
pub use choice::{CheckBox, RadioGroup};
pub use colour::{ColourButton, ColourPicker};
pub use crash::CrashReportDialog;
pub use date::{Calendar, DateField, TimeField, date_name};
pub use dialog::{Dialog, DialogButton, ProgressBar};
pub use dovetail_theme::ButtonKind;
pub use group::{ButtonGroup, Choose, GroupButton, ToggleButton};
pub use layout::{
  Column, ColumnProps, Field, FieldProps, Heading, HeadingProps, Panel,
  PanelProps, Row, RowProps, Spacer, SpacerProps, Stack, StackProps,
};
pub use media::{
  Icon, IconButton, Image, ImageSource, ImageState, image_decodes,
};
pub use pieces::{Collapsible, Link, Separator, StatusBar, Tabs};
pub use select::Select;
pub use tab_strip::TabStrip;
pub use text_field::TextField;
pub use tooltip::{TOOLTIP_DELAY, Tooltip};
pub use values::{NumberField, Slider};

/// The value a control shows and what a change calls: `bind`'s value, and
/// a callback that sets it and then calls `on_change`, when `bind` binds
/// one (D0049); otherwise `value` and `on_change` as they are.
pub(crate) fn bound<T: Clone + 'static>(
  bind: &Binding<T>,
  value: T,
  on_change: Callback<T>,
) -> (T, Callback<T>) {
  match bind.get() {
    None => (value, on_change),
    Some(now) => {
      let bind = bind.clone();
      let changed = Callback::new(move |v: T| {
        bind.set(v.clone());
        on_change.call(v);
      });
      (now, changed)
    },
  }
}

/// `text` with `icon` before it, if any, centred in a row.
pub(crate) fn with_icon(
  icon: Option<dovetail_image::Icon>,
  text: String,
  gap: f32,
) -> View {
  match icon {
    None => View::text(text),
    Some(icon) => Element::new(ElementKind::Row)
      .style(Style {
        gap,
        align: Align::Center,
        ..Style::default()
      })
      .children([icon.picture().into(), View::text(text)])
      .into(),
  }
}

/// Shows one line of text. Without `size` or `color` it takes them from
/// its parents.
#[component]
pub fn Text(
  #[prop(into)] value: String,
  #[prop(default)] size: Option<f32>,
  #[prop(default)] color: Option<Color>,
) -> View {
  if size.is_none() && color.is_none() {
    return View::text(value);
  }
  Element::new(ElementKind::Box)
    .style(Style {
      font_size: size,
      text_color: color,
      ..Style::default()
    })
    .children([View::text(value)])
    .into()
}

/// A button that calls `on_click` when it is clicked. With `enabled` set
/// to false it is greyed out, cannot be pressed or take focus, and
/// assistive tools say it is unavailable.
///
/// An `icon` shows before the text (M17), as decoration: the text names
/// the button. For a button with only an icon, use [`IconButton`].
///
/// It lightens or darkens a little under the pointer, and more while
/// pressed, in the theme's colours (M32).
///
/// `kind` says how much it stands out (M35): outlined by default, filled
/// with the accent for the main action, or quiet.
///
/// This button counts its clicks:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Role, View, use_state};
/// use dovetail_controls::{Button, ButtonKind};
/// use dovetail_macros::{component, ui};
/// use dovetail_testing::{TestUi, role};
///
/// #[component]
/// fn Counter() -> View {
///   let clicks = use_state(|| 0);
///   ui! {
///     Button {
///       text: format!("Clicked {}", clicks.get()),
///       kind: ButtonKind::Filled,
///       on_click: move |()| clicks.update(|n| *n += 1),
///     }
///   }
/// }
///
/// let mut ui = TestUi::new(ui! { Counter {} });
/// ui.click(role(Role::Button).label("Clicked 0"));
/// assert!(ui.has(role(Role::Button).label("Clicked 1")));
/// ```
#[component]
pub fn Button(
  #[prop(into)] text: String,
  #[prop(default = Callback::new(|_: ()| {}))] on_click: Callback<()>,
  #[prop(default = true)] enabled: bool,
  // An icon before the text (M17), as decoration: the text names the
  // button.
  #[prop(default)] icon: Option<dovetail_image::Icon>,
  #[prop(default)] kind: ButtonKind,
) -> View {
  let t = theme();
  let ButtonLook {
    background,
    text: foreground,
    radius,
    padding,
    hover,
    pressed,
    border,
  } = t.button_look_of(kind);
  let DisabledLook {
    background: off_background,
    text: off_foreground,
  } = t.disabled_look();
  let state = press::use_button_state(enabled);
  let filled = kind == ButtonKind::Filled;
  let button = Element::new(ElementKind::Row)
    .style(Style {
      padding,
      min_height: t.sizes().control,
      align: Align::Center,
      justify: Justify::Center,
      background: if enabled {
        state.fill(background, hover, pressed)
      } else if filled {
        off_background
      } else {
        Color::TRANSPARENT
      },
      border: Border {
        width: if kind == ButtonKind::Outlined {
          1.0
        } else {
          0.0
        },
        color: if enabled { border } else { off_background },
      },
      radius: radius.into(),
      text_color: Some(if enabled { foreground } else { off_foreground }),
      font_size: Some(t.text.label.size),
      font_weight: Some(t.text.label.weight),
      ..Style::default()
    })
    .role(Role::Button)
    .children([with_icon(icon, text, t.spacing.of(1.5))]);
  if enabled {
    state
      .watch(button)
      .focusable(true)
      .on_press(on_click)
      .into()
  } else {
    button.disabled(true).into()
  }
}

/// A switch that is on or off. Clicking it calls `on_change` with the new
/// value; the component that owns the value updates `value`. With `bind`,
/// it shows a signal or setting and sets it itself, and needs neither.
///
/// The knob slides and the track's colour fades over the theme's short
/// [`Motion`](dovetail_theme::Motion) time, unless less motion is set
/// (M18).
#[component]
pub fn Toggle(
  #[prop(default)] value: bool,
  #[prop(default = Callback::new(|_: bool| {}))] on_change: Callback<bool>,
  #[prop(into, default = "")] label: String,
  #[prop(into, default)] bind: Binding<bool>,
) -> View {
  let (value, on_change) = bound(&bind, value, on_change);
  let on = value;
  let t = theme();
  let ToggleLook {
    on: track_on,
    off: track_off,
    knob: knob_colour,
  } = t.toggle_look();
  // How far on it is, from 0 to 1. The colours are mixed from it, so a
  // theme that fades reaches the track at once.
  let shown = use_animated(if on { 1.0f32 } else { 0.0 }, t.motion.short());
  // Two knobs and 4 wide, with 2 of padding each side: it moves one knob.
  let mark = t.sizes().mark;
  let travel = mark * shown;
  let background = track_off.animate(&track_on, shown);
  let knob: View = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(mark),
      height: Length::Fixed(mark),
      radius: t.shapes.full.into(),
      background: knob_colour,
      // Raised a little off the track (M35).
      shadow: t
        .elevation_look(dovetail_theme::Elevation::Raised)
        .shadow,
      offset: (travel, 0.0).into(),
      ..Style::default()
    })
    .into();
  let track: View = Element::new(ElementKind::Row)
    .style(Style {
      width: Length::Fixed(2.0 * mark + 4.0),
      height: Length::Fixed(mark + 4.0),
      padding: Edges::all(2.0),
      radius: t.shapes.full.into(),
      background,
      align: Align::Center,
      ..Style::default()
    })
    .children([knob])
    .into();
  let mut children = vec![track];
  if !label.is_empty() {
    children.push(View::text(label));
  }
  Element::new(ElementKind::Row)
    .style(Style {
      gap: 8.0,
      align: Align::Center,
      ..Style::default()
    })
    .role(Role::Switch)
    .toggled(on)
    .focusable(true)
    .on_press(Callback::new(move |()| on_change.call(!on)))
    .children(children)
    .into()
}
