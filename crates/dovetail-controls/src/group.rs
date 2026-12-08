//! Toggle buttons and button groups (M25, D0030).

use dovetail::Animate;
use dovetail::{
  Align, Axis, Border, Callback, CheckState, Color, Edges, Element,
  ElementKind, FocusTarget, Justify, KeyCode, KeyHandler, NamedKey, Role,
  Style, View, current_component, use_animated, use_state,
};
use dovetail_macros::component;
use dovetail_theme::DisabledLook;
use dovetail_theme::{GroupLook, theme};

/// What a button shows: text, an icon, or both. With only an icon, the
/// `label` names it for assistive tools.
fn face(
  text: &str,
  icon: Option<&dovetail_image::Icon>,
  label: &str,
  gap: f32,
) -> View {
  match (icon, text.is_empty()) {
    (Some(icon), true) => icon
      .picture()
      .label(if label.is_empty() { text } else { label })
      .into(),
    (Some(icon), false) => Element::new(ElementKind::Row)
      .style(Style {
        gap,
        align: Align::Center,
        ..Style::default()
      })
      .children([
        icon.picture().into(),
        View::text(text.to_owned()),
      ])
      .into(),
    (None, _) => View::text(text.to_owned()),
  }
}

/// The fill and ink of a button that is `pressed` of the way in, from 0
/// to 1, mixed from the theme's colours.
fn pressed_colours(
  look: &GroupLook,
  pressed: f32,
  enabled: bool,
) -> (Color, Color) {
  if !enabled {
    let DisabledLook { background: fill, text: ink } = theme().disabled_look();
    return (Color { a: fill.a * pressed, ..fill }, ink);
  }
  let clear = Color { a: 0.0, ..look.pressed };
  (
    clear.animate(&look.pressed, pressed),
    look.text.animate(&look.pressed_text, pressed),
  )
}

/// A button that stays pressed until it is pressed again (M25). Pressing
/// it, or Space or Enter while it has focus, calls `on_change` with the new
/// state; the component that owns it updates `value`, which takes a
/// [`CheckState`] or a `bool`. A [`CheckState::Mixed`] button, on for part
/// of what it applies to (M26), is shown half pressed.
///
/// It shows `text`, an `icon`, or both. With only an icon, `label` names
/// it. Assistive tools read it as a toggle button that is pressed or not.
#[component]
pub fn ToggleButton(
  #[prop(into)] value: CheckState,
  #[prop(default = Callback::new(|_: bool| {}))] on_change: Callback<bool>,
  #[prop(into, default = "")] text: String,
  #[prop(default)] icon: Option<dovetail_image::Icon>,
  #[prop(into, default = "")] label: String,
  #[prop(default = true)] enabled: bool,
) -> View {
  let on = value.is_on();
  let mixed = value.is_mixed();
  let t = theme();
  let look = t.group_look();
  let target = if on {
    1.0f32
  } else if mixed {
    0.5
  } else {
    0.0
  };
  let pressed = use_animated(target, t.motion.short());
  let (fill, ink) = pressed_colours(&look, pressed, enabled);
  // Lit under the pointer and deeper while pressed (M32).
  let state = crate::press::use_button_state(enabled);
  let fill = if enabled { state.fill_over(fill) } else { fill };
  let pad = t.spacing.of(1.5);
  let button = Element::new(ElementKind::Box)
    .style(Style {
      padding: if text.is_empty() {
        Edges::all(pad)
      } else {
        Edges::xy(t.spacing.of(2.5), pad)
      },
      radius: look.radius.into(),
      background: fill,
      border: Border { width: 1.0, color: look.border },
      text_color: Some(ink),
      font_size: Some(t.text.label.size),
      font_weight: Some(t.text.label.weight),
      ..Style::default()
    })
    .role(Role::Button)
    .toggled(on)
    .mixed(mixed && !on)
    .children([face(
      &text,
      icon.as_ref(),
      &label,
      t.spacing.of(1.5),
    )]);
  let button = if label.is_empty() {
    button
  } else {
    button.label(label)
  };
  if enabled {
    state
      .watch(button)
      .focusable(true)
      .on_press(Callback::new(move |()| on_change.call(!on)))
      .into()
  } else {
    button.disabled(true).into()
  }
}

/// How many buttons of a [`ButtonGroup`] can be chosen (M25).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choose {
  /// One at a time, as a text editor's alignment buttons: a segmented
  /// control. The arrow keys move the choice. The default.
  #[default]
  One,
  /// Any number, each on or off, as bold, italic and underline.
  Many,
  /// None: the buttons are plain buttons, joined.
  Plain,
}

/// One button of a [`ButtonGroup`]. The default is an enabled button
/// with no text or icon.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupButton {
  /// Its text. Leave it empty for an icon only.
  pub text: String,
  /// Its icon.
  pub icon: Option<dovetail_image::Icon>,
  /// Its name for assistive tools, when it has only an icon.
  pub label: String,
  /// It can be pressed: true unless [`GroupButton::enabled`] says not.
  pub enabled: bool,
  /// It is on for part of what it applies to (M26), shown half pressed.
  pub mixed: bool,
}

impl Default for GroupButton {
  fn default() -> Self {
    GroupButton {
      text: String::new(),
      icon: None,
      label: String::new(),
      enabled: true,
      mixed: false,
    }
  }
}

impl GroupButton {
  /// A button with text.
  pub fn text(text: impl Into<String>) -> GroupButton {
    GroupButton {
      text: text.into(),
      ..GroupButton::default()
    }
  }

  /// A button with only an icon, named `label`.
  pub fn icon(
    icon: dovetail_image::Icon,
    label: impl Into<String>,
  ) -> GroupButton {
    GroupButton {
      icon: Some(icon),
      label: label.into(),
      ..GroupButton::default()
    }
  }

  /// The same button, mixed or not (M26).
  pub fn mixed(
    mut self,
    mixed: bool,
  ) -> GroupButton {
    self.mixed = mixed;
    self
  }

  /// The same button, enabled or not.
  pub fn enabled(
    mut self,
    enabled: bool,
  ) -> GroupButton {
    self.enabled = enabled;
    self
  }
}

/// Buttons joined side by side, or one above the other with `axis: Axis::Vertical`
/// (M25). Pressing one calls `on_press` with its place; the component that
/// owns the choice updates `selected`, the places of the buttons shown
/// pressed.
///
/// With [`Choose::One`] it is a segmented control: one Tab stop, the
/// selected button, and the arrow keys, Home and End move the choice. With
/// [`Choose::Many`] or [`Choose::Plain`] it is still one Tab stop; the arrow
/// keys move focus, and Space or Enter presses. `label` names the group.
#[component]
pub fn ButtonGroup(
  buttons: Vec<GroupButton>,
  #[prop(default)] selected: Vec<usize>,
  #[prop(default = Callback::new(|_: usize| {}))] on_press: Callback<usize>,
  #[prop(default)] choose: Choose,
  #[prop(default)] axis: Axis,
  #[prop(into, default = "")] label: String,
) -> View {
  let t = theme();
  let look = t.group_look();
  let count = buttons.len();
  let owner = current_component();
  let target = move |i: usize| {
    FocusTarget::named(&format!("dovetail.group.{owner:?}.{i}"))
  };
  // The button the keyboard is on, for groups whose choice is not the
  // Tab stop.
  let at = use_state(|| None::<usize>);
  let enabled_at: Vec<bool> = buttons.iter().map(|b| b.enabled).collect();
  let tab_stop = match choose {
    Choose::One => selected.first().copied(),
    _ => at.get(),
  }
  .filter(|&i| i < count && enabled_at[i])
  .or_else(|| enabled_at.iter().position(|&e| e));
  let pad = t.spacing.of(1.5);
  let row: Vec<View> = buttons
    .iter()
    .enumerate()
    .map(|(i, b)| {
      let on = selected.contains(&i);
      let view = View::component::<GroupSegment>(GroupSegmentProps {
        button: b.clone(),
        on,
        stateful: choose != Choose::Plain,
        radio: choose == Choose::One,
        target: target(i),
        tab_stop: tab_stop == Some(i),
        radius: (look.radius - 2.0).max(0.0),
        pad,
        on_press: {
          let on_press = on_press.clone();
          Callback::new(move |()| {
            // The pressed button becomes the Tab stop. (Set on press, not
            // on focus: a change between press and release would lose the
            // click.) Focus is asked for first, so what the press does can
            // send focus elsewhere, as a formatting command sends it back
            // to its editor (M26).
            at.set(Some(i));
            target(i).focus();
            on_press.call(i);
          })
        },
      });
      view.keyed(i as u64)
    })
    .collect();
  // Left and Right swap right to left (M22).
  let direction = dovetail_locale::layout_direction();
  let keys = KeyHandler::new(move |event| {
    let event = &dovetail_locale::mirror_key(event, direction);
    if count == 0 {
      return false;
    }
    let from = match choose {
      Choose::One => selected.first().copied(),
      _ => at.get(),
    }
    .unwrap_or(0);
    let forward = if axis == Axis::Vertical {
      NamedKey::ArrowDown
    } else {
      NamedKey::ArrowRight
    };
    let back = if axis == Axis::Vertical {
      NamedKey::ArrowUp
    } else {
      NamedKey::ArrowLeft
    };
    let step = |dir: isize| {
      (1..=count)
        .map(|k| {
          (from as isize + dir * k as isize).rem_euclid(count as isize) as usize
        })
        .find(|&i| enabled_at[i])
    };
    let next = match &event.key {
      KeyCode::Named(k) if *k == forward => step(1),
      KeyCode::Named(k) if *k == back => step(-1),
      KeyCode::Named(NamedKey::Home) => enabled_at.iter().position(|&e| e),
      KeyCode::Named(NamedKey::End) => enabled_at.iter().rposition(|&e| e),
      _ => return false,
    };
    if let Some(i) = next {
      if choose == Choose::One {
        on_press.call(i);
      }
      // With the arrow keys focus stays in the group, after anything the
      // press asked for.
      at.set(Some(i));
      target(i).focus();
    }
    true
  });
  Element::new(if axis == Axis::Vertical {
    ElementKind::Column
  } else {
    ElementKind::Row
  })
  .style(Style {
    padding: Edges::all(2.0),
    gap: 2.0,
    align: Align::Stretch,
    background: look.background,
    border: Border { width: 1.0, color: look.border },
    radius: look.radius.into(),
    ..Style::default()
  })
  .role(if choose == Choose::One {
    Role::RadioGroup
  } else {
    Role::Group
  })
  .label(label)
  .on_key(keys)
  .children(row)
  .into()
}

/// One button of a group, a component of its own so its press animates.
#[component]
fn GroupSegment(
  button: GroupButton,
  on: bool,
  stateful: bool,
  radio: bool,
  target: FocusTarget,
  tab_stop: bool,
  radius: f32,
  pad: f32,
  on_press: Callback<()>,
) -> View {
  let t = theme();
  let look = t.group_look();
  let shown = if on {
    1.0f32
  } else if button.mixed {
    0.5
  } else {
    0.0
  };
  let pressed = use_animated(shown, t.motion.short());
  let (fill, ink) = pressed_colours(&look, pressed, button.enabled);
  // Lit under the pointer and deeper while pressed (M32).
  let state = crate::press::use_button_state(button.enabled);
  let fill = if button.enabled {
    state.fill_over(fill)
  } else {
    fill
  };
  let mut e = Element::new(ElementKind::Row)
    .style(Style {
      padding: if button.text.is_empty() {
        Edges::all(pad)
      } else {
        Edges::xy(t.spacing.of(2.5), pad)
      },
      radius: radius.into(),
      align: Align::Center,
      justify: Justify::Center,
      background: fill,
      text_color: Some(ink),
      font_size: Some(t.text.label.size),
      font_weight: Some(t.text.label.weight),
      ..Style::default()
    })
    .role(if radio {
      Role::RadioButton
    } else {
      Role::Button
    })
    .focus_target(target)
    .children([face(
      &button.text,
      button.icon.as_ref(),
      &button.label,
      t.spacing.of(1.5),
    )]);
  if !button.label.is_empty() {
    e = e.label(button.label.clone());
  }
  if stateful {
    e = e.toggled(on).mixed(button.mixed && !on);
  }
  if button.enabled {
    state
      .watch(e)
      .focusable(tab_stop)
      .on_press(on_press)
      .into()
  } else {
    e.disabled(true).into()
  }
}
