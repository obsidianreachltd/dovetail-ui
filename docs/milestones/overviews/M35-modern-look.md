# M35 — Modern look

| Field | Value |
|---|---|
| ID | M35 |
| Status | In progress |
| Depends on | M10, M14, M15, M16, M32 |
| Plan | [M35 plan](../plans/M35-modern-look.md) |
| Report | [M35 report](../reports/M35-modern-look.md) |

## Summary

Give Dovetail's controls the look of a modern professional application, such as Adobe's current applications, VS Code and the JetBrains IDEs: raised surfaces with soft shadows, rounder corners, quieter lines, lighter type, and a compact density for tool-heavy windows.

## Why it matters

- **The controls look dated.** On 2026-12-07, after M32, the user found that the UI looks like the late 1990s. The theme and the painter show why: nothing can cast a shadow, so menus, tooltips and dialogs are told apart only by lines and fills; corners are small and the same on every side; labels are bold; and tabs, rows and fields are drawn with lines.
- **The applications Dovetail is for** are editors and tools with many panels, like the PCB editor. Their users compare them with Photoshop, VS Code and IntelliJ, which all changed their looks in the last few years.
- **Some of it changes public types,** such as an element's corners and the theme's shapes. That is cheaper before the first release ([R01](R01-first-release.md)) than after it.
- **Later work builds on it.** Custom title bars, a new icon set and theme files can all use the elevation, corner and density values this milestone adds.

## What it includes

- **Shadows:** an element can cast a soft shadow, drawn by the GPU, as [D0042](../../decisions/D0042-shadows-and-corners.md) decides.
- **Corners:** each corner of an element can have its own radius, so a tab can be round at the top and square at the bottom. Corners follow the reading direction, as M22's layout does.
- **Theme values:**
  - elevation levels, each a shadow and a surface colour;
  - larger default corners, with a "full" size for pills;
  - hover and pressed looks made by mixing a colour over the surface, the same for every control;
  - a focus ring from the theme;
  - densities: compact for tool windows, comfortable for forms;
  - type with lighter labels, a 13-point size for dense UI, and line heights.
- **Every control redrawn** with these values:
  - buttons, text fields, check boxes, switches, sliders and pickers;
  - menus, the menu bar, tooltips, dialogs and the command palette;
  - tabs, dock tabs, dock panels and splitters;
  - tables, lists and trees, and scroll bars.
- **Docked panels flat or as islands:** flat by default, meeting at faint lines as in VS Code. A theme can turn on islands, as in the JetBrains IDEs' newer look: rounded panels with a small gap between them on a darker background. The user chose flat as the default on 2026-12-08, after the pictures from step 11.
- **No fixed shapes in the control packages:** corners, spacing and heights come from the theme. A test scans for them, as one already does for colours.
- **Contrast:** a test checks that text and the focus ring in the default light and dark themes meet WCAG AA. High contrast keeps outlines where other themes use shadows.
- **Pictures:** screenshots of the controls, docking, data and commands examples, before and after, in light and dark, in the report.

## What it leaves out

- **Custom title bars,** with menus and tool bars in the window's title bar as VS Code and IntelliJ have. This needs work in `dovetail-desktop` on each system; it is a follow-up for a later milestone.
- **A new icon set** drawn for 16 pixels, as IDEs use. M17's icons are kept; this milestone only checks that they look right at the compact size.
- **See-through and blurred backgrounds,** such as Windows' Mica and macOS's vibrancy.
- **Theme files** that an application or user loads at run time. Themes are still made in code ([M14](M14-theming.md)).
- **Animated layout,** such as panels that slide open.

## Done when

1. An element can cast a shadow and have a radius for each corner, drawn the same on Windows, Linux and macOS, checked by picture tests.
2. The theme gives elevation, corner, hover and pressed, focus ring and density values, and the control packages take every colour, corner and height from it, checked by a scanning test.
3. Menus, tooltips, dialogs, pop-ups and a dragged tab's preview stand out by elevation, not by a border, in the default themes.
4. Every control in the controls, docking, data and commands examples has the new look, shown by screenshots in light and dark, before and after, in the report.
5. Text and the focus ring in the default light and dark themes meet WCAG AA contrast, checked by a test, and the high contrast theme still outlines every control.
6. Compact density makes the docking example's tabs, rows and buttons smaller, checked by a test, and every example's self-test passes in both densities.
7. M04's 1,000-element scene, with a shadow and rounded corners on every element, paints its first frame in no more than twice the time it takes without them, measured and recorded on Windows.
