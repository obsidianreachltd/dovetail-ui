//! Hover and pressed looks for buttons (M32).

use dovetail::{
  Animate, Callback, Color, Element, Signal, use_animated, use_state,
};
use dovetail_theme::{PlainButtonLook, theme};

/// Whether a button is under the pointer and pressed, for its looks. Made
/// while the button builds, with [`use_button_state`].
#[derive(Clone, Copy)]
pub(crate) struct ButtonState {
  hovered: Signal<bool>,
  pressed: Signal<bool>,
  /// How far the hover look has come, from 0 to 1.
  lit: f32,
}

/// The pointer's state over a button. A button that is not `enabled` is
/// neither lit nor pressed.
pub(crate) fn use_button_state(enabled: bool) -> ButtonState {
  let hovered = use_state(|| false);
  let pressed = use_state(|| false);
  // A button disabled while pressed is not told when the press ends.
  if !enabled && pressed.get() {
    pressed.set(false);
  }
  let on = enabled && hovered.get();
  let lit = use_animated(if on { 1.0f32 } else { 0.0 }, theme().motion.short());
  ButtonState { hovered, pressed, lit }
}

impl ButtonState {
  /// The fill: `pressed` at once while pressed, and otherwise `normal`
  /// mixed towards `hover` as the pointer comes onto it.
  pub(crate) fn fill(
    &self,
    normal: Color,
    hover: Color,
    pressed: Color,
  ) -> Color {
    // The ends exactly: mixing goes through linear light, and back.
    if self.pressed.get() {
      pressed
    } else if self.lit <= 0.0 {
      normal
    } else if self.lit >= 1.0 {
      hover
    } else {
      normal.animate(&hover, self.lit)
    }
  }

  /// The fill of a button whose own fill is `base`, such as a toggle
  /// button's: the theme's layers for a button with no fill, laid over it.
  pub(crate) fn fill_over(
    &self,
    base: Color,
  ) -> Color {
    let PlainButtonLook { hover, pressed, .. } = theme().plain_button_look();
    if self.pressed.get() {
      over(base, pressed)
    } else {
      over(base, Color { a: hover.a * self.lit, ..hover })
    }
  }

  /// Is the pointer over it?
  pub(crate) fn hovered(&self) -> bool {
    self.hovered.get()
  }

  /// `button`, told when the pointer comes onto it and when it is pressed.
  /// It must be the element with the press handler.
  pub(crate) fn watch(
    &self,
    button: Element,
  ) -> Element {
    let (hovered, pressed) = (self.hovered, self.pressed);
    button
      .on_hover(Callback::new(move |over| hovered.set(over)))
      .on_pressed(Callback::new(move |on| pressed.set(on)))
  }
}

/// `layer` laid over `base`, as the painter would draw one on the other.
fn over(
  base: Color,
  layer: Color,
) -> Color {
  if layer.a <= 0.0 {
    return base;
  }
  let a = layer.a + base.a * (1.0 - layer.a);
  let mix = |l: f32, b: f32| (l * layer.a + b * base.a * (1.0 - layer.a)) / a;
  Color {
    r: mix(layer.r, base.r),
    g: mix(layer.g, base.g),
    b: mix(layer.b, base.b),
    a,
  }
}
