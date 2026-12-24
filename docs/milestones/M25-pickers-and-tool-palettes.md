# M25 — Pickers and tool palettes

| Field | Value |
|---|---|
| ID | M25 |
| Status | In progress |
| Depends on | M10, M15, M17 |
| Last updated | 2026-12-24 |

## Summary

Adds the controls that tools and editors need beyond the everyday ones: date and time pickers, a colour picker, toggle buttons, button groups, and tool palettes like those in drawing programs. Commands can now be on or off, so menus show ticks and toolbars show pressed buttons. Editors such as [R01](R01-first-release.md)'s PCB editor need a tool palette, and [M26](M26-rich-text.md)'s formatting toolbar is built from these toggles and groups.

## Scope

- **In:** commands that are on or off, or one of a group, shown in menus, toolbars, the palette and to assistive tools.
- **In:** `ToggleButton` and `ButtonGroup` (one choice, several or none), one Tab stop, arrow keys.
- **In:** toolbar overflow into a More menu.
- **In:** `ToolPalette`: one tool chosen, grouped tools, letter keys, tooltips, in a dock panel or floating.
- **In:** date field with a calendar, time field, colour picker and colour button.
- **In:** roles, theme looks, disabled states, and examples with self-tests.
- **Out:** dates in the user's format and language: [M22](M22-localisation.md) (now done; the pickers use it).
- **Out:** the system's own colour and date dialogs ([D0002](M00-workspace-foundation.md)).
- **Out:** picking a colour from the screen.
- **Out:** time zones and non-Gregorian calendars.
- **Out:** rich text and its formatting toolbar: [M26](M26-rich-text.md).
- **Out:** a ribbon.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A command that is on or off shows its state in menus, the toolbar, context menus and the tool palette, and assistive tools read it. | Met | `crates/dovetail-commands/tests/state.rs`; AccessKit tree test in `crates/dovetail-desktop/src/access.rs`; ticks in the macOS menu bar checked by hand. |
| 2 | Toggle buttons and button groups, with one choice, several or none, can each be used with the pointer and with the keyboard alone. | Met | `crates/dovetail-controls/tests/pickers.rs`; `example-controls --self-test`. |
| 3 | A toolbar too narrow for its buttons puts the rest in a menu at its end, and every one can still be run. | Met | `state.rs`; `example-drawing --self-test`. |
| 4 | In the tool palette a tool can be chosen by a click, by its letter key, and from its group by a click on the mark, a long press, a right-click and the keyboard. It works in a floating panel. | Met | `state.rs`; drawing self-test floats the palette in its own window. |
| 5 | A date, a time and a colour can each be chosen with the pointer, with the keyboard alone and by typing, and a typed value out of range is refused. | Met | `pickers.rs`; controls self-test. |
| 6 | Every new control has the right AccessKit role and state, checked by tests on the AccessKit tree. | Met | AccessKit tree test in `access.rs`. |
| 7 | The examples show every new control in the light and dark themes, and their self-tests use each one. | Met | Controls and drawing self-tests; checks by hand on Linux and macOS (Windows still to do). |

## Decisions

### D0030 — Command state, toolbar overflow by measuring, and pickers drawn with images (Accepted, 2026-11-27)

- **Command state lives in `Commands`:** three kinds. A plain command. A toggle (`define_toggle`), which running turns over; its `run` gets the new state. A choice (`define_choice`), one of a named group; running it makes it the one on. The first choice of a group starts on; a command defined again keeps its state.
- **Reading and setting state:** `set_on`, `on_when` (a rule read where the command is shown, like `enabled_when`), `is_on`, `chosen`, `group`. `CommandInfo` has `on: Option<bool>` (`None` for plain) and `group: Option<String>`; `CommandInfo::missing` stands for an undefined id.
- **Not an edit:** turning a command over does not go through `History`. A command whose state belongs to a document can still make an edit in what it runs.
- **Toolbar overflow:** `Toolbar { overflow: true }` fills its width, wraps each child in a box that reports its width with `on_size`, keeps the widths in state, and builds only the children that fit plus a More button. The session lays out again in the same update when a reported size changes what is built ([D0022](M16-data-views.md)), so no frame shows them all. More opens a layer with the rest, as they are. Layout itself does not change; a toolbar without `overflow` is as before.
- **Colour area as an image:** the saturation and value square is a 64-pixel image drawn stretched, made again only when the hue changes. Hue and opacity tracks are images too. The painter does not learn gradients; a new decision can add them later.
- **Letter keys:** `TextField` keeps every key press that types a character without Ctrl, Alt or Command, even with no text (as while an input method composes). So a letter never reaches a `CommandScope` from a text field. Shortcuts with no modifier, such as `B` or `Shift+B`, are allowed and work while focus is elsewhere.
- **Long press:** 500 ms (`LONG_PRESS`), in the palette only, with a `Task::after` that tests move with `advance`. Not on `Element`.
- **Today's date:** `dovetail_core::Date` does Gregorian sums in our own code. `today()` is a date set with `set_today` (tests), else the desktop's date source (`GetLocalTime` on Windows, `time` and `localtime_r` on Linux and macOS), else UTC from `SystemTime`. `TestUi` sets 2026-01-15, a Thursday. The time zone offset is not read.
- **Roles:** `ColourWell`, `DateInput`, `TimeInput`, `Grid`, `GridCell`, `MenuItemCheckBox`, `MenuItemRadio`, each mapped to AccessKit's role of the same name. A toggle button is a toggled `Button`. A toggle's menu item is a toggled `MenuItemCheckBox`; a choice's a toggled `MenuItemRadio`.
- **Where code goes:** `ToggleButton`, `ButtonGroup`, the pickers and `Calendar` in `dovetail-controls`. `ToolPalette` and command versions of buttons and groups in `dovetail-commands`. `Hsv` and hex in `dovetail-theme`'s colour module.
- **Consequences:** text fields swallow letter keys with no modifier; a control that wants them while a field has focus must sit inside the field. Tests that use dates set `today()`. The colour area is a little soft when drawn large.
- **Rejected:** overflow in layout (hidden boxes would need leaving out of painting, hit tests, focus and AccessKit). Gradients in the painter (a new box kind and shader for one control). `CommandScope` skipping shortcuts while a field has focus (the scope does not know where focus is). Long press on `Element` (every control pays). Command state in application signals (menus could not show ticks by themselves). Commands turned over through `History` (fills undo with non-edits).

## Built

- `crates/dovetail-core/src/date.rs`: `Date` (`days_since_epoch` and back by Howard Hinnant's sums, `weekday`, `add_days`, `add_months` clamping to the month's last day, year-month-day text), `Weekday`, `days_in_month`, `is_leap_year`, `Time` (24-hour text, reads 12-hour), `today`, `set_today`, `set_date_source`.
- `dovetail-core` roles listed in D0030; `MenuItemSpec::Command` has `checked`.
- `crates/dovetail-desktop/src/platform/local_time.rs`: local date on all three systems, installed as the date source while a loop runs. macOS menu bar sets ticks with `setState:` in `platform/macos.rs`.
- `crates/dovetail-commands/src/commands.rs`: `define_toggle`, `define_choice`, `set_on`, `on_when`, `is_on`, `chosen`, `group`.
- Menus (`MenuBar`, `ContextMenu`) leave room for a tick or dot when any item has state. `CommandSearch` shows the tick and says "On" or "Off" in the description (a toggled list option reads as selected).
- `crates/dovetail-commands/src/views.rs`: `CommandButton` shows a toggle as a `ToggleButton`; `CommandGroup` makes a segmented control for one group's choices, toggle buttons for toggles, plain buttons for a mix. `Toolbar { overflow }`.
- `crates/dovetail-commands/src/palette.rs`: `ToolPalette` and `LONG_PRESS`. Slots of command ids; `columns` or as many as fit. A click on the mark in the button's corner (14 pixels of the corner count), a long press, right-click, Menu key or Alt+Down opens a group: beside a palette of one column (`Layer::Beside`), else below the button. Choosing from a group focuses the button, then runs the command, which may move focus on. Down alone moves between tools. Shift with a group's first letter cycles the group. One Tab stop; arrows, Home, End; Space or Enter chooses. The tooltip hides while its group is open.
- `crates/dovetail-controls/src/group.rs`: `ToggleButton` (fill mixed with `use_animated`), `ButtonGroup`, `GroupButton`, `Choose::One`/`Many`/`None`. Buttons sit in one rounded track. With one choice it is a `RadioGroup`. The keyboard place is set on press, not focus (setting it on focus rebuilt the buttons between press and release and lost the click).
- `crates/dovetail-controls/src/date.rs`: `Calendar`, `DateField`, `TimeField`. Arrows move a day or week, Page Up/Down a month, with Shift a year, Home/End to the week's ends. Each day is a `GridCell` named in full; today is described as "Today". Refusals are explained under the field. Time parts take digits and step buttons. Uses `dovetail-locale` for formats and the week's first day.
- `crates/dovetail-controls/src/colour.rs`: `ColourPicker` (area, hue and opacity sliders, hex, RGB, HSV fields, given and recent colours) and `ColourButton`. A grey keeps the hue it had.
- `crates/dovetail-theme/src/color.rs`: `Hsv`, `to_hex`, `parse_hex`. `GroupTheme`, `CalendarTheme`, `ColourPickerTheme` with `group_look`, `calendar_look`, `colour_picker_look`. Pressed buttons fade with `theme().motion.short()`.
- Icon set: 15 more icons (48 in all): calendar, clock, palette, drawing tools, grid, magnet, hand, text alignment.
- `TestWindows::pointer_down` and `pointer_up`, to hold a press.
- Tests: `crates/dovetail-controls/tests/pickers.rs`, `crates/dovetail-commands/tests/state.rs`, unit tests in core (dates over 1.6 million days), theme, controls and commands, the AccessKit test in `crates/dovetail-desktop/src/access.rs`, and a lost-click test in `crates/dovetail-session/tests/session.rs`.
- `examples/controls`: a Pickers tab, with self-test steps.
- `examples/drawing`: shapes, pen and brush with undo, grid and snapping, fill colour, title field, View menu with ticks, dark theme, palette in a dock panel. `--self-test` makes 26 checks, including the palette floating.

## Left to do

- [ ] Checks by hand on Windows (Linux and macOS passed on 2026-12-08):
  - the look of every control in light and dark;
  - today marked in the calendar;
  - the palette in a floating panel;
  - a letter key in a text field types the letter and does not change the tool.
- [ ] Then mark the milestone Done.

## Notes

- Overflow costs one more layout pass when the toolbar's width changes. Run every example's self-test after a change to it.
- Building a control again between press and release loses the click. Do not change what is built on focus in a control that is pressed.

## Follow-up

- Tooltips should let the pointer through: a tooltip's layer takes clicks meant for what is under it.
- Button groups could share drawn edges and round only their outer corners, now that boxes have per-corner radii (`Corners`).
- The drawing example draws shapes as boxes (ellipses as rounded boxes, lines as dots). A canvas of its own ([M09](M09-custom-gpu-canvas.md)) would draw them properly.
