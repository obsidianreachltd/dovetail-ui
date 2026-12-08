# B0021 — A tab runs past the end of its tab bar when the bar is too narrow

| Field | Value |
|---|---|
| ID | B0021 |
| Status | Fixed |
| Severity | Low |
| Milestone | M35 |
| Found on | 2026-12-07 |
| Platform | All |

## Summary

When `Tabs` has less room than its tabs need, the last tab is drawn past the end of the bar's background and past the edge of the box around it.

## Steps to reproduce

1. `cargo run -p example-controls`, with the window 1280 by 800 logical pixels.
2. Look at the tabs on the right: General, Advanced, Pickers and Cursors.

## Expected

The tabs fit in the bar, or the bar scrolls or shows a way to reach the tabs that do not fit, and nothing is drawn outside the box.

## Actual

The bar's background ends after Pickers. Cursors is drawn after it, outside the box the tabs are in.

## Notes

Found in the "before" pictures for M35 step 1: `docs/milestones/reports/M35-pictures/before-controls-light.png`. The tabs are laid out in a row that does not shrink, wrap or clip. M35 redraws the tabs in step 10, so it is fixed there.

## Fix

Fixed on 2026-12-08, in M35 step 10, not yet committed. The tab bar clips and scrolls the tabs that do not fit, with no scroll bar. Windows now scroll the element that takes focus into view (`Layout::reveal`), so choosing a tab with the arrow keys, Home or End shows it. An element scrolled out of sight inside a shown scrolling element can take focus, so the chosen tab can be focused before it is scrolled to. The test `tabs_that_do_not_fit_stay_in_their_bar_and_come_into_view` in `dovetail-controls/tests/buttons_and_fields.rs` covers it.
