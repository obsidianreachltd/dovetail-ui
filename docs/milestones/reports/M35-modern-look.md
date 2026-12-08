# M35 report — Modern look

| Field | Value |
|---|---|
| ID | M35 |
| Finished on | Not finished: step 18's checks by hand on Windows are left |
| Commit or tag | Not committed yet |
| Plan | [M35 plan](../plans/M35-modern-look.md) |

## Summary

So far, elements can have a soft shadow and a different radius at each corner, and the painter draws them. The theme has the new values: elevation, rounder shapes, state layers, the focus ring and density. The default colours are quieter, with fainter lines, a less black dark theme and a clear blue accent. Shadows and corners cost little: on Windows, the 1,000-element scene's first frame takes about 4% longer with them on every cell. Six of the seven criteria are met. Floating things use elevation, and buttons, fields, tabs, docked panels, data views and scroll bars have their new look. The examples and the guide use it, a test checks contrast, and the pictures before and after are below. The checks by hand passed on macOS and on Linux (X11 and Wayland) on 2026-12-08. Left are the checks by hand on Windows, and self-tests at both densities.

## What was delivered

- **[D0042](../../decisions/D0042-shadows-and-corners.md),** accepted on 2026-12-07: shadows and corners in `Style`.
- **[D0043](../../decisions/D0043-default-accent-blue.md),** accepted on 2026-12-07: the default accent is a clear blue.
- **[D0044](../../decisions/D0044-scroll-bars-follow-the-system.md),** accepted on 2026-12-08: scroll bars hide as each system's setting says, and fade and widen smoothly.
- **Pictures before** of the controls, data, docking and commands examples, in [`M35-pictures/`](M35-pictures/).
- **`dovetail-core`:** `Corners` and `Shadow`. `Style::radius` is now a `Corners`, and `Style::shadow` is new.
- **`dovetail-render`:** rounded rectangles with a radius for each corner, and soft shadows, in the shader. A lock so that only one thread sets up a GPU at a time ([B0022](../../bugs/B0022-gpu-setup-hangs-on-several-threads.md)).
- **`dovetail-layout`:** a shadow's area counts in what is painted again. Corners and the focus ring are mirrored right to left.
- **`dovetail-print`:** each corner is drawn on paper. Shadows are left out.
- **`dovetail-theme`:** `Elevation` and `ThemeData::elevation_look`, `Shapes::full` and rounder shapes, `StateLayers` and `ThemeData::state_layer`, `FocusRingTheme`, `Density`, `ThemeData::with_density` and `ThemeData::sizes`, and `TextTheme::ui`. Labels are semibold. `Shapes::extra_small`, and `Sizes::mark` and `Sizes::track`, for the smallest corners and for marks and tracks.
- **Default colours:** quieter light surfaces, a less black dark window, faint separating lines, and neutrals with a little of the seed's hue. The default accent is a clear blue, `#2f6fdf`, in place of the slate ([D0043](../../decisions/D0043-default-accent-blue.md)). Pictures of both are in `M35-pictures/accent-*`.
- **Changes for applications so far:**
  - `Style::radius` is a `Corners`: write `4.0.into()` or `Corners::all(4.0)` for one radius;
  - `TextTheme` has a new `ui` field, `Shapes` new `extra_small` and `full` fields, `Sizes` new `mark` and `track` fields, and `WindowStyle` new `focus_ring_width` and `focus_ring_gap` fields, so code that writes these structs out in full adds them, or uses `..Default::default()`;
  - **a `Button` is outlined by default**: give the main action `kind: ButtonKind::Filled`;
  - `ButtonLook` has a new `border` field, and `TextFieldTheme` a new `filled` field; `ButtonTheme`'s colours are for filled buttons only;
  - buttons, fields and selects are 32 pixels high, or 24 in compact density, where labels are 13 pixels;
  - docked panels are flat by default: set `ThemeData::dock.islands` to `true` for islands. `ThemeData` has a new `dock` field. Tabs that are not chosen have no fill, and splitters show only under the pointer. Splitters and the dock's edges are the theme's gap, 6 pixels or 5 in compact density, and tabs are as tall as a control;
  - rows in lists, trees and tables stand in one spacing step from the view's sides, with `shapes.small` corners. Table headers have no fill by default. `RowTheme` has a new `grid` field and `RowLook` new `grid`, `inset` and `radius` fields;
  - on Windows and GNOME with their usual settings, scroll bars now hide until the content scrolls or the pointer reaches them. `Session::scrollbars` and `PaintInput::scrollbars` give `ShownScrollbar`s in place of a bar and whether it is wide, and `dovetail_session::Settings` has a new `reduce_motion` field;
  - focus moving to an element scrolls it into view, and an element scrolled out of sight inside a scrolling element can take focus;
  - `DOVETAIL_SLATE` is now `DOVETAIL_BLUE`, `#2f6fdf`. Seed a theme with `#33415c` to keep the old colour;
  - disabled text is a solid colour, 42% of the way from the surface to the text, in place of the text at 38% alpha. `DisabledLook::text` has no alpha now;
  - the default shapes are rounder, labels are semibold, the pressed layer is lighter, menus' corners are 8, menus, pop-ups and dialogs have a shadow and no line round them, the progress bar is 4 pixels high, the focus ring is 1 pixel further out, and every scheme's surfaces and lines are a little different.
- **Floating things raised by elevation:** menus, pop-ups, a select's list, tooltips, dialogs and the command palette have a shadow in place of a line round them, and a line again in a flat theme. Menus are rounded cards with the highlight as an inset pill.
- **Buttons and fields:** filled, outlined and quiet buttons, outlined by default; buttons, icon buttons, fields and selects as tall as the density says; filled text fields as a theme choice; raised knobs and thumbs.
- **Pictures of step 10:** `M35-pictures/step10-controls-light.png` and `step10-controls-dark.png`.
- **Docked panels flat or as islands:** flat by default, with faint lines between panels; islands, rounded panels a gap apart on a darker background, as a theme choice (`DockTheme::islands`). The user chose flat as the default after step 11's pictures. Quiet tabs, the chosen one joined to its panel, and an accent line only in the focused panel. Splitters hidden in the gaps until the pointer is over them.
- **Pictures of step 11:** `M35-pictures/step11-docking-light.png`, `-dark`, `-flat` and `-compact`.
- **Data views:** rows inset from the view's sides, so a selected row is a rounded pill; quiet table headers with a faint line under them; grid lines as a theme choice (`RowTheme::grid`). Pictures: `M35-pictures/step12-data-light.png` and `-dark`.
- **Scroll bars:** hidden as Windows, macOS and GNOME are set to hide them, shown while scrolling and under the pointer, and fading and widening over the theme's short motion, at once with less motion ([D0044](../../decisions/D0044-scroll-bars-follow-the-system.md)).
- **Scrolling to what has focus:** `Layout::reveal`, which windows call when focus moves, and tab bars that scroll ([B0021](../../bugs/B0021-tab-runs-past-its-tab-bar.md), fixed).
- **A scanning test** for fixed corners and heights in the control packages, beside the one for fixed colours. Every radius and height it found now comes from the theme.
- **`DOVETAIL_APPEARANCE`** chooses light, dark or high contrast for a run, for pictures and checks.
- **`scene_1000`** measures the scene with and without shadows.
- **Icons at the compact size:** M17's icons read clearly at 16 pixels, so they are unchanged. The sheet is `M35-pictures/step14-icons-16.png`.
- **Examples and the guide:** the docking and commands examples follow the system's light or dark mode, and docking is at compact density. The main action in the examples, the guide and `dovetail new`'s project is a filled button. The themes example has Compact, Islands and Flat switches. The guide's samples were copied again, and chapters 1 and 3 explain `ButtonKind::Filled`.
- **A contrast test,** `dovetail-theme/tests/contrast.rs`, for the light and dark themes and their high contrast forms, on every surface. It found disabled text too faint in light and too strong in dark, and disabled text is now a solid colour.
- **Pictures after,** in [`M35-pictures/`](M35-pictures/), beside the ones before:

| Example | Before | After |
|---|---|---|
| Controls, light | ![before-controls-light](M35-pictures/before-controls-light.png) | ![after-controls-light](M35-pictures/after-controls-light.png) |
| Controls, dark | ![before-controls-dark](M35-pictures/before-controls-dark.png) | ![after-controls-dark](M35-pictures/after-controls-dark.png) |
| Data, light | ![before-data-light](M35-pictures/before-data-light.png) | ![after-data-light](M35-pictures/after-data-light.png) |
| Data, dark | ![before-data-dark](M35-pictures/before-data-dark.png) | ![after-data-dark](M35-pictures/after-data-dark.png) |
| Docking, light | ![before-docking-light](M35-pictures/before-docking-light.png) | ![after-docking-light](M35-pictures/after-docking-light.png) |
| Docking, dark | Not taken: the example did not follow the system's mode | ![after-docking-dark](M35-pictures/after-docking-dark.png) |
| Commands, light | ![before-commands-light](M35-pictures/before-commands-light.png) | ![after-commands-light](M35-pictures/after-commands-light.png) |
| Commands, dark | Not taken: the example did not follow the system's mode | ![after-commands-dark](M35-pictures/after-commands-dark.png) |

## Results

| # | Criterion | Result | Evidence |
|---|---|---|---|
| 1 | Shadows and a radius for each corner, the same on every system | Met | Picture tests `corners_and_a_shadow_match_their_pictures_at_each_scale` and the painter's GPU tests pass on Windows. CI runs them on all three systems, where on 2026-12-08 they passed on Linux and macOS; they also passed on a Mac by hand that day. The looks were checked by hand on macOS and on Linux (X11 and Wayland) on 2026-12-08 (step 18) |
| 2 | Theme values, checked by a scanning test | Met | The values are in the theme (step 6, `dovetail-theme/tests/modern.rs`). `control_packages_take_corners_and_heights_from_the_theme` and `control_packages_take_every_colour_from_the_theme` pass (step 8) |
| 3 | Floating things stand out by elevation | Met | `dovetail-controls/tests/elevation.rs` and `an_open_menu_floats_with_a_shadow_and_no_line` (step 9). Looked at by hand on macOS and on Linux (X11 and Wayland) on 2026-12-08 (step 18); the check by hand on Windows is still to do |
| 4 | Pictures before and after | Met | In What was delivered, in light and dark (step 17). The docking and commands examples had no dark mode before step 15, so they have no dark picture before |
| 5 | WCAG AA contrast, and high contrast keeps outlines | Met | `dovetail-theme/tests/contrast.rs` (step 16): text 4.5 to 1, the focus ring and control lines 3 to 1, on every surface, and lines with no shadows in high contrast |
| 6 | Compact density | Not met yet | Heights by density: `dovetail-theme/tests/modern.rs`, `rows_are_as_tall_as_the_density_says`, and the themes self-test's compact step. The docking and themes examples run compact. The other examples' self-tests run only at comfortable density |
| 7 | Shadows cost no more than twice the first frame | Met | About 1.04 times, in Measurements below |

## Changes from the plan

- Steps 3 and 4 were done together, because the painter reads `Style`.
- Step 6 left out line heights, as core's text has none yet. Core keeps its fixed focus ring colour for windows with no `Theme`.
- Step 9 had no dragged tab's preview to raise: a dragged tab lights where it would go, inside the panel.
- Step 11 made the gap between islands 1.5 spacing steps, not one, so a splitter in it can still be taken hold of in compact density. Floating stacks fill their windows and are not islands. The flat look, not islands, is the default for docking, as the user chose after seeing the pictures.
- Step 13 found scroll bars already thin, over the content and wider under the pointer, from M15. What it changed is when they hide, which needed [D0044](../../decisions/D0044-scroll-bars-follow-the-system.md), and smooth fading and widening.
- Step 7 changed the schemes only. Using the accent only for focus, the selected thing and the main button is done with the controls, in steps 9 to 12.
- The dark pictures before of the docking and commands examples were not taken, as those examples did not follow the system's mode. Step 15 made them follow it, so they have dark pictures after.
- Step 15 made the docking example compact and flat, not compact with islands, as flat became the default after step 11. The themes example shows islands.
- Step 16 changed disabled text to a solid colour, which the plan did not foresee.

## Known issues

- [B0023](../../bugs/B0023-guide-chapter-9-panics-on-close.md): the guide's chapter 9 self-test panicked once as its windows closed, on a busy machine. Not yet found again, and not thought to come from this milestone.

## Measurements

`cargo run --release -p dovetail-render --example scene_1000`, on 2026-12-07, Windows 11, NVIDIA TITAN RTX on Vulkan, 1600 by 1000 pixels. Each time is the median of 15 frames; the table gives the middle of three runs. "With shadows" gives every one of the 500 cells a shadow (blur 8, moved down 2) and corners of 8 at the top and 3 at the bottom.

| What | Platform | Result |
|---|---|---|
| First frame, without shadows | Windows | 3.38 ms |
| First frame, with shadows | Windows | 3.55 ms (runs of 3.47 to 3.69 ms) |
| One cell's colour changed, without and with | Windows | 1.88 ms and 1.96 ms |
| Pixels painted again for that change, without and with | Windows | 2,356 and 5,500, as the shadow is painted again too |
| One cell's text changed, without and with | Windows | 1.93 ms and 1.91 ms |
| Nothing changed, without and with | Windows | 1.25 ms and 1.23 ms |

## Follow-up

- **Rounded clipping:** clipping is rectangular, so panel content that paints its own background, such as a canvas, squares an island's lower corners. Clip to the rounded shape in the painter, or inset such content. Found in step 11; not yet given a step.
- **Tabs that do not fit show no sign of it:** since step 10 the tab bar clips them and scrolls to the chosen one, but the pointer can reach a hidden tab only with a sideways wheel. Add a way to see them, such as a fade at the edge and a list of the hidden tabs. Found in step 10; not yet given a step.
- **Self-tests at both densities:** criterion 6 asks for every example's self-test to pass at compact density too. Only the docking and themes examples run compact. Add a way to choose the density for a run, as `DOVETAIL_APPEARANCE` chooses light or dark, and run every self-test with it. Found in step 17; not yet given a step.
- **Line heights in the text theme:** core's `Style` has no line height, so `TextTheme` cannot give one for each style. Add one to core and layout, then to `TextStyle`. Found in step 6; not yet given a milestone.
