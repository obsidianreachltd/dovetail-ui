# D0044 — Scroll bars hide as each system's setting says

| Field | Value |
|---|---|
| ID | D0044 |
| Status | Accepted |
| Date | 2026-12-08 |

## Context

[D0021](D0021-everyday-controls-foundations.md) made scroll bars float over the content's edge, thin, and wider under the pointer. It also made them always shown on Windows and Linux, and hidden when not scrolling only on macOS with its usual setting. In M35, the modern look, step 13 asks for scroll bars as in VS Code and macOS: out of sight until they are needed, unless the system is set to always show them. Windows 10 and 11 and GNOME each have such a setting, and hide scroll bars by default. A bar that appears or widens at once also looks abrupt next to controls that now fade with the theme's motion. This record replaces only D0021's rule on when bars are shown. The rest of D0021 stands.

## Decision

- **Scroll bars follow each system's setting for hiding them:**
  - **Windows:** `DynamicScrollbars` under `HKCU\Control Panel\Accessibility`, which Settings shows as "Always show scrollbars". 0 keeps bars shown. Any other value, or none, hides them, as Windows does by default;
  - **macOS:** `NSScroller`'s preferred style, as before;
  - **Linux:** GNOME's `overlay-scrolling` in `org.gnome.desktop.interface`. True, its default, hides them. Where it cannot be read, bars stay shown.
- **Hidden bars show** while the content scrolls and for a second after, while the pointer is over a bar, and while one is dragged. This is unchanged from D0021's macOS rule.
- **Bars fade in and out, and widen and narrow smoothly,** over the theme's short motion. With less motion ([M18](../milestones/plans/M18-system-settings-and-motion.md)) they change at once.

## Consequences

- On every system, bars take no room and draw no notice until they are needed, unless the user has asked to always see them. Users who set "Always show scrollbars" or turned off overlay scrolling keep them shown.
- On Windows and GNOME with their default settings, a bar is hidden until the content is scrolled or the pointer reaches it. Someone who does not know a view scrolls may not see that it does. This is how those systems' own applications behave.
- Windows and GNOME read one more setting, and a change to it reaches open windows as the other settings do.
- The session keeps how far each bar has faded and widened, and asks to be drawn again until the motion ends.

## Alternatives considered

- **Keep D0021: always shown on Windows and Linux.** Clear, but against those systems' own settings, and busier than the look M35 aims for.
- **Always hide them, whatever the system says.** Simpler, but it ignores users who asked to see scroll bars, which is an accessibility setting on Windows.
- **Show bars while the pointer is anywhere over the scrolling element,** as some web pages do. Busier, and not what Windows, macOS or GNOME do.
