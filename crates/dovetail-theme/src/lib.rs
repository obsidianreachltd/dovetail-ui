//! Themes for Dovetail UI (M14, D0019), as in Flutter.
//!
//! - [`ThemeData`] holds a theme: a [`ColorScheme`], a [`TextTheme`],
//!   [`Shapes`], [`Spacing`], [`Density`], [`Elevation`], the look of each kind of control, and
//!   [`Extensions`] an application adds for its own widgets.
//! - [`ColorScheme::from_seed`] makes the colours from one seed colour,
//!   with tonal palettes in OKLCH. Text always has WCAG AA contrast.
//! - The [`Theme`] component gives a theme to everything inside it. The
//!   outermost one also fills the window with the theme's background, sets
//!   the text colour, size and weight, and tells the window its colours.
//! - [`theme()`] reads the nearest theme while a component builds, and
//!   builds the component again when it changes, as Flutter's
//!   `Theme.of(context)`.
//!
//! Every built-in control reads the theme. Without a [`Theme`], they use
//! [`ThemeData::light`].
//!
//! A theme made from a green seed colour, read by a component inside it:
//!
//! ```
//! # extern crate dovetail_core as dovetail;
//! use dovetail::{Color, Tree, View};
//! use dovetail_macros::{component, ui};
//! use dovetail_theme::{Brightness, Theme, ThemeData, ThemeMode, theme};
//! # thread_local! {
//! #   static SEEN: std::cell::Cell<Option<Color>> = const { std::cell::Cell::new(None) };
//! # }
//!
//! fn green() -> ThemeData {
//!   ThemeData::from_seed(Color::hex(0x40a02b), Brightness::Light)
//! }
//!
//! /// Reads the theme, as every control does.
//! #[component]
//! fn Swatch() -> View {
//!   let primary = theme().colors.primary;
//! #   SEEN.set(Some(primary));
//!   View::Empty
//! }
//!
//! #[component]
//! fn App() -> View {
//!   ui! { Theme { data: green(), mode: ThemeMode::Light, Swatch {} } }
//! }
//!
//! let mut tree = Tree::new();
//! tree.mount(ui! { App {} });
//! assert_eq!(SEEN.get(), Some(green().colors.primary));
//! ```

// The macros refer to the core as `::dovetail`.
extern crate dovetail_core as dovetail;

pub mod color;
mod data;
mod names;
mod scheme;

pub use data::{
  ButtonKind, ButtonLook, ButtonTheme, CalendarLook, CalendarTheme, CheckLook,
  CheckTheme, ColourPickerLook, ColourPickerTheme, Density, DialogLook,
  DialogTheme, DisabledLook, DockLook, DockTheme, Elevation, ElevationLook,
  ElevationTheme, Extensions, FocusRingTheme, GroupLook, GroupTheme,
  Interaction, MenuLook, MenuTheme, Motion, PlainButtonLook, PlainButtonTheme,
  RichTextLook, RichTextTheme, RowLook, RowTheme, Shapes, Sizes, SliderLook,
  SliderTheme, Spacing, StateLayers, TabLook, TabTheme, TextFieldLook,
  TextFieldTheme, TextStyle, TextTheme, ThemeData, ToggleLook, ToggleTheme,
  TooltipLook, TooltipTheme,
};
use std::cell::RefCell;
use std::rc::Rc;

pub use names::ParseChoiceError;
pub use scheme::{Brightness, ColorScheme, DOVETAIL_BLUE, TEXT_CONTRAST};

use dovetail::{
  Align, Children, Element, ElementKind, Signal, Style, View, WindowStyle,
  provide_context, system_appearance, text_scale, use_animated, use_context,
  use_state,
};
use dovetail_macros::component;

/// Which of a [`Theme`]'s themes to show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
  /// The dark theme while the system is dark, and the high-contrast form
  /// of the theme while the system asks for high contrast. The default.
  #[default]
  System,
  /// Always the light theme.
  Light,
  /// Always the dark theme.
  Dark,
}

/// What a [`Theme`] provides: the theme, as a signal, so the components
/// that read it are built again when it changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeSignal(pub Signal<ThemeData>);

/// The theme of the component that is building: the nearest [`Theme`]
/// around it, or [`ThemeData::light`] when there is none. The component is
/// built again when that theme changes.
///
/// With no [`Theme`], its text styles follow the system's text size, as
/// the outermost `Theme`'s do.
///
/// A card that takes its colour, corners and padding from the theme:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Children, Element, ElementKind, Style, Tree, View};
/// use dovetail_macros::{component, ui};
/// use dovetail_theme::{ThemeData, theme};
///
/// #[component]
/// fn Card(children: Children) -> View {
///   let t = theme();
///   Element::new(ElementKind::Box)
///     .style(Style {
///       background: t.colors.surface_container_high,
///       radius: t.shapes.medium.into(),
///       padding: t.spacing.of(2.0).into(),
///       ..Style::default()
///     })
///     .children(children)
///     .into()
/// }
///
/// let mut tree = Tree::new();
/// tree.mount(ui! { Card { "Hello" } });
/// let card = tree.output(tree.root().unwrap());
/// let Some(View::Element(card)) = card else { panic!("a card") };
/// let light = ThemeData::light().colors;
/// assert_eq!(card.style.background, light.surface_container_high);
/// ```
pub fn theme() -> ThemeData {
  match use_context::<ThemeSignal>() {
    Some(ThemeSignal(signal)) => signal.get(),
    None => {
      let mut light = with_chosen_density(ThemeData::light());
      let scale = text_scale();
      if scale != 1.0 {
        light.text = light.text.scaled(scale);
      }
      light
    },
  }
}

/// The theme `data` and `dark` give in `mode`, for the system's
/// appearance now.
pub fn choose(
  data: &ThemeData,
  dark: Option<&ThemeData>,
  mode: ThemeMode,
) -> ThemeData {
  match mode {
    ThemeMode::Light => data.clone(),
    ThemeMode::Dark => dark.unwrap_or(data).clone(),
    ThemeMode::System => {
      let system = system_appearance();
      let chosen = if system.dark {
        dark.unwrap_or(data)
      } else {
        data
      };
      if system.high_contrast {
        chosen.clone().high_contrast()
      } else {
        chosen.clone()
      }
    },
  }
}

/// The density `DOVETAIL_DENSITY` chooses for this run, `comfortable` or
/// `compact` (M35), or `None` when it is not set or not known. It lets a
/// developer, or a test run, see an application at each density without
/// changing the application. The outermost [`Theme`] applies it, in place
/// of the density the application gives its theme.
pub fn chosen_density() -> Option<Density> {
  thread_local! {
    static CHOSEN: Option<Density> =
      parse_density(std::env::var("DOVETAIL_DENSITY").ok().as_deref());
  }
  CHOSEN.with(|c| *c)
}

/// `theme` at the [`chosen_density`], or as it is.
fn with_chosen_density(theme: ThemeData) -> ThemeData {
  match chosen_density() {
    Some(density) => theme.with_density(density),
    None => theme,
  }
}

fn parse_density(chosen: Option<&str>) -> Option<Density> {
  chosen?.trim().parse().ok()
}

/// How the window looks under `theme`.
pub fn window_style(theme: &ThemeData) -> WindowStyle {
  let c = &theme.colors;
  let (focus_ring, focus_ring_width, focus_ring_gap) = theme.focus_ring_look();
  WindowStyle {
    background: c.surface,
    focus_ring,
    focus_ring_width,
    focus_ring_gap,
    selection: c.selection,
    selection_idle: c.surface_container_highest,
    dark: theme.is_dark(),
    scrollbar_thumb: c.outline,
    scrollbar_track: c.surface_container_high,
  }
}

/// Gives a theme to everything inside it, as Flutter's `Theme`.
///
/// - `data` is the theme, and `dark` the one to show while the system is
///   dark (see [`ThemeMode`]).
/// - Inside another `Theme`, it overrides the theme for its children, and
///   adds nothing to the layout: build `data` from [`theme()`] to change
///   only part of it. The system's high contrast is applied only by the
///   outermost `Theme`, so a theme built from [`theme()`] has it already.
/// - The outermost `Theme` also paints the theme's background, gives its body text style and colour to the text
///   inside, and tells the window its colours and whether it is dark. As
///   a window's root, it fills the window; anywhere else, it is as large
///   as what is inside it.
/// - The outermost `Theme` multiplies its text styles by the system's text
///   size, [`text_scale`] (M18), so the text of
///   every control grows with it. Like high contrast, it is applied once:
///   a nested theme built from [`theme()`] has it already. A size an
///   application gives text itself is not scaled.
/// - The outermost `Theme` fades its colours from one theme to the next,
///   over the theme's medium [`Motion`] time, unless less motion is set.
///
/// The dark theme always, whatever the system shows, painted behind the
/// window's content:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Tree, View};
/// use dovetail_macros::{component, ui};
/// use dovetail_theme::{Theme, ThemeData, ThemeMode};
///
/// #[component]
/// fn App() -> View {
///   ui! {
///     Theme {
///       data: ThemeData::light(),
///       dark: Some(ThemeData::dark()),
///       mode: ThemeMode::Dark,
///       "Hello"
///     }
///   }
/// }
///
/// let mut tree = Tree::new();
/// tree.mount(ui! { App {} });
/// let theme = tree.children(tree.root().unwrap())[0];
/// let Some(View::Element(window)) = tree.output(theme) else { panic!() };
/// assert_eq!(window.style.background, ThemeData::dark().colors.surface);
/// ```
#[component]
pub fn Theme(
  data: ThemeData,
  #[prop(default)] dark: Option<ThemeData>,
  #[prop(default)] mode: ThemeMode,
  children: Children,
) -> View {
  // Outermost when no theme is around it on the first build, before this
  // one provides its own.
  let outermost = use_state(|| use_context::<ThemeSignal>().is_none()).get();
  let chosen = if outermost {
    let mut chosen = with_chosen_density(choose(&data, dark.as_ref(), mode));
    let scale = text_scale();
    if scale != 1.0 {
      chosen.text = chosen.text.scaled(scale);
    }
    // The colours fade from one theme to the next (M18).
    let transition = chosen.motion.medium();
    chosen.colors = use_animated(chosen.colors, transition);
    chosen
  } else {
    // A nested theme is built from the one around it, which already
    // follows the system's high contrast: it is not applied twice.
    let dark_now = match mode {
      ThemeMode::Light => false,
      ThemeMode::Dark => true,
      ThemeMode::System => system_appearance().dark,
    };
    match (&dark, dark_now) {
      (Some(d), true) => d.clone(),
      _ => data.clone(),
    }
  };
  let signal = use_state(|| chosen.clone());
  // The theme last given, kept apart from the signal so that this
  // component does not read it: while the colours fade, each build gives a
  // new theme, which must build the readers again but not this.
  let given = use_state(|| Rc::new(RefCell::new(chosen.clone()))).get();
  if *given.borrow() != chosen {
    *given.borrow_mut() = chosen.clone();
    signal.set(chosen.clone());
  }
  provide_context(ThemeSignal(signal));
  if !outermost {
    return View::fragment(children);
  }
  let c = &chosen.colors;
  // No size of its own: a window's root fills the window anyway, and a
  // theme that only recolours a part must not stretch it.
  Element::new(ElementKind::Stack)
    .style(Style {
      align: Align::Stretch,
      background: c.surface,
      text_color: Some(c.on_surface),
      font_size: Some(chosen.text.body.size),
      font_weight: Some(chosen.text.body.weight),
      ..Style::default()
    })
    .window_style(window_style(&chosen))
    .children(children)
    .into()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_density_chosen_for_a_run_is_read_in_any_case() {
    assert_eq!(parse_density(Some("compact")), Some(Density::Compact));
    assert_eq!(
      parse_density(Some(" Comfortable ")),
      Some(Density::Comfortable)
    );
    assert_eq!(parse_density(Some("tiny")), None);
    assert_eq!(parse_density(None), None);
  }
}
