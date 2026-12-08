//! The theme values M35 adds: elevation, state layers, the focus ring,
//! density, shapes and the `ui` text style (M35 step 6).

extern crate dovetail_core as dovetail;

use dovetail::{Color, FontWeight, Shadow};
use dovetail_theme::color::{luminance, with_alpha};
use dovetail_theme::{
  Density, Elevation, Interaction, ThemeData, window_style,
};

const RED: Color = Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };

#[test]
fn higher_levels_cast_larger_shadows_and_the_window_none() {
  for theme in [ThemeData::light(), ThemeData::dark()] {
    assert_eq!(theme.elevation_look(Elevation::Window).shadow, None);
    let shadows: Vec<Shadow> = [
      Elevation::Raised,
      Elevation::Floating,
      Elevation::Dialog,
    ]
    .map(|level| {
      theme
        .elevation_look(level)
        .shadow
        .expect("a shadow")
    })
    .into();
    for pair in shadows.windows(2) {
      assert!(pair[1].blur > pair[0].blur, "{pair:?}");
      assert!(pair[1].y > pair[0].y, "{pair:?}");
      assert!(pair[1].color.a > pair[0].color.a, "{pair:?}");
    }
  }
  // Shadows show less on dark colours, so a dark theme's are stronger.
  let shadow = |t: ThemeData| {
    t.elevation_look(Elevation::Floating)
      .shadow
      .unwrap()
      .color
      .a
  };
  assert!(shadow(ThemeData::dark()) > shadow(ThemeData::light()));
}

#[test]
fn in_a_dark_theme_higher_levels_are_lighter() {
  let dark = ThemeData::dark();
  let surfaces = [
    Elevation::Window,
    Elevation::Raised,
    Elevation::Floating,
    Elevation::Dialog,
  ]
  .map(|level| luminance(dark.elevation_look(level).surface));
  for pair in surfaces.windows(2) {
    assert!(pair[1] > pair[0], "{surfaces:?}");
  }
  // A light theme's raised things are the surface, and stand out by
  // their shadows.
  let light = ThemeData::light();
  assert_eq!(
    light.elevation_look(Elevation::Dialog).surface,
    light.colors.surface
  );
}

#[test]
fn high_contrast_and_a_flat_theme_have_no_shadows() {
  let high = ThemeData::light().high_contrast();
  assert!(high.elevation.flat);
  for level in [
    Elevation::Raised,
    Elevation::Floating,
    Elevation::Dialog,
  ] {
    assert_eq!(high.elevation_look(level).shadow, None);
    // A line in place of the shadow (step 9).
    let border = high.elevation_look(level).border;
    assert_eq!(border.width, 1.0);
    assert_eq!(border.color, high.colors.outline_variant);
    assert_eq!(
      ThemeData::light()
        .elevation_look(level)
        .border
        .width,
      0.0
    );
  }
  assert_eq!(
    high
      .elevation_look(Elevation::Window)
      .border
      .width,
    0.0
  );
  let mut theme = ThemeData::dark();
  theme.elevation.floating = Some(Shadow::new(RED, 3.0));
  assert_eq!(
    theme.elevation_look(Elevation::Floating).shadow,
    Some(Shadow::new(RED, 3.0))
  );
  theme.elevation.flat = true;
  assert_eq!(theme.elevation_look(Elevation::Floating).shadow, None);
}

#[test]
fn state_layers_mix_the_content_into_a_fill_or_lay_it_over_a_clear_one() {
  let mut theme = ThemeData::light();
  assert_eq!((theme.states.hover, theme.states.pressed), (0.08, 0.12));
  let fill = theme.colors.primary;
  let text = theme.colors.on_primary;
  assert_eq!(
    theme.state_layer(fill, text, Interaction::Hover),
    dovetail::Animate::animate(&fill, &text, 0.08)
  );
  assert_eq!(
    theme.state_layer(Color::TRANSPARENT, RED, Interaction::Pressed),
    with_alpha(RED, 0.12)
  );
  // Buttons take their layers from the theme's values.
  theme.states.hover = 0.2;
  let look = theme.button_look();
  assert_eq!(
    look.hover,
    theme.state_layer(look.background, look.text, Interaction::Hover)
  );
  assert_eq!(theme.plain_button_look().hover.a, 0.2);
}

#[test]
fn the_focus_ring_comes_from_the_theme() {
  let mut theme = ThemeData::dark();
  let style = window_style(&theme);
  assert_eq!(style.focus_ring, theme.colors.primary);
  assert_eq!((style.focus_ring_width, style.focus_ring_gap), (2.0, 2.0));
  theme.focus_ring.color = Some(RED);
  theme.focus_ring.width = 3.0;
  theme.focus_ring.gap = 1.0;
  let style = window_style(&theme);
  assert_eq!(
    (
      style.focus_ring,
      style.focus_ring_width,
      style.focus_ring_gap
    ),
    (RED, 3.0, 1.0)
  );
}

#[test]
fn compact_density_makes_controls_rows_icons_and_text_smaller() {
  let comfortable = ThemeData::light();
  assert_eq!(comfortable.density, Density::Comfortable);
  let compact = comfortable.clone().with_density(Density::Compact);
  let (a, b) = (comfortable.sizes(), compact.sizes());
  assert_eq!((a.control, a.row, a.icon), (32.0, 26.0, 20.0));
  assert_eq!((b.control, b.row, b.icon), (24.0, 20.0, 16.0));
  assert!(b.padding.left < a.padding.left);
  assert_eq!(compact.spacing.density, 0.75);
  assert_eq!(compact.row_look().height, 20.0);
  assert_eq!(
    (comfortable.text.ui.size, compact.text.ui.size),
    (14.0, 13.0)
  );
  // Back again, and with the system's text size already applied.
  let back = compact.clone().with_density(Density::Comfortable);
  assert_eq!(back.text.ui.size, 14.0);
  assert_eq!(back.spacing.density, 1.0);
  // Labels shrink with it, so buttons fit compact controls (step 10).
  assert_eq!(
    (comfortable.text.label.size, compact.text.label.size),
    (14.0, 13.0)
  );
  assert_eq!(back.text.label.size, 14.0);
  let mut large = ThemeData::light();
  large.text = large.text.scaled(1.5);
  let large = large.with_density(Density::Compact);
  assert_eq!(large.text.ui.size, 19.5);
}

#[test]
fn shapes_are_rounder_and_labels_semibold() {
  let theme = ThemeData::light();
  let s = theme.shapes;
  assert_eq!((s.small, s.medium, s.large), (4.0, 8.0, 12.0));
  assert!(s.full >= 1000.0, "a pill at any size");
  assert_eq!(theme.text.label.weight, FontWeight::SEMIBOLD);
  assert_eq!(theme.text.ui.weight, FontWeight::REGULAR);
}
