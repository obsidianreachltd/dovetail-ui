# M15 — Everyday controls

| Field | Value |
|---|---|
| ID | M15 |
| Status | In progress |
| Depends on | M07, M08, M14 |
| Last updated | 2026-12-30 |

## Summary

The controls almost every desktop application needs: scrollbars, check boxes, radio buttons, drop-downs, number fields, sliders, tooltips, context menus and a few smaller pieces. Forms and inspectors need them, and the data views in [M16](M16-data-views.md) are built from them.

## Scope

- **In:** scrollbars on every `Style::scroll` element.
- **In:** check box, radio group, drop-down, number field, slider, tooltip.
- **In:** context menus from right-click, the Menu key or Shift+F10, built from `Commands`.
- **In:** status bar, tabs outside docking, collapsible section, separator, link.
- **In:** for every control: AccessKit role, name, value and state; theme looks; a disabled state; an example.
- **Out:** lists, trees, tables and the property grid: [M16](M16-data-views.md).
- **Out:** icons in buttons and menus: [M17](M17-icons-and-images.md).
- **Out:** date, time and colour pickers: [M25](M25-pickers-and-tool-palettes.md).
- **Out:** toast notifications: after [R01](R01-first-release.md).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Every scrolling element shows a scrollbar that can be dragged, and a track click moves one page. | Met | `dovetail-layout/tests/scrollbars.rs`; `examples/controls --self-test` |
| 2 | Check boxes, radio groups, drop-downs, number fields and sliders work with the pointer and with the keyboard alone. | Met | `dovetail-controls/tests/everyday.rs`; self-test |
| 3 | A tooltip shows on hover and on focus, and assistive tools read it. | Met | controls tests; AccessKit tree test in `dovetail-desktop` |
| 4 | A right-click opens a context menu of commands, with shortcuts, and greyed items cannot be chosen. | Met | `dovetail-commands/tests/context_menu.rs` |
| 5 | Every new control has the right AccessKit role and state, checked on the AccessKit tree. | Met | AccessKit tree tests in `dovetail-desktop` |
| 6 | The example shows every control in light and dark, and its self-test uses each one. | Met | `examples/controls --self-test` (27 steps) |

## Decisions

### D0021 — Everyday controls: scrollbars, context menus and tooltips (Accepted, 2026-11-23)

When bars are shown was replaced by [D0044](M35-modern-look.md): bars follow each system's hide setting (Windows `DynamicScrollbars`, macOS `NSScroller`, GNOME `overlay-scrolling`) and fade. The rest stands.

- **Decision:** scrollbars are drawn by layout and the painter, not a component. Layout works out a bar for each `Style::scroll` element whose content is larger; the painter draws it in the window style's colours; the window drags it. `Style::scrollbars(false)` turns bars off (single-line text fields do).
- **Decision:** bars float over the content's edge, thin, wider under the pointer. They take no space, so layout does not change when one appears.
- **Decision:** context menus are drawn by Dovetail, as a layer built from `Commands`, like the drawn menu bar.
- **Decision:** tooltips are a wrapper component, `Tooltip`. Core gains hover and focus-within callbacks, and a description assistive tools read.
- **Consequences:** every scrolling element has a bar for free, moving in the same frame as the content.
- **Consequences:** bar dragging is in the window, so it is tested through the desktop's test functions.
- **Consequences:** context menus look the same everywhere and can be self-tested, but not exactly like the system's.
- **Consequences:** any element, the application's own included, can have a tooltip.
- **Rejected:** a `Scroll` control built from elements: the bar lags a frame, and plain scroll elements get none.
- **Rejected:** bars that take space: layout runs twice when content first overflows.
- **Rejected:** system pop-up menus (`TrackPopupMenu`, `NSMenu`): more platform code, hard to self-test.
- **Rejected:** a `tooltip` property on each control: only Dovetail's controls would have one.

### D0062 — A highlight follows the pointer only when the pointer moves (Proposed, 2026-12-30)

- **Decision:** `Element::on_pointer_enter` is called when the user moves the pointer onto the element. It is not called when layout or scrolling puts the element under a still pointer. The pointer's next move over it is then told.
- **Decision:** every element under the pointer that asks is told, nearest first, as with `on_hover`. A move to where the pointer already is does not count.
- **Decision:** the lists where the pointer and the keys move one highlight use it in place of `on_hover`: open menus and submenus, `Select`, a tool palette's groups, the list of hidden tabs and the dock's tab menu.
- **Why:** a list opened from the keyboard under a resting pointer highlighted the item there, and Enter chose it.
- **Consequences:** a context menu opened under the pointer highlights nothing until the pointer moves.
- **Consequences:** after the wheel scrolls a list, the highlight stays on its item until the pointer moves.
- **Consequences:** `on_hover` is unchanged. Buttons, tooltips and rows that only look different under the pointer still use it.
- **Rejected:** changing when `on_hover` is told: a button that moves away from a still pointer would stay lit.
- **Rejected:** a reason given to `on_hover`: it breaks every use, for the few that need it.
- **Rejected:** `on_pointer_move` ([D0054](M09-custom-gpu-canvas.md)): it is also told after layout, and of every move.

## Built

- `dovetail-core` `element.rs`: `on_hover` (a layer counts as inside its element), `on_focus_within`, `description` (an element with no role gives it to the first inside with one), `expanded`, `mixed`, `text_value`, `range` with `value_in` and `ValueRange`, `on_context_menu`.
- Roles: radio button and group, combo box, spin button, slider, tooltip, link, status bar, separator (AccessKit's splitter, as in ARIA).
- `AccessAction::Increment`, `Decrement`, `SetNumber`; `NamedKey::ContextMenu`.
- `Style::scrollbars` (true by default); scrollbar colours in `WindowStyle`.
- `crates/dovetail-layout/src/scroll.rs`: `Layout::scrollbars`, `scrollbar_at` (ignores bars under a layer), `scroll_to`.
- Painter draws each bar right after the last box inside its element: over content, under layers. 4 pixels wide, 12 with track under the pointer or dragged.
- Desktop: thumb drag, page on track click, scroll position and range to AccessKit.
- Desktop input: hover checked after every pointer move and layout, telling only changed elements; focus within; right-click asks the nearest `on_context_menu`; Menu key and Shift+F10 ask the one round the focused element, opening below it; AccessKit Expand and Collapse press an element that opens and closes.
- `crates/dovetail-controls/src/`: `CheckBox`, `RadioGroup` (only the chosen button is a Tab stop; arrows, Home, End move choice and focus), `Select` (closed, arrows and letters change the choice at once, as on Windows), `NumberField`, `Slider`, `Tooltip` (`TOOLTIP_DELAY` 500 ms; Escape hides), `StatusBar`, `Tabs`, `Collapsible`, `Separator`, `Link`.
- `crates/dovetail-commands/src/context.rs`: `ContextMenu`, with the menu bar's `MenuItem`s and rows.
- `dovetail-theme`: `CheckTheme`, `SliderTheme`, `TooltipTheme`, `check_look`, `slider_look`, `tooltip_look`; bars use the outline colour on a high container.
- `examples/controls`: every control, a scrolling list with a context menu, a status bar, light and dark; `--self-test` of 27 steps.
- `Element::on_pointer_enter` (D0062): `Session::update_entered` tells the elements that `Layout::pointer_enter_targets_at` finds. Tests in `crates/dovetail-session/tests/pointer_enter.rs` and `crates/dovetail-commands/tests/still_pointer.rs`, and in the tests of each other list.
- Tests: `crates/dovetail-layout/tests/scrollbars.rs`, `crates/dovetail-controls/tests/everyday.rs`, `crates/dovetail-commands/tests/context_menu.rs`, AccessKit tree tests in `crates/dovetail-desktop/src/access.rs`, GPU bar test in `crates/dovetail-render/tests/paint.rs`.

## Left to do

- [ ] Windows: check the look of scrollbars by hand in `examples/controls`, and that they follow the "Always show scrollbars" setting. Done on Linux and macOS.

## Notes

- Right-clicks reach a context menu through `Element::on_context_menu`, not the pointer handler. Only the nearest element with a pointer handler gets the pointer, so a pointer handler cannot be used to catch right-clicks for a menu.
- Hover runs on every pointer move: it walks only the boxes under the pointer.
- Bars over content can cover the last pixels of a row; they are thin except under the pointer.
- A press on a radio button or a tab moves focus to it: only the chosen one is a Tab stop, so otherwise focus would stay where it was.
- A column with `Align::Stretch` stretches its children once its width is known, so content-wide lists and menus with a smallest width get full-width rows.

## Follow-up

- `Align::Stretch` overrides fixed sizes across, unlike CSS. Changing that touches every layout.
- An underline for links, which needs text decoration in the painter.
- Draw the check mark as a shape rather than the "✓" character, with [M17](M17-icons-and-images.md)'s icons.
