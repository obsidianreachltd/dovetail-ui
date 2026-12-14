//! Colour schemes: named colour roles, made from one seed colour with
//! tonal palettes in OKLCH (M14, D0019), as Flutter's
//! `ColorScheme.fromSeed` makes them with Material's HCT.

use dovetail::{Animate, Color};

use crate::color::{Oklch, contrast, tone};

/// Light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Brightness {
  /// Dark text on light backgrounds.
  #[default]
  Light,
  /// Light text on dark backgrounds.
  Dark,
}

/// Dovetail's own clear blue: the seed of the default themes (D0043).
pub const DOVETAIL_BLUE: Color = Color::hex(0x2f6fdf);

/// The least contrast text has with its background: WCAG AA.
pub const TEXT_CONTRAST: f32 = 4.5;

/// The colours of a theme, by role. Each `on_` colour is for text and
/// icons on the colour of the same name.
///
/// A scheme from an orange seed colour. Its text can be read on every
/// background it is for:
///
/// ```
/// use dovetail_core::Color;
/// use dovetail_theme::color::contrast;
/// use dovetail_theme::{Brightness, ColorScheme, TEXT_CONTRAST};
///
/// let scheme = ColorScheme::from_seed(Color::hex(0xdf8e1d), Brightness::Light);
/// for (name, text, background) in scheme.text_pairs() {
///   assert!(contrast(text, background) >= TEXT_CONTRAST, "{name}");
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorScheme {
  /// Light or dark.
  pub brightness: Brightness,
  /// The main colour: filled buttons, switches that are on, focus.
  pub primary: Color,
  /// Text on `primary`.
  pub on_primary: Color,
  /// A softer primary: highlighted menu items, chosen rows.
  pub primary_container: Color,
  /// Text on `primary_container`.
  pub on_primary_container: Color,
  /// A quiet colour for less important filled things.
  pub secondary_container: Color,
  /// Text on `secondary_container`.
  pub on_secondary_container: Color,
  /// The window's background.
  pub surface: Color,
  /// Text on `surface` and the surface containers.
  pub on_surface: Color,
  /// Quieter text on `surface`, such as hints.
  pub on_surface_variant: Color,
  /// A surface a little apart from the background, such as a menu.
  pub surface_container_low: Color,
  /// Bars: menu bars, tab bars.
  pub surface_container: Color,
  /// Raised surfaces, such as dialogs.
  pub surface_container_high: Color,
  /// The most raised surfaces, such as chosen tabs and tracks.
  pub surface_container_highest: Color,
  /// Borders that must be seen, such as a text field's.
  pub outline: Color,
  /// Borders and lines that only separate.
  pub outline_variant: Color,
  /// Errors.
  pub error: Color,
  /// Text on `error`.
  pub on_error: Color,
  /// Selected text in the window in front.
  pub selection: Color,
  /// What darkens the window behind a dialog.
  pub scrim: Color,
}

/// A scheme fades colour by colour, in linear light, when a theme changes
/// (M18). It is dark or light as soon as it starts to turn.
impl Animate for ColorScheme {
  fn animate(
    &self,
    to: &Self,
    t: f32,
  ) -> Self {
    ColorScheme {
      brightness: to.brightness,
      primary: self.primary.animate(&to.primary, t),
      on_primary: self.on_primary.animate(&to.on_primary, t),
      primary_container: self
        .primary_container
        .animate(&to.primary_container, t),
      on_primary_container: self
        .on_primary_container
        .animate(&to.on_primary_container, t),
      secondary_container: self
        .secondary_container
        .animate(&to.secondary_container, t),
      on_secondary_container: self
        .on_secondary_container
        .animate(&to.on_secondary_container, t),
      surface: self.surface.animate(&to.surface, t),
      on_surface: self.on_surface.animate(&to.on_surface, t),
      on_surface_variant: self
        .on_surface_variant
        .animate(&to.on_surface_variant, t),
      surface_container_low: self
        .surface_container_low
        .animate(&to.surface_container_low, t),
      surface_container: self
        .surface_container
        .animate(&to.surface_container, t),
      surface_container_high: self
        .surface_container_high
        .animate(&to.surface_container_high, t),
      surface_container_highest: self
        .surface_container_highest
        .animate(&to.surface_container_highest, t),
      outline: self.outline.animate(&to.outline, t),
      outline_variant: self
        .outline_variant
        .animate(&to.outline_variant, t),
      error: self.error.animate(&to.error, t),
      on_error: self.on_error.animate(&to.on_error, t),
      selection: self.selection.animate(&to.selection, t),
      scrim: self.scrim.animate(&to.scrim, t),
    }
  }
}

/// One palette: a hue and chroma whose tones the roles take.
#[derive(Clone, Copy)]
struct Palette {
  hue: f32,
  chroma: f32,
}

impl Palette {
  fn at(
    self,
    t: f32,
  ) -> Color {
    tone(self.hue, self.chroma, t)
  }
}

/// The tone of `fg` moved away from `bg` until it has `TEXT_CONTRAST`
/// with it.
fn readable(
  palette: Palette,
  mut t: f32,
  bg: Color,
  darker: bool,
) -> Color {
  let mut c = palette.at(t);
  while contrast(c, bg) < TEXT_CONTRAST && (0.0..=100.0).contains(&t) {
    t += if darker { -1.0 } else { 1.0 };
    c = palette.at(t.clamp(0.0, 100.0));
  }
  c
}

impl ColorScheme {
  /// A scheme whose primary colour has the hue of `seed`, as Flutter's
  /// `ColorScheme.fromSeed`. Every text colour has at least WCAG AA
  /// contrast (4.5 to 1) with the background it is for.
  pub fn from_seed(
    seed: Color,
    brightness: Brightness,
  ) -> ColorScheme {
    let s = Oklch::from_color(seed);
    // A grey seed has no hue: its neutrals stay grey.
    let hue = s.h;
    let colourful = s.c.clamp(0.0, 1.0);
    // Muted seeds stay muted, and grey ones grey; very colourful ones are
    // calmed so tones keep their hue.
    let primary_chroma = colourful.min(0.19);
    let primary = Palette { hue, chroma: primary_chroma };
    let secondary = Palette {
      hue,
      chroma: (colourful * 0.3).min(0.045),
    };
    // Neutrals take a little of the seed's hue, so greys are not dead
    // (M35).
    let neutral = Palette {
      hue,
      chroma: (colourful * 0.15).min(0.008),
    };
    let variant = Palette {
      hue,
      chroma: (colourful * 0.12).min(0.02),
    };
    let red = Palette { hue: 27.0, chroma: 0.19 };
    let dark = brightness == Brightness::Dark;
    // Tones of each role, light and dark, as in Material 3. M35 made the
    // light surfaces closer together, so bars and panels are quieter, and
    // the dark ones less black, as in VS Code and the JetBrains IDEs.
    let pick =
      |light: f32, dark_tone: f32| if dark { dark_tone } else { light };

    let surface = neutral.at(pick(99.0, 11.0));
    let primary_c = primary.at(pick(40.0, 80.0));
    let primary_container = primary.at(pick(90.0, 30.0));
    let secondary_container = secondary.at(pick(90.0, 30.0));
    let error = red.at(pick(40.0, 80.0));
    let containers = [
      neutral.at(pick(97.0, 13.0)),
      neutral.at(pick(95.0, 16.0)),
      neutral.at(pick(93.0, 19.0)),
      neutral.at(pick(91.0, 23.0)),
    ];
    // Text is checked against the most raised surface it can sit on.
    let highest = containers[3];
    let on_surface = readable(neutral, pick(10.0, 90.0), highest, !dark);
    let on_surface_variant =
      readable(variant, pick(30.0, 80.0), highest, !dark);
    // Filled primary: dark text on it in dark themes, light in light.
    let on_primary = readable(primary, pick(100.0, 20.0), primary_c, dark);
    let primary_c = if contrast(on_primary, primary_c) < TEXT_CONTRAST {
      readable(primary, pick(40.0, 80.0), on_primary, !dark)
    } else {
      primary_c
    };
    ColorScheme {
      brightness,
      primary: primary_c,
      on_primary,
      primary_container,
      on_primary_container: readable(
        primary,
        pick(10.0, 90.0),
        primary_container,
        !dark,
      ),
      secondary_container,
      on_secondary_container: readable(
        secondary,
        pick(10.0, 90.0),
        secondary_container,
        !dark,
      ),
      surface,
      on_surface,
      on_surface_variant,
      surface_container_low: containers[0],
      surface_container: containers[1],
      surface_container_high: containers[2],
      surface_container_highest: highest,
      // Borders that must be seen keep 3 to 1 with the surface; lines
      // that only separate are faint (M35).
      outline: variant.at(pick(50.0, 60.0)),
      outline_variant: variant.at(pick(88.0, 25.0)),
      error,
      on_error: readable(red, pick(100.0, 20.0), error, dark),
      selection: primary.at(pick(85.0, 35.0)),
      scrim: Color {
        a: if dark { 0.5 } else { 0.25 },
        ..Color::BLACK
      },
    }
  }

  /// Like [`ColorScheme::from_seed`], but a light scheme keeps the seed
  /// itself as its primary colour, when text on it can be read, as
  /// Flutter's fidelity variant does. Dark schemes are the same as
  /// `from_seed`'s, as a dark seed would not stand out on them.
  pub fn from_seed_fidelity(
    seed: Color,
    brightness: Brightness,
  ) -> ColorScheme {
    let mut scheme = ColorScheme::from_seed(seed, brightness);
    if brightness == Brightness::Light
      && contrast(scheme.on_primary, seed) >= TEXT_CONTRAST
    {
      scheme.primary = seed;
    }
    scheme
  }

  /// The pairs of a text colour and each background it is for: what the
  /// contrast check covers.
  pub fn text_pairs(&self) -> Vec<(&'static str, Color, Color)> {
    let mut pairs = vec![
      ("on_primary on primary", self.on_primary, self.primary),
      (
        "on_primary_container on primary_container",
        self.on_primary_container,
        self.primary_container,
      ),
      (
        "on_secondary_container on secondary_container",
        self.on_secondary_container,
        self.secondary_container,
      ),
      ("on_error on error", self.on_error, self.error),
    ];
    for (name, bg) in [
      ("surface", self.surface),
      ("surface_container_low", self.surface_container_low),
      ("surface_container", self.surface_container),
      ("surface_container_high", self.surface_container_high),
      ("surface_container_highest", self.surface_container_highest),
      ("selection", self.selection),
    ] {
      pairs.push((name, self.on_surface, bg));
      if name != "selection" {
        pairs.push((name, self.on_surface_variant, bg));
      }
    }
    pairs
  }

  /// The same scheme with as much contrast as it can have, for people who
  /// ask their system for high contrast: text is black or white, and
  /// borders are as strong as text.
  pub fn high_contrast(mut self) -> ColorScheme {
    let dark = self.brightness == Brightness::Dark;
    let (ink, paper) = if dark {
      (Color::WHITE, Color::BLACK)
    } else {
      (Color::BLACK, Color::WHITE)
    };
    self.surface = paper;
    self.surface_container_low = paper;
    self.surface_container = paper;
    self.surface_container_high = paper;
    self.surface_container_highest = paper;
    self.on_surface = ink;
    self.on_surface_variant = ink;
    self.outline = ink;
    self.outline_variant = ink;
    // The primary colour, pushed until it has text contrast on the page,
    // and its text black or white.
    let p = Oklch::from_color(self.primary);
    let palette = Palette { hue: p.h, chroma: p.c };
    self.primary =
      readable(palette, if dark { 80.0 } else { 30.0 }, paper, !dark);
    self.on_primary = paper;
    self.primary_container = self.primary;
    self.on_primary_container = paper;
    self.secondary_container = paper;
    self.on_secondary_container = ink;
    self.selection = self.primary;
    self
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn check(scheme: &ColorScheme) -> Vec<String> {
    scheme
      .text_pairs()
      .into_iter()
      .filter_map(|(name, fg, bg)| {
        let ratio = contrast(fg, bg);
        if name == "selection" && scheme.selection == scheme.primary {
          // High contrast selects with the primary, under paper text.
          return None;
        }
        (ratio < TEXT_CONTRAST).then(|| format!("{name}: {ratio:.2}"))
      })
      .collect()
  }

  /// M14 "Done when" item 5: every seed, light and dark, gives text with
  /// at least WCAG AA contrast on the backgrounds it is for.
  #[test]
  fn schemes_from_many_seeds_have_readable_text() {
    let mut seeds = vec![
      DOVETAIL_BLUE,
      Color::BLACK,
      Color::WHITE,
    ];
    for hue in (0..360).step_by(15) {
      for (l, c) in [
        (0.55, 0.2),
        (0.75, 0.15),
        (0.35, 0.1),
        (0.6, 0.04),
      ] {
        seeds.push(Oklch { l, c, h: hue as f32 }.to_color());
      }
    }
    let mut failures = Vec::new();
    for seed in &seeds {
      for b in [Brightness::Light, Brightness::Dark] {
        let scheme = ColorScheme::from_seed(*seed, b);
        for f in check(&scheme) {
          failures.push(format!("{seed:?} {b:?} {f}"));
        }
        for f in check(&ColorScheme::from_seed_fidelity(*seed, b)) {
          failures.push(format!("{seed:?} {b:?} fidelity {f}"));
        }
        for f in check(&scheme.high_contrast()) {
          failures.push(format!("{seed:?} {b:?} high contrast {f}"));
        }
      }
    }
    assert!(
      failures.is_empty(),
      "{} of {} schemes fail:\n{}",
      failures.len(),
      seeds.len() * 4,
      failures.join("\n")
    );
  }

  /// M35 step 7: neutrals carry a little of the seed's hue, lines that
  /// only separate are faint, and borders that must be seen have 3 to 1
  /// with every surface, as WCAG asks of parts of controls.
  #[test]
  fn neutrals_are_tinted_lines_faint_and_borders_seen() {
    for b in [Brightness::Light, Brightness::Dark] {
      let s = ColorScheme::from_seed(DOVETAIL_BLUE, b);
      let surface = Oklch::from_color(s.surface);
      assert!(surface.c > 0.002 && surface.c < 0.02, "{b:?} {surface:?}");
      let faint = contrast(s.outline_variant, s.surface);
      assert!((1.1..2.0).contains(&faint), "{b:?} faint lines {faint:.2}");
      for bg in [
        s.surface,
        s.surface_container_low,
        s.surface_container,
        s.surface_container_high,
        s.surface_container_highest,
      ] {
        let seen = contrast(s.outline, bg);
        assert!(seen >= 3.0, "{b:?} borders {seen:.2}");
      }
    }
    let grey = ColorScheme::from_seed(Color::hex(0x808080), Brightness::Light);
    assert!(Oklch::from_color(grey.surface).c < 0.002, "grey stays grey");
  }

  #[test]
  fn the_default_light_scheme_keeps_its_seed() {
    let light =
      ColorScheme::from_seed_fidelity(DOVETAIL_BLUE, Brightness::Light);
    assert_eq!(light.primary, DOVETAIL_BLUE);
    assert!(contrast(light.on_primary, light.primary) >= TEXT_CONTRAST);
  }

  #[test]
  fn the_seed_sets_the_hue_and_dark_schemes_are_dark() {
    let light = ColorScheme::from_seed(DOVETAIL_BLUE, Brightness::Light);
    let dark = ColorScheme::from_seed(DOVETAIL_BLUE, Brightness::Dark);
    let hue = |c| Oklch::from_color(c).h;
    assert!((hue(light.primary) - hue(DOVETAIL_BLUE)).abs() < 3.0);
    assert!(crate::color::luminance(light.surface) > 0.8);
    assert!(crate::color::luminance(dark.surface) < 0.05);
    assert!(crate::color::luminance(dark.on_surface) > 0.6);
  }
}
