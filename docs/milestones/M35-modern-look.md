# M35 — Modern look

| Field | Value |
|---|---|
| ID | M35 |
| Status | In progress |
| Depends on | M10, M14, M15, M16, M32 |
| Last updated | 2026-12-30 |

## Summary

Gives Dovetail's controls the look of a modern professional application, such as Adobe's current applications, VS Code and the JetBrains IDEs: raised surfaces with soft shadows, rounder corners, quieter lines, lighter type, and a compact density for tool-heavy windows. The old look was flat lines and bold labels, and changing public types such as `Style::radius` is cheaper before the first release ([R01](R01-first-release.md)).

## Scope

- **In:** a soft shadow and a radius for each corner in an element's `Style`, drawn by the GPU.
- **In:** theme values for elevation, corners, hover and pressed layers, the focus ring, density and the `ui` text size.
- **In:** every control redrawn with them: buttons, fields, pickers, menus, tooltips, dialogs, the palette, tabs, docking, data views and scroll bars.
- **In:** docked panels flat by default, with islands as a theme choice.
- **In:** a test that scans the control packages for fixed corners and heights.
- **In:** a WCAG AA contrast test for the default themes; high contrast keeps outlines.
- **In:** a list of the tabs that do not fit in a tab bar.
- **In:** pictures of the controls, docking, data and commands examples, before and after, light and dark.
- **Out:** custom title bars with menus in them; needs work in `dovetail-desktop` on each system, for a later milestone.
- **Out:** a new icon set drawn for 16 pixels. M17's icons are kept ([M17](M17-icons-and-images.md)).
- **Out:** see-through and blurred backgrounds, such as Mica and vibrancy.
- **Out:** theme files loaded at run time. Themes are still made in code ([M14](M14-theming.md)).
- **Out:** animated layout, such as panels that slide open.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | An element can cast a shadow and have a radius for each corner, drawn the same on Windows, Linux and macOS, checked by picture tests. | Met | `corners_and_a_shadow_match_their_pictures_at_each_scale` in `dovetail-testing/tests/pictures.rs` and the GPU tests in `dovetail-render/tests/paint.rs`, in CI on all three systems |
| 2 | The theme gives elevation, corner, hover and pressed, focus ring and density values, and the control packages take every colour, corner and height from it, checked by a scanning test. | Met | `dovetail-theme/tests/modern.rs`; `control_packages_take_corners_and_heights_from_the_theme` and `control_packages_take_every_colour_from_the_theme` in `no_fixed_colours.rs` |
| 3 | Menus, tooltips, dialogs, pop-ups and a dragged tab's preview stand out by elevation, not by a border, in the default themes. | Met | `dovetail-controls/tests/elevation.rs`, `an_open_menu_floats_with_a_shadow_and_no_line` in `dovetail-commands/tests/looks.rs`. There is no dragged tab preview (see Notes). Check by hand on Windows still to do |
| 4 | Every control in the controls, docking, data and commands examples has the new look, shown by screenshots in light and dark, before and after. | Met | Pictures below. Docking and commands had no dark mode before, so have no dark picture before |
| 5 | Text and the focus ring in the default light and dark themes meet WCAG AA contrast, checked by a test, and the high contrast theme still outlines every control. | Met | `dovetail-theme/tests/contrast.rs` |
| 6 | Compact density makes the docking example's tabs, rows and buttons smaller, checked by a test, and every example's self-test passes in both densities. | Met | Heights: `modern.rs`, `rows_are_as_tall_as_the_density_says`, the themes self-test's compact step. Every example's self-test passed with `DOVETAIL_DENSITY=compact` on Windows on 2026-12-15; CI runs them compact on Linux |
| 7 | M04's 1,000-element scene, with a shadow and rounded corners on every element, paints its first frame in no more than twice the time it takes without them, measured and recorded on Windows. | Met | `scene_1000`: 3.38 ms without, 3.55 ms with (see Notes) |
| 8 | When tabs do not fit in `Tabs`, a docked stack or a floating one, the user can list the hidden ones and choose one, with the pointer and the keyboard, and the chosen tab comes into view. | Met | `hidden_tabs.rs` in `dovetail-controls/tests` and `dovetail-docking/tests`; the docking example's self-test |

Pictures for criterion 4 (Windows, 1280 by 800):

| Example | Before | After |
|---|---|---|
| Controls, light | ![](M35-pictures/before-controls-light.png) | ![](M35-pictures/after-controls-light.png) |
| Controls, dark | ![](M35-pictures/before-controls-dark.png) | ![](M35-pictures/after-controls-dark.png) |
| Data, light | ![](M35-pictures/before-data-light.png) | ![](M35-pictures/after-data-light.png) |
| Data, dark | ![](M35-pictures/before-data-dark.png) | ![](M35-pictures/after-data-dark.png) |
| Docking, light | ![](M35-pictures/before-docking-light.png) | ![](M35-pictures/after-docking-light.png) |
| Docking, dark | Not taken | ![](M35-pictures/after-docking-dark.png) |
| Commands, light | ![](M35-pictures/before-commands-light.png) | ![](M35-pictures/after-commands-light.png) |
| Commands, dark | Not taken | ![](M35-pictures/after-commands-dark.png) |

## Decisions

### D0042 — Shadows and corners: one soft shadow and four corner radii in an element's style, drawn in the shader (Accepted, 2026-12-07)

- **Decision:** `Style` gains `shadow: Option<Shadow>`, and `radius` becomes `Corners`. The painter draws both in its rectangle pipeline, with no extra pass.
- **Decision:** a `Shadow` has a colour, an offset, a blur and a spread, in logical pixels, like a CSS box shadow. One shadow per element.
- **Decision:** `Corners` has `top_left`, `top_right`, `bottom_right` and `bottom_left`, named as `Edges` names its sides, and is mirrored in a right-to-left layout as padding is. `Corners::all(r)` and `From<f32>`, so `radius: 4.0.into()` works.
- **Decision:** a shadow is another instance in the rectangle pipeline, drawn just before its element's background with the same clip, so draw order and batches stay. The shader works out a Gaussian-blurred rounded box in closed form (after Evan Wallace's "Fast Rounded Rectangle Shadows").
- **Decision:** a shadow changes neither layout nor hits. A clipping parent clips it, so a raised thing that must not be clipped goes in a layer, as menus do. It fades with the element's opacity.
- **Decision:** an element's look hashes its corners and shadow, and the area painted again grows by the shadow's offset, spread and blur.
- **Decision:** high contrast has no shadows and keeps lines. Printing leaves shadows out and draws the four corners.
- **Why:** menus, tooltips and dialogs could be told apart only by lines, and a tab could not be round at the top and square at the bottom.
- **Consequences:** code that sets one radius writes `Corners::all(4.0)` or `.into()`. Code that read `style.radius` as a number reads a corner or `Corners::max`. The shader does more work per rectangle, and a shadow covers more pixels than its element.
- **Rejected:** keeping `radius: f32` plus `corners: Option<Corners>`: two fields saying one thing.
- **Rejected:** corners named by start and end: would not match `Edges`.
- **Rejected:** a list of shadows: doubles the work for every raised element; a second can be added later.
- **Rejected:** blurring a texture in a second pass: costs a pass and memory per window.
- **Rejected:** nine-patch shadow images: fixed blur and corners, wrong when scaled.
- **Rejected:** shadows only as extra elements in the controls: applications could not raise their own cards.

### D0043 — The default accent: a clear blue (Accepted, 2026-12-07)

- **Decision:** the default seed is `#2f6fdf`, `DOVETAIL_BLUE`, which replaces `DOVETAIL_SLATE` (`#33415c`). This replaces only the seed colour of [D0020](M14-theming.md); the rest of D0020 stands.
- **Decision:** the light theme keeps the seed as its primary, so main buttons are exactly this blue; white text on it is about 4.7 to 1. The dark theme takes the usual tones, so its buttons are a light blue.
- **Decision:** the focus ring of a window with no `Theme` is the same blue, in core's `WindowStyle` and the painter's `FOCUS_RING`.
- **Why:** next to the quieter neutrals the slate looked heavy and dated, and was too close to the text colour to mark focus and selection.
- **Consequences:** neutrals take a little of the seed's hue, so default greys are a little blue. Applications seed with `#33415c` to keep the old look.
- **Rejected:** keeping the slate: heavy, and weak as a focus colour.
- **Rejected:** the old bright blue `#1E66F5` ([D0019](M14-theming.md)): more saturated, and looked dated.

### D0044 — Scroll bars hide as each system's setting says (Accepted, 2026-12-08)

- **Decision:** bars follow each system's setting for hiding them. This replaces only [D0021](M15-everyday-controls.md)'s rule on when bars are shown; the rest of D0021 stands.
  - **Windows:** `DynamicScrollbars` under `HKCU\Control Panel\Accessibility` ("Always show scrollbars"). 0 keeps bars shown; any other value, or none, hides them.
  - **macOS:** `NSScroller`'s preferred style, as before.
  - **Linux:** GNOME's `overlay-scrolling` in `org.gnome.desktop.interface`. True, the default, hides them. Where it cannot be read, bars stay shown.
- **Decision:** hidden bars show while the content scrolls and for a second after, while the pointer is over a bar, and while one is dragged.
- **Decision:** bars fade in and out, and widen and narrow, over the theme's short motion (120 ms, eased out). With less motion they change at once.
- **Why:** the modern look wants bars out of sight until needed, and Windows and GNOME hide them by default. Bars that jumped looked abrupt next to fading controls.
- **Consequences:** on Windows and GNOME with default settings a bar is hidden until used, so a user may not see that a view scrolls, as in those systems' own applications. The setting is read with the others, and a change reaches open windows. The session keeps each bar's fade and width and asks to be drawn until they settle.
- **Rejected:** keeping bars always shown on Windows and Linux: against those systems' settings.
- **Rejected:** always hiding them: ignores an accessibility setting on Windows.
- **Rejected:** showing bars whenever the pointer is over the scrolling element: busier, and not what the systems do.

### D0060 — Tabs that do not fit: the bar scrolls, and a button at its end lists the hidden ones (Proposed, 2026-12-30)

- **Decision:** a tab bar whose tabs are wider than it scrolls, and shows a button at its end. The button opens a list of the tabs that are out of sight or cut off, in their order. Choosing one shows it, focuses its tab and brings it into view. When all fit there is no button.
- **Decision:** the current tab comes into view when it changes, however it was chosen, and when the bar changes size. The user may scroll away from it.
- **Decision:** one component does this for `Tabs` and for the dock: `TabStrip` in `dovetail-controls`. It is public, for applications that draw their own tabs.
- **Decision:** `dovetail-docking` depends on `dovetail-controls`, so it is published a tier later.
- **Why:** a dock cut off tabs that did not fit, with no way to reach them with the pointer, and `Tabs` scrolled only with a sideways wheel.
- **Consequences:** an application does nothing to get it. The `TabList` element is inside the bar, beside the button, so that assistive tools find only tabs in it; the bar's fill and corners are on the element round them.
- **Rejected:** listing every tab: the ones in sight are a click away, and make the list longer to search.
- **Rejected:** building only the tabs that fit, as a toolbar does (D0030): tabs would change places as they are chosen, and hidden ones would be missing for assistive tools.
- **Rejected:** narrowing tabs until they fit, or wrapping them onto rows: titles become too short to read, or the bar takes height from the panel.
- **Rejected:** a copy of the code in `dovetail-docking`: two lists to keep the same.

## Built

- `dovetail-core` `element.rs`: `Corners` (`all`, `top`, `bottom`, `left`, `right`, `max`, `mirrored`, `grown`, `scaled`, `From<f32>`) and `Shadow` (`new`, `offset`, `spread`, `reach`); `Style::radius: Corners`, `Style::shadow`.
- `dovetail-core`: `WindowStyle::focus_ring_width` and `focus_ring_gap`, used by the session and painter.
- `dovetail-render`: rectangle instance of 20 floats (place, colour, border colour, kind with border width and blur, four radii); per-corner radius and shadow in the fragment shader. GPU tests in `tests/paint.rs`.
- `dovetail-render`: making a GPU and the painter's pipelines takes a lock, with a test that makes 14 at once.
- `dovetail-render` example `scene_1000`: runs the scene without and with a shadow and mixed corners on every cell.
- `dovetail-layout`: `LayoutBox::painted` (the box plus its shadow's reach); corners and the focus ring mirrored right to left.
- `dovetail-layout` `scroll.rs`: `ShownScrollbar` (a bar with how far it is widened and shown, 0 to 1); `Layout::reveal`, which windows call when focus moves, so focus scrolls into view. Test `reveal_scrolls_just_enough_to_show_an_element` in `tests/scroll.rs`.
- `dovetail-print`: four corners on paper, mirrored right to left, no shadows. `rounded_rect_path` and `PageCanvas::rounded_rect` take one radius or `Corners`.
- `dovetail-theme` `data.rs`: `Elevation` (`Window`, `Raised`, `Floating`, `Dialog`), `ElevationTheme` (with `flat`), `ThemeData::elevation_look`, `ElevationLook::border`.
- `dovetail-theme`: `Shapes` 4, 8, 12, with `extra_small` (2) and `full` (9999, round ends).
- `dovetail-theme`: `StateLayers` (8 % hover, 12 % pressed), `Interaction`, `ThemeData::state_layer`.
- `dovetail-theme`: `FocusRingTheme` (primary colour, width 2, gap 2).
- `dovetail-theme`: `Density` (`Comfortable`, `Compact`), `ThemeData::with_density` (spacing factor 1 or 0.75), `ThemeData::sizes`: control 32/24, row 26/20, icon 20/16, `mark` 16/14, `track` 4.
- `dovetail-theme`: `TextTheme::ui` (14 or 13), labels semibold.
- `dovetail-theme` `scheme.rs`: `DOVETAIL_BLUE`; `ColorScheme::from_seed` with tinted neutrals (15 % of the seed's chroma, at most 0.008), light surfaces at tones 99, 97, 95, 93, 91; dark at 11, 13, 16, 19, 23; `outline_variant` at 88 light / 25 dark; `outline` at least 3 to 1 on every surface. Disabled text is a solid colour 42 % from surface to text in sRGB.
- `dovetail-theme`: `ButtonKind` (`Filled`, `Outlined`, `Quiet`), `ThemeData::button_look_of`, `ButtonLook::border`, `TextFieldTheme::filled`.
- `dovetail-theme`: `DockTheme` (`islands`, off by default, `background`, `panel`) in `ThemeData::dock`, and `ThemeData::dock_look`.
- `dovetail-theme`: `RowTheme::grid` (off by default); `RowLook::grid`, `inset`, `radius`.
- `dovetail-controls`: `Button` takes `kind`, outlined by default; controls at least `sizes().control` high; square icon buttons; raised switch knob and slider thumb; tab bars that clip and scroll; floating things at `Floating` or `Dialog` elevation with no line.
- `dovetail-controls` `tab_strip.rs`: `TabStrip`, the row of tabs in `Tabs` and in the dock's tab bars, with the list of hidden tabs (D0060).
- `dovetail-docking`: flat panels with faint lines, or islands; quiet tabs, the chosen one joined to its panel; a 2-pixel accent line only in the focused stack; splitters in the gap (1.5 spacing steps), shown only when hovered or dragged.
- `dovetail-data`: rows inset one spacing step with `shapes.small` corners; quiet headers with a faint line; optional grid lines.
- `dovetail-session`: fades and widens bars; `Session::scrollbars` gives `ShownScrollbar`s; `dovetail_session::Settings::reduce_motion`.
- `dovetail-desktop` `system_settings.rs`: reads `DynamicScrollbars` and `overlay-scrolling`.
- `dovetail-desktop`: `DOVETAIL_APPEARANCE` (`light`, `dark`, `high-contrast`) overrides the system's appearance at start.
- `dovetail-theme`: `chosen_density`, from `DOVETAIL_DENSITY` (`comfortable`, `compact`), which the outermost `Theme` applies in place of the application's density. CI's "Compact self-tests" step runs the window self-tests with it on Linux, where density changes only sizes, to keep the job short.
- Examples: docking and commands follow the system's light or dark mode; docking is compact and flat; the main action is `ButtonKind::Filled` in the counter, form, controls, languages and multi-window examples and in `dovetail new`'s project; the themes example has Compact, Islands and Flat switches, with a self-test step for all three.
- Guide: chapter 1 explains `kind`; chapter 3 explains `Corners`, `shadow` and why Remove is filled.
- Tests: `dovetail-theme/tests/modern.rs`, `contrast.rs`, `no_fixed_colours.rs`; `dovetail-controls/tests/elevation.rs`, `buttons_and_fields.rs`; `dovetail-docking/tests/islands.rs`; `dovetail-data/tests/modern_rows.rs`; `dovetail-session/tests/scroll_bars.rs`; scroll bar settings in `system_settings.rs`.

## Left to do

- [ ] Checks by hand on Windows: the looks at scales 1, 1.5 and 2, light and dark, both densities, high contrast, and less motion. Use `DOVETAIL_APPEARANCE` to choose the appearance and `DOVETAIL_DENSITY` the density. Already passed on macOS and Linux (X11 and Wayland).

## Notes

- **Cost of shadows** (`cargo run --release -p dovetail-render --example scene_1000`, Windows 11, NVIDIA TITAN RTX on Vulkan, 1600 by 1000): first frame 3.38 ms without, 3.55 ms with, about 4 % more. Changing one cell paints 5,500 pixels again in place of 2,356, as its shadow is repainted too.
- **Shadow quad** is the shape grown by three standard deviations; blur is at least half a pixel.
- **Elevation values:** shadows are black, blurred 4, 16 and 32 and moved down 1, 4 and 8, stronger in dark themes. In dark themes higher levels also use lighter surfaces (`surface` up to `surface_container_highest`); in light themes all use `surface`. High contrast sets `flat`, which draws an `outline_variant` line in place of a shadow.
- **Dock gap** is 1.5 spacing steps (6, or 5 compact), not one: one step in compact is too thin to grab a splitter.
- **Docking is flat by default** by the user's choice; islands are `ThemeData::dock.islands`. A floating stack fills its window and is not an island.
- **Islands in light** are the surface on `surface_container_highest`; in dark, `surface_container_low` on the surface.
- **No dragged tab preview exists:** a dragged tab lights where it would go, inside the panel. A floating preview would be new work.
- **Contrast is checked in linear light,** as the painter blends. Disabled text as 38 % alpha was 1.56 to 1 in light and 6.15 to 1 in dark, hence the solid colour (about 2.6 and 3.5 to 1).
- **Compact rows are 20 pixels,** not VS Code's 22, as sizes come from spacing at 0.75. A theme can set `rows.height`.
- **Core keeps a fixed focus ring colour** for windows with no `Theme`, as core cannot read the theme.
- **The scanning test** allows lines of 1 or 2 pixels and sizes worked out from other values. Some constants, such as the date picker's day cells and the colour picker's rings, are still fixed sizes.
- **M17's icons** read clearly at 16 pixels (a 2-unit line is about 1.3 pixels), so no lighter set is needed.
- **NVIDIA's Vulkan driver can hang** when several threads make a device at once; hence the lock on GPU setup.
- **Picture tests of blurred edges** may differ more between GPUs.

## Follow-up

- **Rounded clipping:** clipping is rectangular, so panel content that paints its own background, such as a canvas, squares an island's lower corners. Clip to the rounded shape, or inset such content. No milestone yet.
- **A fade at a tab bar's edge**, where tabs are cut off. It needs gradients in the painter, which D0030 left out. No milestone yet.
- **A dragged tab over a bar with hidden tabs** can be dropped only among those in sight, or at the end. Scroll the bar while a tab is held at its edge. No milestone yet.
- **Line heights in the text theme:** core's `Style` has no line height, so `TextTheme` cannot give one per style. Add it to core and layout, then `TextStyle`. No milestone yet.
- **Density for part of a tree:** a dialog may need comfortable density inside a compact window. No milestone yet.
- **Custom title bars** and **a 16-pixel icon set:** for later milestones.
