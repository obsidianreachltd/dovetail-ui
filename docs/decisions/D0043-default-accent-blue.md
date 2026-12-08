# D0043 — The default accent: a clear blue

| Field | Value |
|---|---|
| ID | D0043 |
| Status | Accepted |
| Date | 2026-12-07 |

## Context

[D0020](D0020-default-theme-look.md) made the default seed a deep slate blue, #33415C. In M35, step 7, the default colours became quieter: tinted neutrals, faint lines and a less black dark theme. Next to them, and in pictures of the controls and docking examples, the slate looked heavy and a little dated. Adobe Spectrum 2, VS Code and the JetBrains IDEs use a clear blue for focus, the selected thing and the main button. This record replaces only D0020's choice of the seed colour. The rest of D0020 stands.

## Decision

- **The default seed is a clear blue, #2F6FDF** (`DOVETAIL_BLUE`, which replaces `DOVETAIL_SLATE`).
- **The light theme still keeps the seed as its primary colour,** so its main buttons are exactly this blue. White text on it has a contrast of about 4.7 to 1. The dark theme takes the usual tones, so its buttons are a light blue.
- **The focus ring without a theme** is the same blue, in core's `WindowStyle` and the painter's `FOCUS_RING`.

## Consequences

- The default look is brighter and closer to current design systems. With step 7's neutrals, the accent is the only strong colour.
- Neutrals take a little of the seed's hue, so the default greys are a little blue.
- Every text role in every scheme is still checked for WCAG AA contrast.
- Applications that use `DOVETAIL_SLATE` rename it to `DOVETAIL_BLUE`, or seed their theme with #33415C to keep the old look.

## Alternatives considered

- **Keep the slate, #33415C:** calm, but heavy and dated next to the quieter surfaces, and too close to the text colour to mark focus and selection clearly.
- **The old bright blue, #1E66F5 ([D0019](D0019-theming-foundations.md)):** more saturated, and it looked dated with the old surfaces. #2F6FDF is a little softer.
