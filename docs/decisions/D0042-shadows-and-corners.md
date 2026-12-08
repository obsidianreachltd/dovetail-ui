# D0042 — Shadows and corners: one soft shadow and four corner radii in an element's style, drawn in the shader

| Field | Value |
|---|---|
| ID | D0042 |
| Status | Accepted |
| Date | 2026-12-07 |

## Context

[M35](../milestones/overviews/M35-modern-look.md) gives Dovetail's controls a modern look. Modern design systems, such as Adobe's Spectrum, VS Code's and the JetBrains IDEs', say what is above what with soft shadows, and shape tabs and cards with corners that differ.

An element's `Style` has one `radius: f32` for all four corners and no shadow. The painter draws every rectangle, with its corners and border, as one instance in one pipeline, working out a signed distance in the fragment shader; it has no blur. So menus, tooltips and dialogs can be told apart only by lines, and a tab cannot be round at the top and square at the bottom.

What else this touches, found in the code on 2026-12-07:

- **Layout** finds what to paint again by hashing each element's look and comparing its visible rectangle. A shadow paints outside that rectangle.
- **Right to left** ([M22](../milestones/overviews/M22-localisation.md)): `Edges` names its sides left and right, and the layout mirrors each child across its parent, so `left` padding is on the right in a right-to-left layout.
- **Printing** ([M24](../milestones/overviews/M24-printing.md)) draws an element's rounded rectangle as a path, through each system's print path, which has no blur.
- **Code that sets a radius:** 77 style literals in the crates and examples, and two of the guide's samples, write `radius: <number>`.

## Decision

`Style` gains a shadow, and its radius becomes four corners. The painter draws both in its rectangle pipeline, with no extra pass.

- **`shadow: Option<Shadow>`.** A `Shadow` has a colour, an offset, a blur and a spread, in logical pixels, as a CSS box shadow has. One shadow is enough for the looks M35 aims for; each of the theme's elevation levels gives one.
- **`radius: Corners`.** `Corners` has `top_left`, `top_right`, `bottom_right` and `bottom_left`, named as `Edges` names its sides. A right-to-left layout mirrors them, as it mirrors padding. `Corners::all(r)` rounds all four the same, and `Corners` comes from an `f32`, so a literal writes `radius: Corners::all(4.0)` or `radius: 4.0.into()`.
- **Drawing:** a shadow is another instance in the rectangle pipeline, drawn just before its element's background, so the order of what is drawn, and the batches, stay as they are. Its fragment shader works out a rounded rectangle blurred by a Gaussian, with a closed-form approximation. The rectangle instance gains the four radii, and a value saying whether it is a shadow.
- **Layout and hits:** a shadow changes neither. It is clipped by a clipping parent, as the element is, so a raised thing that must not be clipped goes in a layer, as menus already do. It fades with the element's opacity.
- **What is painted again:** an element's look includes its shadow and corners, and the area it paints grows by its shadow's offset, spread and blur, so a change or a move paints the shadow's old and new places.
- **High contrast and printing:** the theme leaves shadows out in high contrast, and keeps lines. Printing leaves shadows out, as paper has no layers, and draws the four corners.

## Consequences

- Menus, tooltips, dialogs, cards and dock islands can be raised without lines.
- Tabs, segmented groups and the ends of a pill can have the corners they need.
- The rectangle's fragment shader does more work for every rectangle, and a shadow covers more pixels than its element. M35 measures this with M04's 1,000-element scene.
- The 77 literals and two guide samples that set a radius change to `Corners::all` or `.into()`. M35 step 8 moves most of the crates' ones to the theme anyway. Code that reads `style.radius` as a number (five places) reads a corner or `Corners::max`.
- Picture tests of blurred edges may differ a little more between GPUs; their tolerance is checked in M35 step 3.

## Alternatives considered

- **Keeping `radius: f32` and adding `corners: Option<Corners>`.** Nothing would break, but two fields would say the same thing, and which one wins would need explaining.
- **Corners named by start and end.** Clearer for right-to-left text, but `Edges` uses left and right and the layout mirrors them, so the two would not match.
- **A list of shadows,** as CSS allows. Two shadows (a sharp one near and a soft one far) look a little better, but double the work for every raised element. A second one can be added later without changing the first.
- **Shadows by blurring a texture** in a second pass. It allows any shape, but costs a pass and memory for each window, and Dovetail's shapes are rounded rectangles.
- **Nine-patch shadow images** drawn once and stretched. Cheap, but blur and corners must be fixed in advance, and they look wrong when scaled.
- **Shadows only in the theme's controls,** drawn as extra elements. No change to `Style`, but each control would build its own, and applications could not raise their own cards.
