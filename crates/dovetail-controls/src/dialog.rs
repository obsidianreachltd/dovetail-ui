//! A progress bar and a dialog (M11), in the theme's colours (M14).

use dovetail::{
  Align, Border, Callback, Element, ElementKind, Justify, KeyCode, KeyHandler,
  Layer, Length, NamedKey, Role, Style, View,
};
use dovetail_locale::tr;
use dovetail_macros::{component, ui};
use dovetail_theme::theme;
use dovetail_theme::{ButtonKind, ButtonLook, DialogLook, Elevation};

/// A bar that fills as work gets done: `value` is the part done, from 0
/// to 1. Without a value the bar is empty, for work whose length is not
/// known yet. `label` names it for assistive tools.
#[component]
pub fn ProgressBar(
  #[prop(default)] value: Option<f32>,
  #[prop(default = 240.0)] width: f32,
  #[prop(into, default = tr!("progress"))] label: String,
) -> View {
  let t = theme();
  let part = value.unwrap_or(0.0).clamp(0.0, 1.0);
  let fill: View = Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(width * part),
      height: Length::Fill,
      radius: t.shapes.full.into(),
      background: t.colors.primary,
      ..Style::default()
    })
    .into();
  let bar = Element::new(ElementKind::Row)
    .style(Style {
      width: Length::Fixed(width),
      height: Length::Fixed(t.sizes().track),
      radius: t.shapes.full.into(),
      background: t.colors.surface_container_highest,
      ..Style::default()
    })
    .role(Role::ProgressBar)
    .label(label)
    .children([fill]);
  match value {
    Some(v) => bar.value(v).into(),
    None => bar.into(),
  }
}

/// A button in a [`Dialog`].
#[derive(Clone, Debug, PartialEq)]
pub struct DialogButton {
  /// What the button says.
  pub text: String,
  /// What it does.
  pub on_click: Callback<()>,
}

impl DialogButton {
  /// A button that says `text` and calls `on_click`.
  pub fn new(
    text: impl Into<String>,
    on_click: impl Fn() + 'static,
  ) -> DialogButton {
    DialogButton {
      text: text.into(),
      on_click: Callback::new(move |()| on_click()),
    }
  }
}

/// A box that asks a question above the rest of the window. Clicks and
/// keys do not reach what is behind it. The first button takes focus, so
/// Enter picks it, and Escape calls `on_cancel`.
///
/// Show it only while the question is open: the application keeps whether
/// it is open in its own state.
///
/// A long `title` or `message` goes on to the next line, and the dialog gets
/// taller. Text in `content` wraps only where its own style says so
/// ([`Style::wrap`]).
///
/// An `icon`, such as `icons::warning()`, shows before the title (M17), in
/// the title's colour, as decoration: the title says what it means.
///
/// This dialog asks before it deletes, and goes when either button is
/// clicked:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Role, View, use_state};
/// use dovetail_controls::{Column, Dialog, DialogButton, Text};
/// use dovetail_macros::{component, ui};
/// use dovetail_testing::{TestUi, role};
///
/// #[component]
/// fn Ask() -> View {
///   let open = use_state(|| true);
///   let question = if open.get() {
///     ui! { Dialog {
///       title: "Delete the file?",
///       message: "This cannot be undone.",
///       buttons: vec![
///         DialogButton::new("Delete", move || open.set(false)),
///         DialogButton::new("Cancel", move || open.set(false)),
///       ],
///       on_cancel: move |()| open.set(false),
///     } }
///   } else {
///     View::fragment([])
///   };
///   ui! { Column { Text { value: "report.txt" } { question } } }
/// }
///
/// let mut ui = TestUi::new(ui! { Ask {} });
/// assert!(ui.has(role(Role::Dialog)));
/// ui.click(role(Role::Button).label("Delete"));
/// assert!(!ui.has(role(Role::Dialog)));
/// ```
#[component]
pub fn Dialog(
  #[prop(into)] title: String,
  #[prop(into, default = "")] message: String,
  buttons: Vec<DialogButton>,
  on_cancel: Callback<()>,
  #[prop(default)] content: Option<View>,
  #[prop(default)] icon: Option<dovetail_image::Icon>,
) -> View {
  let t = theme();
  let DialogLook { background: surface, scrim, radius } = t.dialog_look();
  let backdrop: View = Element::new(ElementKind::Box)
    .style(Style {
      layer: Some(Layer::Fill),
      background: scrim,
      ..Style::default()
    })
    // A click outside the box does nothing.
    .on_press(Callback::new(|()| {}))
    .into();
  let heading: View = Element::new(ElementKind::Box)
    .style(Style {
      font_size: Some(t.text.title.size),
      font_weight: Some(t.text.title.weight),
      wrap: Some(true),
      ..Style::default()
    })
    .role(Role::Heading)
    .children([crate::with_icon(
      icon,
      title.clone(),
      t.spacing.of(2.0),
    )])
    .into();
  let mut children = vec![heading];
  if !message.is_empty() {
    children.push(
      Element::new(ElementKind::Box)
        .style(Style { wrap: Some(true), ..Style::default() })
        .role(Role::Label)
        .children([View::text(message)])
        .into(),
    );
  }
  if let Some(content) = content {
    children.push(content);
  }
  let row: Vec<View> = buttons
    .into_iter()
    .enumerate()
    .map(|(i, b)| ui! { DialogAction { button: b, first: i == 0 } })
    .collect();
  children.push(
    Element::new(ElementKind::Row)
      .style(Style {
        gap: t.spacing.of(2.0),
        justify: Justify::End,
        width: Length::Fill,
        ..Style::default()
      })
      .children(row)
      .into(),
  );
  let keys = KeyHandler::new(move |event| {
    if event.key == KeyCode::Named(NamedKey::Escape) {
      on_cancel.call(());
      true
    } else {
      false
    }
  });
  let panel: View = Element::new(ElementKind::Column)
    .style(Style {
      layer: Some(Layer::TopCentre(120.0)),
      modal: true,
      min_width: 320.0,
      max_width: 520.0,
      padding: dovetail::Edges::all(t.spacing.of(4.5)),
      gap: t.spacing.of(3.0),
      align: Align::Stretch,
      background: surface,
      border: t.elevation_look(Elevation::Dialog).border,
      shadow: t.elevation_look(Elevation::Dialog).shadow,
      radius: radius.into(),
      text_color: Some(t.colors.on_surface),
      font_size: Some(t.text.body.size),
      font_weight: Some(t.text.body.weight),
      ..Style::default()
    })
    .role(Role::Dialog)
    .label(title)
    .on_key(keys)
    // Clicks inside the box do not reach the backdrop.
    .on_press(Callback::new(|()| {}))
    .children(children)
    .into();
  View::fragment([backdrop, panel])
}

/// A dialog button. The first one is filled and takes focus; the others
/// are outlined. Each is lit under the pointer and deeper while pressed
/// (M32).
#[component]
fn DialogAction(
  button: DialogButton,
  first: bool,
) -> View {
  let t = theme();
  let kind = if first {
    ButtonKind::Filled
  } else {
    ButtonKind::Outlined
  };
  let ButtonLook {
    background,
    text: ink,
    radius,
    padding,
    hover,
    pressed,
    border,
  } = t.button_look_of(kind);
  let state = crate::press::use_button_state(true);
  let element = Element::new(ElementKind::Row)
    .style(Style {
      padding,
      min_height: t.sizes().control,
      align: Align::Center,
      justify: Justify::Center,
      background: state.fill(background, hover, pressed),
      border: Border {
        width: if first { 0.0 } else { 1.0 },
        color: border,
      },
      radius: radius.into(),
      text_color: Some(ink),
      font_size: Some(t.text.label.size),
      font_weight: Some(t.text.label.weight),
      ..Style::default()
    })
    .role(Role::Button)
    .focusable(true)
    .autofocus(first)
    .on_press(button.on_click)
    .children([View::text(button.text)]);
  state.watch(element).into()
}
