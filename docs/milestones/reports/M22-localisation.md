# M22 report — Localisation

| Field | Value |
|---|---|
| ID | M22 |
| Finished on | 2026-12-03 |
| Commit or tag | Not yet committed |
| Plan | [M22 plan](../plans/M22-localisation.md) |

## Summary

Applications can now speak their users' languages. Their text comes from message files, with placeholders and plurals, checked when the program builds. Numbers and dates are written and read in the user's format, and windows are mirrored for languages written right to left. Every word Dovetail's own packages show is a message, in English, German and Arabic.

All six criteria are met by tests on Windows, and the tests run in CI on all three systems. The checks by hand passed on Windows, Linux (GNOME and KDE) and macOS on 2026-12-03, with Narrator, Orca and VoiceOver. The German and Arabic translations are drafts: no reader of either language has checked them yet.

## What was delivered

- **Decisions:** [D0037](../../decisions/D0037-localisation.md) (a new package, CLDR data, a subset of Fluent, mirroring by layout, 43 languages) and [D0038](../../decisions/D0038-english-base-messages.md) (English is always the base language).
- **`tools/cldr-gen`:** writes plural rules, number symbols, date patterns and names, first days, paper regions, directions and parent locales from CLDR 49.0.0 into `dovetail-locale`, with no dependency.
- **`dovetail-core`:**
  - `Locale`, a checked BCP 47 tag that is `Copy`, and `LayoutDirection`;
  - `SystemSettings::locale` and `format_locale`, read by the desktop on each system;
  - `Element::direction`, `keep_left_to_right` and `Picture::mirrors`;
  - `host::provided_by`, for layout to read a component's direction.
- **`dovetail-locale`,** re-exported as `dovetail::locale`:
  - `Localised`, `locale()`, `format_locale()`, `direction_of` and `layout_direction()`;
  - `messages!`, `tr!`, `override_messages!` and `Messages`, with fallback along the CLDR's parents to English;
  - `NumberFormat`, `DateFormat`, `PluralRules` and `uses_inches`;
  - `mirror_key`, for controls that read Left and Right;
  - the scan for fixed text, `tests/no_fixed_text.rs`.
- **Layout:** right-to-left boxes place their children from the right, scrolling starts at the right with the vertical bar on the left, and layers line up with the right edge.
- **The desktop:** reads the system's locales on Windows, macOS and Linux, takes `DOVETAIL_LOCALE` in their place, and tells AccessKit each node's direction.
- **Dovetail's own words:** about 260 messages in nine packages, each in English, German and Arabic. Commands are named when shown, so menus follow a change of language.
- **Painting:** icons in `icons::POINTING` are drawn flipped in a right-to-left box.
- **Controls:** dates, times and numbers in the locale's format; arrow keys and the slider's pointer mirrored.
- **Testing:** `Options::in_locale` and `TestWindows::set_locale`. Tests and self-tests start in English on every machine.
- **`examples/languages`:** a small seed shop in English, German and Arabic, with a menu to change language while it runs, and a self-test of each.
- **The guide:** Garden Planner's words are messages from chapter 9 on, and chapter 9 teaches them. `dovetail new`'s template has `messages/en.ftl` and uses `tr!`.
- **Documents:** [localisation](../../architecture/localisation.md), [crates](../../architecture/crates.md), the glossary, and CONTRIBUTING's rule that text users see is a message.

## Results

| # | Criterion | Result | Evidence |
|---|---|---|---|
| 1 | Messages with placeholders and plurals show in the user's language, with a fallback | Met | `dovetail-locale`'s `messages_fill_their_placeholders`, `numbers_choose_exact_variants_then_plural_categories`, `locales_fall_back_through_their_parents_to_english` and `cldr_samples_take_their_categories` (3742 of CLDR's samples); a test in German or Arabic in each package that shows words |
| 2 | Changing the locale while running changes text and formats | Met | Checked by hand on Windows and macOS: a change of region while the example runs (Linux reads it at start); `the_framework_commands_follow_a_change_of_language` (commands), `readers_follow_the_system_until_a_locale_is_chosen`, and the `languages` self-test, which changes language three times from its menu |
| 3 | Numbers and dates in the locale's format, and `NumberField` reads them | Met | `numbers_are_written_in_each_locales_way`, `numbers_are_read_in_each_locales_way`, `dates_and_times_use_the_locales_patterns_and_names`, `dates_are_read_in_the_locales_order`, `dates_and_times_follow_the_locale` and `a_number_field_writes_and_reads_numbers_in_the_locale` |
| 4 | Right to left mirrors rows, alignment, scroll bars and pointing icons | Met | `crates/dovetail-layout/tests/mirror.rs` (5 tests) and `crates/dovetail-controls/tests/mirrored.rs` (5 tests: tabs, the slider, the calendar, a flipped icon and a canvas left alone); the `languages` self-test's mirrored window; checked by hand on 2026-12-03 on Windows with Narrator, Linux with Orca and macOS with VoiceOver |
| 5 | Every string in Dovetail's controls is translatable, and a test fails on a new one | Met | `every_word_dovetail_shows_is_a_message` scans nine packages, and `the_scan_finds_text_written_in_code` shows it fails; `messages!(complete)` fails when German or Arabic lacks a message |
| 6 | The example's self-test checks each of its languages | Met | `cargo run -p example-languages -- --self-test`: English, German, Arabic and back, with words, numbers, a date and the mirroring |

## Changes from the plan

- **`layout_direction()` is in `dovetail-locale`, not a method of `Locale`,** as core has no data to say which languages run right to left.
- **The base language is always English** ([D0038](../../decisions/D0038-english-base-messages.md)), as D0037 left it open.
- **Overrides are not under the application's own `Messages`,** as the plan first said. A message's key cannot name a package, so `override_messages!` names the package instead.
- **Two locales, not one:** messages follow the system's language, and formats its region settings.
- **`provided_by` is in `dovetail_core::host`,** not at core's root, as applications do not call it.
- **Kept left to right:** the time field, as times are written with the hours on the left in every language, and the colour picker. The alignment icons and the numbered list are not flipped.
- **Garden Planner uses messages from chapter 9 on,** so early chapters stay simple.
- **`dovetail-cli` joined the scan** in step 8, when its template began to use `tr!`.
- **Tests start in English,** `TestWindows` as well as `TestUi`, so self-tests read the same words on every machine.

## Known issues

- **The German and Arabic translations are drafts.** Dovetail's own messages, the `languages` example's and Garden Planner's were written without a reader of either language, and may have mistakes.
- **A timing flake, not M22's:** the `motion` example's self-test failed once (25 frames against 24 for a still spinner) while every self-test ran at once, and passed three times alone. It counts frames, so a busy machine can upset it. No bug is recorded.

## Measurements

| What | Platform | Result |
|---|---|---|
| CLDR tables in a program | Windows | About 100 KB, from CLDR 49.0.0 (limit 500 KB) |
| Locales stored | All | 230, with 110 more as aliases, for 44 languages |
| Dovetail's own messages | All | About 260, each in English, German and Arabic |
| CLDR plural samples checked | All | 3742, cardinal and ordinal |

## Follow-up

- **Translation readers:** a reader of German and a reader of Arabic check Dovetail's own messages. Until then they are drafts. No milestone holds this yet; it is best done before the first release ([R01](../overviews/R01-first-release.md)).
- `PrintError` has one kind for every printer error from the desktop, so the print dialog says only "The system could not print."
- `Shortcut::parse` reads only English key names.
- Messages made outside a build use the system's locale, not an application's chosen one.
- Rich text's "Align left" gives `TextAlign::Start` but "Align right" gives `TextAlign::Right`, which disagree in a right-to-left paragraph.
- The numbered-list icon needs a second drawing for right-to-left toolbars.
- Garden Planner names its commands and dock panels once, and docking has no way yet to give a panel a title made when it is shown.
