# M14 — Theming

| Field | Value |
|---|---|
| ID | M14 |
| Status | In progress |
| Depends on | M06, M10, M11 |
| Last updated | 2026-12-09 |

## Summary

`dovetail-theme`: a theme holding an application's colours, text styles, shapes and spacing, passed down the component tree and read by every control, as Flutter's `ThemeData` and `Theme.of(context)` are. Applications need their own look, light and dark modes that follow the system, and high contrast; every control added later takes its look from the theme.

## Scope

- **In:** values passed down the tree in `dovetail-core`, for any type.
- **In:** a theme (colour roles, text styles, shapes, spacing, density, component themes) and a `Theme` component that overrides it for a subtree.
- **In:** colour schemes from one seed colour, with readable text.
- **In:** light and dark following the system while running; system accent and high contrast.
- **In:** font weights in `dovetail-text`.
- **In:** every built-in control, the focus ring and selection colours themed; an example.
- **Out:** Material Design's look and widgets.
- **Out:** animating between themes: [M18](M18-system-settings-and-motion.md).
- **Out:** native looks (Fluent, Aqua), style sheet languages, a theme design tool.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A component reads the nearest theme from the tree, without being passed it, and is built again when it changes. | Met | `dovetail-theme/tests/theme.rs` |
| 2 | Every built-in control takes its colours, text styles and shapes from the theme; no fixed colours are left in the control packages. | Met | `dovetail-theme/tests/no_fixed_colours.rs` scan |
| 3 | A `Theme` component overrides part of the theme for what is inside it, and nothing outside changes. | Met | `theme.rs`; `examples/themes --self-test` |
| 4 | Switching the system between light and dark changes a running application's theme on Windows, Linux and macOS. | Partly met | Checked by hand on Linux (GNOME) and macOS; Windows check by hand still to do |
| 5 | A seed colour scheme gives text with at least WCAG AA contrast (4.5 to 1) on every background it is meant for, checked by a test. | Met | `dovetail-theme/tests/contrast.rs`: 99 seeds, light and dark, plus high contrast |
| 6 | The example shows light, dark and a custom theme, and checks each with a self-test. | Met | `examples/themes --self-test` (8 checks) |

## Decisions

### D0019 — Theming: Flutter-like theme data, OKLCH colour schemes, values passed down the tree (Accepted, 2026-11-23)

- **Decision:** `dovetail-core` passes values down the tree. `provide_context` gives a value; `use_context` reads the nearest one by Rust type. A window a component opens (such as a floating panel) sees its opener's values.
- **Decision:** themes are passed as a signal, so only components that read the theme are built again.
- **Decision:** a theme is a Rust struct, `ThemeData`: colour scheme, text theme, shapes, spacing, an optional theme per kind of control, and typed extensions for applications' own widgets. The `Theme` component provides it; `theme()` reads it.
- **Decision:** colour schemes come from a seed with OKLCH tonal palettes. Each role takes a tone of the seed's hue. Text roles are then moved towards black or white until they meet 4.5 to 1.
- **Decision:** the default theme uses Dovetail's own colour. The system accent is used only when the application asks, with `system_appearance().accent`.
- **Decision:** weights come from system font files; where none is heavy enough, outlines are thickened (synthetic bold), as browsers do.
- **Decision:** the theme reaches the painter through the window's outermost themed element (`Element::window_style`): background, default text colour, focus ring and selection colours, and a dark title bar.
- **Consequences:** controls in every package change together, from one place. Any component can pass values down.
- **Consequences:** colours are close to Flutter's for the same seed, not identical.
- **Consequences:** text style has a weight, so layout's `Measure` takes a `TextStyle`, not only a size.
- **Rejected:** an open table of named tokens: typos found only at run time.
- **Rejected:** Material's HCT colour space: several hundred lines of colour science.
- **Rejected:** following the system accent by default: apps would look different on every machine.
- **Rejected:** only weights with font files: bold would show as regular on macOS, whose system font is a variable font.

### D0020 — The default theme: deep slate, smaller text, bold buttons (Accepted, 2026-11-23)

The seed colour here was replaced by [D0043](M35-modern-look.md) (#2F6FDF, `DOVETAIL_BLUE`), and button labels became semibold in [M35](M35-modern-look.md). The rest stands.

- **Decision:** the default light theme keeps the seed itself as its primary colour (`ColorScheme::from_seed_fidelity`, like Flutter's fidelity variant). The dark theme uses the usual tones.
- **Decision:** muted seeds stay muted: `from_seed` does not raise the primary's chroma to a minimum.
- **Decision:** body text is 14 pixels, as is layout's `DEFAULT_FONT_SIZE`. Titles 15, small text 12, headlines 22.
- **Decision:** text fields take their size from the theme's body text and set it on their own element, so the caret is measured with what is shown.
- **Why:** the first default (bright blue, 16-pixel text) looked dated and did not stand out as tools for serious work should.
- **Consequences:** every text role in every scheme, fidelity schemes included, is still checked for AA contrast.
- **Rejected:** deep indigo (#3730A3): still clearly coloured.
- **Rejected:** near-neutral graphite (#3F4448): almost no colour.

## Built

- `crates/dovetail-core/src/tree.rs`: `provide_context`, `use_context`, `context_from`, `current_component`, `Tree::mount_within`. Parents are kept in a UI-thread table.
- `WindowRequest::context`: floating dock windows see the dock area's values.
- `FontWeight` and `Style::font_weight`, inherited like font size.
- `crates/dovetail-core/src/element.rs`: `Element::window_style`, `WindowStyle` (background, focus ring, selection colours, dark).
- `crates/dovetail-core/src/appearance.rs`: `SystemAppearance`, `system_appearance()`, `set_system_appearance` (marks readers to be rebuilt).
- `crates/dovetail-text/src/fonts.rs`: `Fonts::system_weight` puts the nearest weight's file first, heavier first for bold (as CSS does); `Fonts::embolden` and `raster.rs` `embolden` thicken glyphs half each side without moving the pen.
- Layout's `Measure` takes a `TextStyle`; `Content::Text` has a weight; the painter's glyph atlas key includes the weight.
- `crates/dovetail-theme/src/color.rs`: sRGB, OKLab, OKLCH, gamut mapping by lowering chroma, tones as CIE L*, WCAG contrast.
- `crates/dovetail-theme/src/scheme.rs`: `ColorScheme` (20 roles), `from_seed`, `from_seed_fidelity`, `high_contrast` (text black or white), `DOVETAIL_BLUE`, `TEXT_CONTRAST`.
- `crates/dovetail-theme/src/data.rs`: `ThemeData` (`light`, `dark`, `from_seed`, `high_contrast`, `with_extension`), `TextTheme`, `Shapes`, `Spacing`, component themes (`ButtonTheme`, `TextFieldTheme`, `MenuTheme`, `TabTheme`, `DialogTheme` and more), `Extensions`.
- `crates/dovetail-theme/src/lib.rs`: `Theme` component, `ThemeMode` (system, light, dark), `theme()`, `ThemeSignal`, `window_style`. The outermost `Theme` paints the background, filling the window only as its root, so one that recolours a part does not stretch it ([#46](https://github.com/obsidianreachltd/dovetail-ui/issues/46)). It gives body text style and colour, and sets the window style.
- `crates/dovetail-desktop/src/appearance.rs`: reads system appearance at start, on winit's theme change, and when a window comes to the front.
  - Windows: `AppsUseLightTheme`, the window manager's `AccentColor`, high contrast from `SystemParametersInfoW`.
  - macOS: `AppleInterfaceStyle`, `NSColor.controlAccentColor` in sRGB, `NSWorkspace` contrast setting.
  - Linux: GNOME `color-scheme`, `accent-color`, `high-contrast` via `gsettings`, with parsing tests.
- The painter takes background, focus ring and selection colours from `PaintInput::colors`; the title bar is dark when the style is.
- Controls themed in `dovetail-controls`, `dovetail-commands`, `dovetail-docking`, `dovetail-documents`.
- `examples/themes`: light, dark, custom green (rounder, roomier) and system themes; a section overriding primary with error; a badge reading an extension. `--self-test` checks each theme, the override, and system dark, light and high contrast.
- Tests: `crates/dovetail-theme/tests/{theme,contrast,no_fixed_colours}.rs`, `crates/dovetail-text/tests/weights.rs` (Segoe UI Bold from its file; synthetic bold).

## Left to do

- [ ] Windows: switch the system between light and dark (and high contrast, accent) while `examples/themes` runs with the system theme; the window and title bar must follow. Done on Linux (GNOME) and macOS.

## Notes

- winit reports light or dark only on Windows and macOS, never the accent or high contrast, and not dark mode on X11. Dovetail reads these itself.
- Linux settings come from `gsettings`, which only GNOME-like desktops have. Elsewhere light is assumed.
- macOS always uses synthetic bold, because its system font is a variable font Dovetail cannot read by weight.
- Plain text in a nested `Theme` takes its colour from the outermost one: a nested `Theme` adds no element of its own. Controls follow the nearest theme.
- High contrast is applied once, by the outermost `Theme`. A nested theme built from `theme()` already has it.

## Follow-up

- Read variable fonts by weight, so macOS shows its own bold rather than thickened glyphs.
- Text styles for plain text inside a nested `Theme`.
