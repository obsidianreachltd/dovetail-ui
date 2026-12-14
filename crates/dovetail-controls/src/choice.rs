//! Check boxes and radio buttons (M15).

use dovetail::{
  Align, Binding, Border, Callback, CheckState, Color, Element, ElementKind,
  FocusTarget, Justify, KeyCode, KeyHandler, Length, NamedKey, Role, Style,
  View, current_component, use_animated,
};
use dovetail_macros::component;
use dovetail_theme::{CheckLook, DisabledLook};
use dovetail_theme::{ThemeData, theme};

/// A box and its label, side by side.
fn with_label(
  mark: View,
  label: &str,
  ink: Color,
) -> Vec<View> {
  let mut children = vec![mark];
  if !label.is_empty() {
    children.push(
      Element::new(ElementKind::Box)
        .style(Style {
          text_color: Some(ink),
          ..Style::default()
        })
        .children([View::text(label.to_owned())])
        .into(),
    );
  }
  children
}

/// The colour of a label: greyed out when the control cannot be used.
fn label_ink(
  t: &ThemeData,
  enabled: bool,
) -> Color {
  if enabled {
    t.colors.on_surface
  } else {
    t.disabled_look().text
  }
}

/// A box that is ticked or not. Clicking it, or Space while it has focus,
/// calls `on_change` with the new value; the component that owns the value
/// updates `value`, which takes a [`CheckState`] or a `bool`. With `bind`,
/// it shows a `bool` signal or setting and sets it itself, and needs
/// neither.
///
/// A [`CheckState::Mixed`] box shows a dash: what it stands for is partly
/// on, as a "select all" box over a list that is partly chosen. Clicking a
/// mixed box turns it on.
///
/// The fill and the tick fade in and out over the theme's short
/// [`Motion`](dovetail_theme::Motion) time, unless less motion is set
/// (M18).
///
/// This box is bound to a signal. Clicking it ticks it:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Role, View, use_state};
/// use dovetail_controls::CheckBox;
/// use dovetail_macros::{component, ui};
/// use dovetail_testing::{TestUi, role};
///
/// #[component]
/// fn Options() -> View {
///   let backup = use_state(|| false);
///   ui! { CheckBox { label: "Keep a backup", bind: backup } }
/// }
///
/// let mut ui = TestUi::new(ui! { Options {} });
/// let backup = role(Role::CheckBox).label("Keep a backup");
/// assert_eq!(ui.find(backup.clone()).is_on(), Some(false));
/// ui.click(backup.clone());
/// assert_eq!(ui.find(backup).is_on(), Some(true));
/// ```
#[component]
pub fn CheckBox(
  #[prop(into, default)] value: CheckState,
  #[prop(default = Callback::new(|_: bool| {}))] on_change: Callback<bool>,
  #[prop(into, default = "")] label: String,
  #[prop(default = true)] enabled: bool,
  #[prop(into, default)] bind: Binding<bool>,
) -> View {
  let (value, on_change) = match bind.get() {
    Some(_) => {
      let (on, changed) = crate::bound(&bind, false, on_change);
      (CheckState::from(on), changed)
    },
    None => (value, on_change),
  };
  let checked = value.is_on();
  let mixed = value.is_mixed();
  let t = theme();
  let size = t.sizes().mark;
  let CheckLook { on: on_fill, mark: mark_ink, border } = t.check_look();
  let DisabledLook { background: off_fill, text: off_ink } = t.disabled_look();
  let filled = checked || mixed;
  let solid = if enabled { on_fill } else { off_ink };
  let transition = t.motion.short();
  // How far in the fill and the tick are, from 0 to 1.
  let shown = use_animated(if filled { 1.0f32 } else { 0.0 }, transition);
  let tick =
    use_animated(if checked && !mixed { 1.0f32 } else { 0.0 }, transition);
  let fill = Color { a: solid.a * shown, ..solid };
  let mark: View = if mixed {
    Element::new(ElementKind::Box)
      .style(Style {
        width: Length::Fixed(size / 2.0),
        height: Length::Fixed(2.0),
        background: mark_ink,
        ..Style::default()
      })
      .into()
  } else if checked || tick > 0.0 {
    // Shown while it fades out, too.
    Element::new(ElementKind::Box)
      .style(Style {
        text_color: Some(if enabled { mark_ink } else { off_fill }),
        opacity: tick,
        ..Style::default()
      })
      .children([dovetail_image::icons::check()
        .picture()
        .size(size - 2.0)
        .into()])
      .into()
  } else {
    View::Empty
  };
  let square: View = Element::new(ElementKind::Row)
    .style(Style {
      width: Length::Fixed(size),
      height: Length::Fixed(size),
      radius: t.shapes.small.into(),
      background: fill,
      // The border fades as the fill comes in.
      border: Border {
        width: 1.5,
        color: Color {
          a: (if enabled { border } else { off_ink }).a * (1.0 - shown),
          ..if enabled { border } else { off_ink }
        },
      },
      align: Align::Center,
      justify: Justify::Center,
      ..Style::default()
    })
    .children([mark])
    .into();
  let row = Element::new(ElementKind::Row)
    .style(Style {
      gap: t.spacing.of(2.0),
      align: Align::Center,
      ..Style::default()
    })
    .role(Role::CheckBox)
    .label(label.clone())
    .toggled(checked)
    .mixed(mixed)
    .children(with_label(square, &label, label_ink(&t, enabled)));
  if enabled {
    row
      .focusable(true)
      .on_press(Callback::new(move |()| on_change.call(mixed || !checked)))
      .into()
  } else {
    row.disabled(true).into()
  }
}

/// A set of choices of which one is chosen, shown as round buttons one
/// below the other (or side by side, with `across`). Clicking one calls
/// `on_change` with its position; the component that owns the choice
/// updates `selected`.
///
/// Tab moves to the chosen button and on out of the group; the arrow keys
/// move the choice, and focus with it, as on every system. `label` names
/// the group for assistive tools.
#[component]
pub fn RadioGroup(
  options: Vec<String>,
  #[prop(default)] selected: Option<usize>,
  #[prop(default = Callback::new(|_: usize| {}))] on_change: Callback<usize>,
  #[prop(into, default = "")] label: String,
  #[prop(default = true)] enabled: bool,
  #[prop(default)] across: bool,
) -> View {
  let t = theme();
  let mark = t.sizes().mark;
  let CheckLook { on: on_fill, border, .. } = t.check_look();
  let DisabledLook { text: off_ink, .. } = t.disabled_look();
  let count = options.len();
  // Each button can be given focus by its place, for the arrow keys.
  let owner = current_component();
  let target = move |i: usize| {
    FocusTarget::named(&format!("dovetail.radio.{owner:?}.{i}"))
  };
  // Tab reaches the chosen button, or the first when none is chosen.
  let tab_stop = selected.unwrap_or(0);
  let buttons: Vec<View> = options
    .iter()
    .enumerate()
    .map(|(i, text)| {
      let on = selected == Some(i);
      let dot: View = if on {
        Element::new(ElementKind::Box)
          .style(Style {
            width: Length::Fixed(mark / 2.0),
            height: Length::Fixed(mark / 2.0),
            radius: t.shapes.full.into(),
            background: if enabled { on_fill } else { off_ink },
            ..Style::default()
          })
          .into()
      } else {
        View::Empty
      };
      let ring = if !enabled {
        off_ink
      } else if on {
        on_fill
      } else {
        border
      };
      let circle: View = Element::new(ElementKind::Row)
        .style(Style {
          width: Length::Fixed(mark),
          height: Length::Fixed(mark),
          radius: t.shapes.full.into(),
          border: Border { width: 1.5, color: ring },
          align: Align::Center,
          justify: Justify::Center,
          ..Style::default()
        })
        .children([dot])
        .into();
      let button = Element::new(ElementKind::Row)
        .style(Style {
          gap: t.spacing.of(2.0),
          align: Align::Center,
          ..Style::default()
        })
        .role(Role::RadioButton)
        .toggled(on)
        .focus_target(target(i))
        .children(with_label(circle, text, label_ink(&t, enabled)));
      if enabled {
        let on_change = on_change.clone();
        button
          .focusable(i == tab_stop)
          .on_press(Callback::new(move |()| {
            on_change.call(i);
            // The chosen button is the one that takes focus.
            target(i).focus();
          }))
          .into()
      } else {
        button.disabled(true).into()
      }
    })
    .collect();
  // Left and Right swap right to left (M22).
  let direction = dovetail_locale::layout_direction();
  let keys = KeyHandler::new(move |event| {
    let event = &dovetail_locale::mirror_key(event, direction);
    if !enabled || count == 0 {
      return false;
    }
    let at = selected.unwrap_or(0);
    let next = match &event.key {
      KeyCode::Named(NamedKey::ArrowDown | NamedKey::ArrowRight) => {
        (at + 1) % count
      },
      KeyCode::Named(NamedKey::ArrowUp | NamedKey::ArrowLeft) => {
        (at + count - 1) % count
      },
      KeyCode::Named(NamedKey::Home) => 0,
      KeyCode::Named(NamedKey::End) => count - 1,
      _ => return false,
    };
    on_change.call(next);
    target(next).focus();
    true
  });
  Element::new(if across {
    ElementKind::Row
  } else {
    ElementKind::Column
  })
  .style(Style {
    gap: t.spacing.of(if across { 4.0 } else { 2.0 }),
    ..Style::default()
  })
  .role(Role::RadioGroup)
  .label(label)
  .on_key(keys)
  .children(buttons)
  .into()
}
