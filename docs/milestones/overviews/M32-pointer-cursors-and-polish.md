# M32 — Pointer cursors and polish

| Field | Value |
|---|---|
| ID | M32 |
| Status | Done |
| Depends on | M04, M10, M15, M16, M20 |
| Plan | [M32 plan](../plans/M32-pointer-cursors-and-polish.md) |
| Report | [M32 report](../reports/M32-pointer-cursors-and-polish.md) |

## Summary

Let an element ask for a pointer cursor, and show it on Windows, Linux and macOS, so that splitters, column edges, text, links and other controls look as users expect. Fix the small gaps in hover looks, splitters and tooltips that a review of the UI crates found at the same time.

## Why it matters

- **Users cannot see where to resize:** the pointer stays an arrow over the splitters between docked panels, and over a table's column edges. Nothing says they can be dragged.
- **There is no cursor at all today:** core has no cursor type, the session's `cursor()` is only where the pointer is, and the desktop never sets winit's cursor icon. Every control that should change the pointer cannot.
- **Controls feel dead under the pointer:** buttons, tabs and menu bar titles do not change when the pointer is over them or presses them. Users expect both on every system.
- **Splitters are mouse-only:** they cannot take focus, be moved with keys, or tell assistive tools which way they go and where they are. This breaks the keyboard and accessibility promises of [M07](M07-accessibility.md) and [M10](M10-docking.md).
- **The first release shows it:** [R01](R01-first-release.md)'s editor is built from docked panels, tables, text fields and a canvas. Its first users would notice every one of these gaps.

## What it includes

- **A cursor in core:** a small set of cursor shapes, and a way for an element to ask for one, either fixed or depending on where the pointer is inside it.
- **Choosing the cursor in the session:** the element the pointer is over, or the one that holds the pointer while it is pressed, decides. A disabled element shows the arrow. A busy one shows the busy cursor.
- **Showing it on the desktop:** each window sets winit's cursor icon when the choice changes, on Windows, Linux (X11 and Wayland) and macOS.
- **Busy states:** an element can be marked busy. Inside it the pointer shows the busy cursor, and assistive tools are told it is busy.
- **Cursors for each control that needs one:**
  - dock splitters: left-right or up-down double arrow;
  - a table's column edges: left-right double arrow;
  - text fields, the rich text editor and selectable rich text: I-beam;
  - links, and links in rich text that a click follows: hand;
  - the colour picker's area: crosshair;
  - a dock tab while it is dragged: closed hand;
  - canvases: whatever the application asks for, such as a hand while it pans.
- **Splitters:**
  - a hover look;
  - they take focus, and arrow keys move them;
  - a double-click shares the space equally again;
  - AccessKit is told their direction and position, and can move them;
  - a label that names the two panels they divide.
- **Table columns:** a double-click on a column's edge fits it to its header and the rows shown.
- **Hover and pressed looks** for buttons, icon buttons, command buttons, tabs, dock tabs and menu bar titles, with the colours from the theme.
- **Tearing off dock tabs** (added on 2026-12-07): a tab dragged out of its tab bar becomes a floating window that follows the pointer, and docks again where it is let go over a tab bar or a panel: into its tabs, or beside it near its edge. Escape puts it back. The Float and Dock buttons go; a tab's menu (right-click, the Menu key or Shift+F10) floats or docks it from the keyboard.
- **Menu bar:** while one menu is open, moving to another title opens that one.
- **Links:** underlined while the pointer is over them.
- **Tooltips:** an icon-only button, and an icon-only command button, shows its name as a tooltip, as tool palettes already do.
- **Tests and documentation:** headless tests that find the cursor an element asks for, the examples' self-tests, the guide, and checks by hand on all three systems.

## What it leaves out

- Cursors made from the application's own pictures. winit can show them, but no control needs one yet. They can be added later.
- Hiding the pointer while the user types.
- Touch and pen. They have no pointer to show.
- Resize cursors on window edges. Every Dovetail window, floating panels included, has the system's frame, which shows its own.
- A cursor over scroll bars and sliders. Each system shows the arrow there, so they keep it.
- Splitters the application makes itself, outside docking. Applications can use the same cursor API.
- Pieces of [M25](M25-pickers-and-tool-palettes.md) and [M26](M26-rich-text.md) that are not built yet. This milestone gives cursors to the colour picker and rich text as they are, and does not wait for those milestones.

## Done when

1. Over a docked splitter the pointer shows a double arrow along the way it resizes, and keeps it for the whole drag, on Windows, Linux (X11 and Wayland) and macOS.
2. Each control in the plan's cursor table asks for its cursor, and a headless test finds that cursor for each one by role and label.
3. A disabled control shows the arrow, and a busy part of a window shows the busy cursor and tells assistive tools it is busy.
4. A splitter takes focus, moves with arrow keys, shares its space equally again on a double-click, and tells AccessKit its direction and position.
5. Buttons, tabs, dock tabs, menu bar titles and links show a hover look, and buttons a pressed look, from the theme; icon-only buttons show their name as a tooltip.
6. Every example's self-test passes, and the checks by hand are recorded for Windows, Linux and macOS.
7. A dock tab dragged out of its tab bar floats in a window that follows the pointer, docks where it is let go over a tab bar or a panel, joining its tabs or beside it at its edge, stays floating outside the main window, and goes back where it was with Escape; a tab's menu floats and docks it from the keyboard.
