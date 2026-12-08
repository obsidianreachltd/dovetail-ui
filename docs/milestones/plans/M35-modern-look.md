# M35 plan — Modern look

| Field | Value |
|---|---|
| ID | M35 |
| Status | In progress |
| Overview | [M35 overview](../overviews/M35-modern-look.md) |
| Last updated | 2026-12-08 |

## Goal

Give Dovetail's controls the look of a modern professional application, such as Adobe's current applications, VS Code and the JetBrains IDEs: raised surfaces with soft shadows, rounder corners, quieter lines, lighter type, and a compact density for tool-heavy windows.

## Starting point

- **The theme ([M14](M14-theming.md))** has a colour scheme made in OKLCH from one seed colour, with surface roles from `surface_container_low` to `surface_container_highest`. It also has `Shapes` (corners of 4, 6 and 8), `Spacing` (a 4-pixel unit and a density factor), `Motion`, `TextTheme`, and a theme and look for each kind of control.
- **Hover and pressed looks ([M32](M32-pointer-cursors-and-polish.md))** fade with `use_animated` and the theme's motion. Each control mixes its own colours.
- **An element's `Style`** has a background, one `Border` (a width and a colour) and one `radius` for all four corners. Nothing can cast a shadow, and the painter has no blur.
- **The focus ring** is `focus_ring` in core's element defaults, a fixed slate colour, not the theme's.
- **Labels** are 14-point bold, "so buttons stand out". Body text is 14 point.
- **About 30 fixed corner radii** are written in the control packages, such as 4.0 and 6.0 in the docking package. A test already stops fixed colours in them (`dovetail-theme/tests/no_fixed_colours.rs`).
- **Picture tests ([M20](M20-testing-tools.md))** compare painted elements with saved pictures. They will need saving again.
- **M17's icons** are drawn on a 24-pixel grid with 2-pixel lines.

### What the three inspirations share

- **Adobe (Spectrum 2):** rounder corners, soft shadows for anything that floats, medium-weight labels, quiet greys with one accent colour, and generous spacing in dialogs.
- **VS Code:** a flat, dense window. Faint 1-pixel lines between areas, the accent colour only for focus and the selected tab, 22-pixel rows, thin scroll bars over the content, and small icons.
- **JetBrains (the new UI and its "islands" look):** docked panels as rounded islands with gaps between them on a darker background, a compact mode, rounded selection in trees and lists, and tool bars with quiet icon buttons.

All three use surfaces and shadows to say what is above what, keep lines faint, and use the accent colour sparingly. That is the look this plan aims for, with the flat look as the default for docking and islands as a theme choice (chosen on 2026-12-08, after step 11's pictures).

## Steps

1. [x] **Pictures before:** screenshots of the controls, docking, data and commands examples, in light and dark, saved for the report. Use the self-tests' windows, so the same views can be taken again after.
   - **Done on 2026-12-07,** on Windows, at 1280 by 800, in [`reports/M35-pictures/`](../reports/M35-pictures/): `before-controls-light.png` and `-dark`, `before-data-light.png` and `-dark`, `before-docking-light.png` and `before-commands-light.png`;
   - a script outside the repository opened each example, sized its window, chose dark with the example's own Dark button through UI Automation, and captured the window with `PrintWindow`. The self-tests' windows were not needed;
   - the docking and commands examples have no dark theme: they do not follow the system and have no switch. Step 15 makes them follow the system, so the after pictures have both;
   - `DOVETAIL_APPEARANCE`, set to `light`, `dark` or `high-contrast`, takes the place of the system's appearance when the desktop starts, as `DOVETAIL_LOCALE` does for the language. It was added for these pictures, and reaches applications whose theme follows the system, such as the themes example. It is in CONTRIBUTING.md, with a test;
   - what the pictures show: filled dark slate buttons with bold white text everywhere, even for the docking example's file list; panels boxed by grey lines; a wide grey splitter; tab bars as grey strips, with the selected tab told apart only by a lighter fill; fields with a grey line round them; and a flat grey menu bar;
   - found while looking: the controls example's last tab, Cursors, runs past its tab bar ([B0021](../../bugs/B0021-tab-runs-past-its-tab-bar.md)), to fix in step 10.
2. [x] **Decision:** settle and accept [D0042](../../decisions/D0042-shadows-and-corners.md), shadows and corners in `Style`.
   - 2026-12-07: checked against the painter, layout, printing and the code that sets a radius, and revised. `Edges` names its sides left and right and the layout mirrors them, so corners are named the same way rather than by start and end. Making `radius` a `Corners` changes 77 style literals and two guide samples, not none as first written. A shadow is another instance in the rectangle pipeline, so the drawing order and batches stay. Layout counts a shadow in what it paints again. Printing leaves shadows out.
   - **Done on 2026-12-07:** the user accepted D0042 as revised, with `radius` becoming `Corners`.
3. [x] **Painter:** draw a rounded rectangle with a different radius at each corner, and a soft shadow under it:
   - the shadow is worked out in the shader, as a blurred rounded rectangle, so no extra pass or texture is needed;
   - it is drawn outside the element's bounds, without changing its layout or where it is hit, and a clipping parent clips it;
   - picture tests for each corner, a large blur, a spread, an offset, and a shadow at scales 1, 1.5 and 2.
   - **Done on 2026-12-07,** with step 4, as the painter reads `Style`:
     - the rectangle instance has 20 floats: its place, colour, border colour, what it is (a box or a shadow) with its border width and blur, and four radii. The fragment shader takes the radius of the corner nearest each pixel;
     - a shadow is another instance in the same pipeline, drawn just before its element's background with the same clip, so the order and batches stay. The shader works out a Gaussian-blurred rounded box, after Evan Wallace's "Fast Rounded Rectangle Shadows": closed form across, four points down. Its quad is its shape grown by three standard deviations; the blur is at least half a pixel;
     - the focus ring takes the element's four corners;
     - tests on the GPU (`dovetail-render/tests/paint.rs`): each corner its own radius, a shadow that is soft, grey, darker near the box and moved by its offset, a moved shadow that leaves nothing behind, and corners mirrored right to left. Saved pictures (`dovetail-testing/tests/pictures.rs`) of a card round at the top with a shadow, at scales 1, 1.5 and 2, were looked at before saving;
     - the painter's GPU tests hung now and then when run on several threads. The cause was older: NVIDIA's Vulkan driver can hang when several threads make a device at once, and the larger shader made it happen more often ([B0022](../../bugs/B0022-gpu-setup-hangs-on-several-threads.md)). Making a GPU, and the painter's pipelines, now take a lock, with a test that makes 14 at once. Afterwards the stress test and the painter's tests each passed 25 runs of 25.
4. [x] **Core `Style`:** `shadow` and per-corner `radius`, as D0042 says. `Corners` is named as `Edges` is, and mirrored in a right-to-left layout as padding is. The 77 literals and two guide samples that set a radius change to `Corners::all` or `.into()`, and layout counts a shadow in what it paints again.
   - **Done on 2026-12-07,** with step 3:
     - `dovetail-core`: `Corners` (`all`, `top`, `bottom`, `left`, `right`, `max`, `mirrored`, `grown`, `scaled`, and from an `f32`) and `Shadow` (`new`, `offset`, `spread`, `reach`); `Style::radius` is a `Corners`, and `Style::shadow` is new;
     - layout: `LayoutBox::painted` is the box and its shadow's reach, used for what is painted again and by the painter to skip boxes; an element's look hashes its corners and shadow. The focus ring's corners are mirrored right to left, and the session grows each by the ring's distance;
     - printing draws four corners, mirrored right to left, and leaves shadows out. `rounded_rect_path` and `PageCanvas::rounded_rect` take one radius or `Corners`;
     - the literals were changed with `.into()`. The guide's chapter 3 samples were copied again, and its style table explains `Corners` and `shadow`. The localisation notes name `Corners` with `Edges`.
5. [x] **Measure:** M04's `scene_1000` with a shadow and round corners on every element, against without, on Windows. Record it in the report.
   - **Done on 2026-12-07.** `scene_1000` now runs the scene twice, without and with a shadow and different corners on every cell, and prints both. The first frame took 3.38 ms without and 3.55 ms with, about 4% more, so criterion 7 is met. Painting one changed cell again covers 5,500 pixels in place of 2,356, as its shadow is painted again too. The [report](../reports/M35-modern-look.md) has the table.
6. [x] **Theme values:**
   - `Elevation`: levels 0 to 3, each with a shadow and a surface role. Level 0 is the window; 1 a raised panel or card; 2 a menu, tooltip or pop-up; 3 a dialog or dragged preview. In dark themes, higher levels are also lighter, as shadows show less on dark colours;
   - `Shapes`: larger defaults (about 4, 8 and 12) and `full`, for pills and round knobs;
   - state layers: hover and pressed made by mixing the text colour over the surface at about 8 % and 12 %, as one function the controls share in place of each mixing its own;
   - the focus ring: colour, width and gap from the theme, drawn 2 pixels outside the control in the primary colour. Core's fixed default goes;
   - `Density`: compact and comfortable, setting control heights, row heights, padding and icon sizes. The existing `Spacing::density` is kept underneath;
   - `TextTheme`: labels semibold, not bold; a 13-point `ui` size for compact density; line heights for each style.
   - **Done on 2026-12-07,** in `dovetail-theme`, with tests in `tests/modern.rs` and the session's `the_focus_ring_takes_its_width_and_gap_from_the_window_style`:
     - `Elevation` (`Window`, `Raised`, `Floating`, `Dialog`), `ElevationTheme` to override each shadow or turn them all off (`flat`), and `ThemeData::elevation_look`. Shadows are black, blurred 4, 16 and 32 pixels and moved down 1, 4 and 8, and stronger in dark themes. In a dark theme the levels use `surface` up to `surface_container_highest`; in a light one they all use `surface`. High contrast sets `flat`;
     - `Shapes` are 4, 8 and 12, and `full` is 9999, which the painter turns into round ends;
     - `StateLayers` (8 % and 12 %, was 16 %), `Interaction`, and `ThemeData::state_layer`, which mixes the content into a fill or lays it over a clear one. Filled and plain buttons use it; the other controls move to it in steps 9 to 12;
     - `FocusRingTheme` (colour, width 2, gap 2). `WindowStyle` gains `focus_ring_width` and `focus_ring_gap`, which the session and painter now use in place of their own constants. The gap was 1;
     - `Density` (`Comfortable`, `Compact`), `ThemeData::with_density`, which sets `Spacing::density` to 1 or 0.75 and the `ui` text, and `ThemeData::sizes`: controls 32 or 24, rows 26 or 20, icons 20 or 16, and padding;
     - `TextTheme::ui`, 14 or 13 pixels, and labels semibold.
   - **Done differently:**
     - line heights are left out: core's text has no line height to set yet. It is in the report's follow-ups;
     - core's fixed focus ring colour stays as the look of a window with no `Theme`, as its other `WindowStyle` defaults do, since core cannot read the theme. Every window with a `Theme` takes the ring from it;
     - compact rows are 20 pixels, not VS Code's 22, as all the sizes are made from the spacing at 0.75. A theme can set `rows.height`.
7. [x] **Default themes:** go through the default light and dark schemes with the new values. Quieter neutrals with a little of the seed's hue, faint lines (`outline_variant` for most), and the accent only for focus, the selected thing and the main button. High contrast keeps strong outlines and no shadows.
   - **Done on 2026-12-07,** in `ColorScheme::from_seed`, with the test `neutrals_are_tinted_lines_faint_and_borders_seen`:
     - neutrals take 15 % of the seed's colourfulness, up to 0.008 in OKLCH, so the default blue's greys are a little blue; grey seeds stay grey;
     - light surfaces are closer together: the window at tone 99, and the containers 97, 95, 93 and 91 (were 98, and 96 to 90);
     - the dark window is less black: tone 11, and the containers 13, 16, 19 and 23 (were 6, and 10 to 22), near VS Code's and the JetBrains IDEs' greys;
     - `outline_variant`, for lines that only separate, is faint: tone 88 in light and 25 in dark (were 80 and 30). `outline`, for borders that must be seen, keeps at least 3 to 1 with every surface;
     - high contrast keeps outlines as strong as text, and has no shadows (step 6);
     - every seed's text still has WCAG AA contrast.
   - **Done differently:** using the accent only for focus, the selected thing and the main button is a matter of how controls use the colours, so it is done with the controls in steps 9 to 12.
   - **The default accent** is now a clear blue, `#2f6fdf` (`DOVETAIL_BLUE`), chosen by the user on 2026-12-07 from pictures in [`reports/M35-pictures/`](../reports/M35-pictures/): `accent-slate-*` with Dovetail's slate (`#33415c`), and `accent-blue-*` with the blue. Recorded in [D0043](../../decisions/D0043-default-accent-blue.md). The focus ring of a window with no `Theme` is the same blue.
8. [x] **Scanning test:** extend the fixed-colour test to fixed corners and heights in the control packages, then move the 30 or so fixed radii to the theme.
   - **Done on 2026-12-08,** in `dovetail-theme/tests/no_fixed_colours.rs`:
     - the new test `control_packages_take_corners_and_heights_from_the_theme` fails on a radius written as a number, and on a fixed height or least height over 2 pixels. Lines of 1 or 2 pixels, and sizes worked out from other values, are allowed. It scans the same five packages as the colour test;
     - it found 33 radii and 9 heights. Each radius now comes from `Shapes`, and so do five round ones worked out from a size: menus, pop-ups and the command palette `medium` (most were 6, now 8); tabs, menu rows, list items and small boxes `small`; slider ends, the steppers' halves and the date field's parts `extra_small`, a new value of 2; and knobs, dots, the switch's track, the progress bar and the colour picker's rings `full`;
     - heights come from `ThemeData::sizes`, which gains `mark`, 16 or 14 in compact density, for check boxes, radio buttons, the switch's knob, the slider's thumb and a menu's tick; and `track`, 4, for slider and progress tracks. The switch is two marks and 4 wide. The docking drop marker takes the row height, and the open dialog's list at least two rows;
   - **Done differently:** the progress bar is now 4 pixels high, not 8, and menus' corners are 8, not 6. Constants that set other sizes, such as the date picker's day cells, the colour picker's rings and widths, are left to steps 10 to 12.
9. [x] **Floating things:** menus, context menus, the menu bar's menus, tooltips, pop-ups, dialogs, the command palette and a dragged tab's preview use elevation in place of a border. Menus are rounded cards with the highlight as a pill inset by 4 pixels.
   - **Done on 2026-12-08:**
     - `ElevationLook` gains `border`: none when there is a shadow, and a faint line (`outline_variant`) when the theme is flat, as high contrast is;
     - menus and dialogs take their fill from their level by default: `menu_look` from `Floating`, `dialog_look` from `Dialog`. In a light theme both are the surface; in a dark one they are lighter than the window;
     - at the `Floating` level, with a shadow and no line: the menu bar's menus, context menus, a toolbar group's menu and its hidden tools, a select's list, docking's tab menu, the colour and date pickers' pop-ups, the rich text link box, and tooltips. At the `Dialog` level: dialogs and the command palette, which also has the larger corners;
     - menus are rounded cards (`medium`, 8), and their rows' highlight is a pill with `small` corners, inset by the menu's 4 pixels of padding;
     - tests: `dovetail-controls/tests/elevation.rs` (a tooltip, a select's list and a dialog, with and without a flat theme), `an_open_menu_floats_with_a_shadow_and_no_line` in `dovetail-commands/tests/looks.rs`, and the line in `dovetail-theme/tests/modern.rs`.
   - **Done differently:** Dovetail has no dragged tab's preview to raise. A dragged tab lights the part of the dock it would go to, inside the panel. A floating preview that follows the pointer would be new work, not a change of look.
10. [x] **Buttons and fields:** filled, outlined and quiet buttons; icon buttons; text fields filled or faintly outlined, with the focus ring when focused; check boxes, radio buttons, switches, sliders, the date and colour pickers, and selects.
   - **Done on 2026-12-08:**
     - `ButtonKind` (`Filled`, `Outlined`, `Quiet`) in the theme, re-exported by the controls, and `ThemeData::button_look_of`. `ButtonLook` gains `border`. `Button` takes `kind`, **outlined by default**, as the user chose on 2026-12-08: the accent fill is for the main action. Outlined and quiet buttons take the plain button's colours, and an outlined one a line in `outline`. A dialog's first button is filled and the others outlined, as before;
     - buttons, selects and date fields are at least `sizes().control` high, 32 or 24, with their content centred. Buttons keep half a spacing step above and below, so they grow when the system's text is larger. Compact density makes labels 13 pixels, as it does the `ui` text;
     - an icon button is a square as tall as a control, with its icon at `sizes().icon`, and no fill when disabled;
     - text fields work out their padding from the control height. `TextFieldTheme::filled` fills them with `surface_container_highest` and no line. The line stays `outline`, which step 7 keeps at 3 to 1 against every surface. A focused field's line is the accent, and keyboard focus adds the ring;
     - a switch's knob and a slider's thumb have the `Raised` shadow;
     - [B0021](../../bugs/B0021-tab-runs-past-its-tab-bar.md): a tab bar clips and scrolls the tabs that do not fit. `Layout::reveal` scrolls the scrolling elements around an element just enough to show it, and windows call it whenever focus moves, so the chosen tab, or a row taken to with the keys, comes into view. An element scrolled out of sight inside a scrolling element that is shown can now take focus;
     - tests: `dovetail-controls/tests/buttons_and_fields.rs` (the three kinds, heights at both densities, filled fields, and tabs that do not fit), `reveal_scrolls_just_enough_to_show_an_element` in `dovetail-layout/tests/scroll.rs`, and the label size in `dovetail-theme/tests/modern.rs`.
   - **Done differently:**
     - the examples and the guide do not yet mark their main buttons `Filled`, so all their buttons are outlined for now. That is step 15, with the guide's samples;
     - check boxes, radio buttons and the pickers kept their shapes and colours, which step 8 already took from the theme. Only their sizes follow the density.
11. [x] **Docking:**
    - panels as islands: rounded corners, a gap of one spacing step, on a background one level below. A `DockTheme` value turns islands off, for the flat look;
    - tabs: the selected tab on the panel's surface, others quiet, with no lines between them; a thin accent line on the selected tab of the focused panel only;
    - splitters live in the gaps, invisible until hovered, keeping M32's cursor and keys.
    - **Done on 2026-12-08:**
      - `DockTheme` (`islands`, off by default, `background` and `panel`) in `ThemeData::dock`, and `ThemeData::dock_look`, which gives the background, the panel's fill, the gap, the corners, a line round islands in a flat theme such as high contrast, and the flat look's line;
      - in a light theme the islands are the surface on `surface_container_highest`; in a dark one they are `surface_container_low` on the surface. Their corners are `shapes.medium`, and each tab bar is the rounded top of its island;
      - the chosen tab is on the panel's fill and joins the panel below it. The others have no fill and quieter text, and the hover layer under the pointer. Tabs are as tall as a control, with the `ui` text size;
      - a stack knows when focus is inside it, and only then does its chosen tab show a 2-pixel accent line along its top;
      - splitters and the dock's edges are the gap. A splitter has no fill until the pointer is over it or it is dragged, when it fades to the accent. In the flat look it draws a faint line down its middle. M32's cursors, keys and double-click are unchanged;
      - pictures, taken with a change to the docking example that was not kept: `M35-pictures/step11-docking-light.png`, `-dark`, `-flat` and `-compact`;
      - tests: `dovetail-docking/tests/islands.rs` (flat by default, islands, quiet tabs and the accent line, a splitter under the pointer).
    - **Done differently:**
      - the gap is 1.5 spacing steps, 6 pixels or 5 in compact density, not one step: one step, 3 pixels in compact density, is too thin to take hold of a splitter;
      - a floating stack fills its own window, so it is not an island;
      - **flat by default:** after looking at the pictures on 2026-12-08, the user chose the flat look as the default. Islands are a theme choice, `ThemeData::dock.islands`;
      - clipping is still rectangular, so content that paints its own background squares an island's lower corners. Recorded in the report's follow-ups.
12. [x] **Data views:** tables, lists and trees with the density's row height, no grid lines by default (a choice, not removed), selection as a rounded pill inset from the edges, and quieter headers.
    - **Done on 2026-12-08:**
      - rows already took `sizes().row`, 26 or 20, from step 6;
      - `RowLook` gains `inset`, one spacing step, and `radius`, `shapes.small`. A view's rows stand in from its sides by the inset, so a selected or hovered row is a rounded pill. Table rows are pills too, and their header stands in as far, so headers stay over their cells;
      - `RowTheme::grid`, off by default, draws a line down the end and along the foot of each table cell, in the row line's colour. Before, tables had no grid lines at all, so this is a new choice rather than one kept;
      - table headers have no fill by default, medium-weight text in `on_surface_variant`, and a faint line under them;
      - the docking example's self-test now finds a tab's title at any depth, as step 11 put it in a box under the accent line;
      - pictures: `M35-pictures/step12-data-light.png` and `-dark`. No row is selected in them; the test checks the pill;
      - tests: `dovetail-data/tests/modern_rows.rs` (row heights at both densities, the inset pill, quiet headers over their cells, and grid lines as a choice). The data example's dark check now looks for the dark theme's line colour, as headers no longer have a fill.
    - **Done differently:** there were no grid lines to keep, so `RowTheme::grid` adds them.
13. [x] **Scroll bars:** thin, over the content, and wider while hovered or dragged, as in VS Code and macOS. Systems set to always show scroll bars keep them always shown ([M18](M18-system-settings-and-motion.md)).
    - **Done on 2026-12-08:**
      - M15 had already made bars float over the content, 4 pixels thin, and 12 wide under the pointer or while dragged. They were always shown on Windows and Linux ([D0021](../../decisions/D0021-everyday-controls-foundations.md));
      - the user chose on 2026-12-08 that bars follow each system's setting for hiding them. [D0044](../../decisions/D0044-scroll-bars-follow-the-system.md) records it, and replaces only that part of D0021. The user accepted it on 2026-12-08;
      - Windows reads `DynamicScrollbars` under `HKCU\Control Panel\Accessibility` ("Always show scrollbars"): 0 keeps bars shown, anything else, or nothing, hides them. GNOME reads `overlay-scrolling`; where it cannot be read, bars stay shown. macOS is unchanged;
      - hidden bars show while the content scrolls and for a second after, under the pointer, and while dragged, as on macOS before;
      - the session fades bars in and out and widens and narrows them over 120 ms, the theme's short motion, eased out, and asks to be drawn each frame while they move. With less motion they change at once. `dovetail_session::Settings` gains `reduce_motion`;
      - layout's new `ShownScrollbar` carries a bar with how far it is widened and shown, from 0 to 1. `Session::scrollbars`, `PaintInput::scrollbars` and the desktop's `scrollbars` for tests use it. The painter grows the thumb from 4 to 8 pixels, and fades the thumb and the track;
      - tests: `dovetail-session/tests/scroll_bars.rs` (fading in and out, widening, less motion), half-wide, half-shown and hidden bars in the painter's GPU test, and each system's setting in `system_settings.rs`.
    - **Done differently:** no pictures, since a bar is hidden until it is used. The painter's test checks how it is drawn.
14. [x] **Icons at the compact size:** check M17's icons at 16 pixels in compact density. If 2-pixel lines are too heavy there, draw them with lighter lines at small sizes, rather than a new set.
    - **Done on 2026-12-08:** every icon in the set was drawn at 16 and 20 pixels and looked at, enlarged. At 16 pixels a line of 2 on the 24-unit grid is about 1.3 pixels, and every icon reads clearly. The densest (the grid, the magnet, the hand and the palette) are a little heavy but still clear. No lighter lines are needed. The sheet is `M35-pictures/step14-icons-16.png`.
15. [x] **Examples and the guide:** the docking and commands examples follow the system's light or dark mode; the docking example shows compact density with islands; the themes example can switch density, islands and the flat look. Copy the guide's samples again and check its pictures and text.
    - **Done on 2026-12-08:**
      - the docking and commands examples are inside a `Theme` with the light and dark themes, so they follow the system. The commands example's fixed grey text now takes `on_surface_variant`;
      - the docking example is at compact density. Its file list's buttons are quiet;
      - the main action is `ButtonKind::Filled` in the counter, form, controls, languages and multi-window examples, in `dovetail new`'s project, and in the guide: chapter 1's button, the Add buttons, the Done buttons, and the red Remove buttons, which show the error colour only when filled;
      - the themes example has three switches: Compact, Islands, shown on a small dock of three panels, and Flat, which turns shadows off. Its self-test has a step with all three on, which checks the button height and the tab bars' corners;
      - the guide's samples were copied again. Chapter 1 explains `kind`, and chapter 3 says why the Remove button is filled. The guide has no pictures to change.
    - **Done differently:** the docking example uses the flat look, the default the user chose after step 11, not islands. The themes example shows islands.
16. [x] **Contrast test:** text, placeholder text, disabled text and the focus ring against their surfaces, in the default light, dark and high contrast themes.
    - **Done on 2026-12-08:**
      - `dovetail-theme/tests/contrast.rs` checks the light and dark themes and their high contrast forms, on ten surfaces: the surface, the four containers, raised panels, menus, dialogs, tab bars and dock panels. Colours with alpha are blended as the painter blends, in linear light;
      - text and quieter text (placeholders, quiet tabs and headers) are at least 4.5 to 1; text on filled buttons, selected rows and tooltips too; the focus ring, `outline` and a switch that is off are at least 3 to 1 (WCAG 1.4.11); disabled text is at least 2 to 1, and always quieter than text; high contrast has no shadows and a line round raised things, menus, dialogs and islands;
      - the test found that disabled text, 38% of the text colour, was 1.56 to 1 in the light theme and 6.15 to 1 in the dark one, because the painter blends in linear light. It is now a solid colour, 42% of the way from the surface to the text in sRGB: about 2.6 to 1 in light and 3.5 to 1 in dark.
17. [x] **Pictures after:** the same screenshots as step 1, in the report, side by side.
    - **Done on 2026-12-08:** the controls, data, docking and commands examples, light and dark, are `M35-pictures/after-*.png`, beside the pictures before in the report. Every picture test still passed, so none was saved again.
18. [ ] **Checks by hand** on Windows, Linux (X11 and Wayland) and macOS: the looks at scales 1, 1.5 and 2, light and dark, both densities, high contrast, and less motion.
    - 2026-12-08: the checks by hand passed on macOS and on Linux (X11 and Wayland).
    - Still to do: the checks by hand on Windows.

## Prototypes and open decisions

- **[D0042](../../decisions/D0042-shadows-and-corners.md): shadows and corners in `Style`.** Accepted on 2026-12-07, after it was revised in step 2 against the code: corners are named as `Edges` is, and the radius becomes `Corners`, which changes 77 literals.
- **Islands or flat by default.** Decided on 2026-12-08, after the pictures from step 11: the flat look is the default for docking, and islands are a theme choice.
- **The default accent colour.** Decided on 2026-12-07: a clear blue, `#2f6fdf`, in place of the slate, after pictures of both in step 7 ([D0043](../../decisions/D0043-default-accent-blue.md)).
- **Which densities controls get by default.** Compact suits the editor and docking; comfortable suits forms and dialogs. A dialog may need comfortable inside a compact window, so density may need to be set for part of a tree, as the theme can be.

## Risks

- **A shadow costs pixels.** A large blur covers many pixels for each element. Measure in step 5; if it is slow, limit how far a shadow reaches, or draw shadows only for raised elements.
- **Picture tests all change.** Save them again once, in step 17, and look at each before saving.
- **Changing `Style` and `Shapes` breaks applications.** Keep `radius` taking one number, and add fields with defaults. List what changes for applications in the report.
- **A softer look can lose contrast.** The contrast test in step 16, and high contrast with outlines, guard against it.
- **Looks are a matter of taste.** Show the user the pictures from steps 9 to 12 as each is done, rather than all at the end.

## Testing

- **Picture tests** for corners and shadows (step 3), and for one control of each kind after the change.
- **Headless tests** with `TestUi`: the theme's values reach each control, densities change heights, the focus ring comes from the theme, and islands can be turned off.
- **Scanning tests:** no fixed colours, corners or heights in the control packages.
- **A contrast test** for the default themes.
- **Every example's self-test,** in both densities.
- **A measurement** of `scene_1000` with and without shadows.
- **Checks by hand** on Windows, Linux (X11 and Wayland) and macOS, in step 18.

## Done when

Copied from the overview. Change it in the overview first, then copy it here.

1. An element can cast a shadow and have a radius for each corner, drawn the same on Windows, Linux and macOS, checked by picture tests.
2. The theme gives elevation, corner, hover and pressed, focus ring and density values, and the control packages take every colour, corner and height from it, checked by a scanning test.
3. Menus, tooltips, dialogs, pop-ups and a dragged tab's preview stand out by elevation, not by a border, in the default themes.
4. Every control in the controls, docking, data and commands examples has the new look, shown by screenshots in light and dark, before and after, in the report.
5. Text and the focus ring in the default light and dark themes meet WCAG AA contrast, checked by a test, and the high contrast theme still outlines every control.
6. Compact density makes the docking example's tabs, rows and buttons smaller, checked by a test, and every example's self-test passes in both densities.
7. M04's 1,000-element scene, with a shadow and rounded corners on every element, paints its first frame in no more than twice the time it takes without them, measured and recorded on Windows.
