//! M35 step 16: text, placeholder text, disabled text, lines that must be
//! seen and the focus ring keep their contrast against every surface they
//! sit on, in the default light and dark themes and their high contrast
//! forms (WCAG 2.2, AA).

use dovetail_core::Color;
use dovetail_theme::color::contrast;
use dovetail_theme::{Elevation, ThemeData};

/// Text: WCAG 1.4.3.
const TEXT: f32 = 4.5;
/// Lines and marks that show what a control is, and the focus ring: WCAG
/// 1.4.11.
const MARK: f32 = 3.0;
/// Disabled text. WCAG asks nothing of it, but it must still be read.
const DISABLED: f32 = 2.0;

/// `fg` over `bg`, blended as the painter blends, in linear light.
fn over(
  fg: Color,
  bg: Color,
) -> Color {
  let lin = |c: f32| {
    if c <= 0.04045 {
      c / 12.92
    } else {
      ((c + 0.055) / 1.055).powf(2.4)
    }
  };
  let srgb = |c: f32| {
    if c <= 0.0031308 {
      c * 12.92
    } else {
      1.055 * c.powf(1.0 / 2.4) - 0.055
    }
  };
  let mix = |f: f32, b: f32| srgb(lin(f) * fg.a + lin(b) * (1.0 - fg.a));
  Color::rgb(mix(fg.r, bg.r), mix(fg.g, bg.g), mix(fg.b, bg.b))
}

fn themes() -> Vec<(&'static str, ThemeData)> {
  vec![
    ("light", ThemeData::light()),
    ("dark", ThemeData::dark()),
    ("light high contrast", ThemeData::light().high_contrast()),
    ("dark high contrast", ThemeData::dark().high_contrast()),
  ]
}

/// Every surface text and controls sit on, by name.
fn surfaces(t: &ThemeData) -> Vec<(&'static str, Color)> {
  let c = &t.colors;
  vec![
    ("surface", c.surface),
    ("container low", c.surface_container_low),
    ("container", c.surface_container),
    ("container high", c.surface_container_high),
    ("container highest", c.surface_container_highest),
    ("raised", t.elevation_look(Elevation::Raised).surface),
    ("menu", t.menu_look().background),
    ("dialog", t.dialog_look().background),
    ("tab bar", t.tab_look().bar),
    ("dock panel", t.dock_look().panel),
  ]
}

/// The pairs below `least`, as text for a message.
fn failures(
  t: &ThemeData,
  what: &str,
  colour: Color,
  least: f32,
) -> Vec<String> {
  surfaces(t)
    .into_iter()
    .filter_map(|(on, bg)| {
      let ratio = contrast(over(colour, bg), bg);
      (ratio < least).then(|| format!("{what} on {on}: {ratio:.2}"))
    })
    .collect()
}

#[test]
fn text_and_placeholder_text_can_be_read_on_every_surface() {
  for (name, t) in themes() {
    let c = &t.colors;
    let mut bad = failures(&t, "text", c.on_surface, TEXT);
    // Placeholder text, quiet tabs and table headers.
    bad.extend(failures(&t, "quiet text", c.on_surface_variant, TEXT));
    assert!(bad.is_empty(), "{name}: {bad:?}");
  }
}

#[test]
fn text_on_filled_and_selected_things_can_be_read() {
  for (name, t) in themes() {
    let b = t.button_look();
    let rows = t.row_look();
    let pairs = [
      ("a filled button", b.text, b.background),
      ("a selected row", rows.selected_text, rows.selected),
      (
        "a tooltip",
        t.tooltip_look().text,
        t.tooltip_look().background,
      ),
    ];
    for (what, fg, bg) in pairs {
      let ratio = contrast(over(fg, bg), bg);
      assert!(ratio >= TEXT, "{name}: {what}: {ratio:.2}");
    }
  }
}

#[test]
fn disabled_text_is_quieter_but_still_read() {
  for (name, t) in themes() {
    let off = t.disabled_look().text;
    let bad = failures(&t, "disabled text", off, DISABLED);
    assert!(bad.is_empty(), "{name}: {bad:?}");
    // Quieter than enabled text everywhere.
    for (on, bg) in surfaces(&t) {
      assert!(
        contrast(over(off, bg), bg) < contrast(t.colors.on_surface, bg),
        "{name}: disabled text on {on}"
      );
    }
  }
}

#[test]
fn the_focus_ring_and_control_lines_are_seen_on_every_surface() {
  for (name, t) in themes() {
    let (ring, _, _) = t.focus_ring_look();
    let mut bad = failures(&t, "focus ring", ring, MARK);
    // A text field's line, an outlined button's line, a check box's.
    bad.extend(failures(&t, "outline", t.colors.outline, MARK));
    bad.extend(failures(&t, "switch off", t.toggle_look().off, MARK));
    assert!(bad.is_empty(), "{name}: {bad:?}");
  }
}

#[test]
fn high_contrast_outlines_what_floats() {
  for (name, t) in themes()
    .into_iter()
    .filter(|(n, _)| n.contains("high"))
  {
    for level in [
      Elevation::Raised,
      Elevation::Floating,
      Elevation::Dialog,
    ] {
      let look = t.elevation_look(level);
      assert!(look.shadow.is_none(), "{name}: {level:?} has a shadow");
      assert!(look.border.width >= 1.0, "{name}: {level:?} has no line");
    }
    // Islands, where a theme has them, are outlined too.
    let mut islands = t.clone();
    islands.dock.islands = true;
    assert!(islands.dock_look().border.width >= 1.0, "{name}: islands");
  }
}
