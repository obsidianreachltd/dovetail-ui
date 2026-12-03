# D0037 — Localisation: a dovetail-locale package, CLDR tables, a Fluent subset and mirroring by layout

| Field | Value |
|---|---|
| ID | D0037 |
| Status | Accepted |
| Date | 2026-12-03 |

## Context

[M22](../milestones/overviews/M22-localisation.md) lets applications speak their users' languages. A survey on 2026-12-03 found about 270 English strings in the framework, many built with `format!` in an English word order, and no way to replace them. Numbers and dates are written one way, and layout runs only left to right.

Three things are needed that Dovetail does not have:

- **Data for each locale:** plural rules, number symbols, date patterns, month and day names, the first day of the week, and the direction of writing. The Unicode CLDR is the standard source. Under [D0002](D0002-build-own-stack.md) we build our own stack, so how we use it needs a decision, as [D0014](D0014-unicode-data.md) did for the UCD.
- **A format for messages,** which translators can write: placeholders, plural forms and word order that changes with the language.
- **A way to mirror the layout** for Arabic, Hebrew and other languages written right to left.

The choices below were agreed with the user on 2026-12-03, before M22's plan was written.

## Decision

A new package, `dovetail-locale`, holds localisation. Its data comes from the CLDR through a generator, its messages are written in a subset of Fluent, and layout mirrors itself in a right-to-left locale.

- **The package.** `dovetail-locale` depends on `dovetail-core` and `dovetail-macros`, and the facade re-exports it as `dovetail::locale`. It holds the locale data, messages, formats and the `Localised` component. Core holds only `Locale` (a checked language tag) and `LayoutDirection`, so that layout and the desktop can read them without depending on the new package. Controls, commands, docking, documents, data, rich text and print depend on it for their own strings.
- **The data.**
  - A generator, `tools/cldr-gen`, reads CLDR's JSON files and writes compact Rust tables into `dovetail-locale`. The files are downloaded by hand into `tools/cldr/data` and are not committed. A build never downloads anything.
  - The tables are committed with the CLDR version they came from and the Unicode licence notice, which is also added to `NOTICE`. Never edit them by hand.
  - The tables hold plural rules (cardinal and ordinal), number symbols, grouping and digits, date and time patterns, month and day names, AM and PM, the first day of the week, the direction of writing and each locale's parent.
  - They cover about 40 languages that CLDR gives "modern" coverage and that are among the most used, with the regional variants CLDR has for them (for example `en-GB`, `pt-BR` and `zh-Hant`): Arabic, Bengali, Catalan, Chinese, Croatian, Czech, Danish, Dutch, English, Estonian, Filipino, Finnish, French, German, Greek, Hebrew, Hindi, Hungarian, Indonesian, Italian, Japanese, Korean, Latvian, Lithuanian, Malay, Norwegian Bokmål, Persian, Polish, Portuguese, Romanian, Russian, Serbian, Slovak, Slovenian, Spanish, Swahili, Swedish, Tamil, Thai, Turkish, Ukrainian, Urdu and Vietnamese. A locale that is not covered falls back to its parent, and then to English.
- **Messages.**
  - Messages are written in plain text files, one for each language, in a subset of [Fluent](https://projectfluent.org/)'s syntax, and read by our own parser. The subset has messages, placeholders, selectors on plural categories and on text, attributes and comments.
  - It leaves out terms, functions such as `NUMBER()` with options, and nested selectors. The parser rejects them with an error that gives the file, line and column, so a file written for full Fluent fails loudly.
  - Messages are built into the program with `include_str!`, so an installed application needs no files beside it.
  - A missing message falls back along the locale's chain, such as `de-AT`, then `de`, then the application's base language.
  - A `tr!` macro checks at build time that a key is in the base language's file and that its placeholders match, using only the macros crate's dependencies ([D0011](D0011-macro-dependencies.md)).
  - Each framework package keeps its own messages in English, Arabic and German, and an application can override any of them.
- **Mirroring.**
  - In a right-to-left locale, layout places a box's children as for left to right, then mirrors their positions across the box. This mirrors rows, padding, margins, alignment, justification and scroll bars.
  - Text is not flipped: [M13](../milestones/overviews/M13-complex-scripts.md) already lays it out in its own direction.
  - Icons that point a way are drawn flipped, and keys that move across move the other way, so Right still moves towards the right of the screen.
  - `Edges`, `Align` and rows keep left and right, which mean left and right in a left-to-right window. An element opts out with `keep_left_to_right`, as canvases, media controls and colour areas do.

## Consequences

- Applications get translated framework text, the locale's formats and a mirrored layout with no change to their code. Their own text moves into message files and `tr!`.
- Every framework package that shows text depends on `dovetail-locale`. Its messages must be kept in all three languages, and a test fails on a user-facing string that is not a message.
- Upgrading the CLDR data means downloading a new version and running the generator again.
- The Unicode licence is permissive and needs its notice kept, next to the tables and in `NOTICE`. Fluent's syntax is a specification: our parser takes no code from Fluent's own libraries.
- The tables add to the size of every application. M22's plan measures them, and trims them if they are over about 500 KB.
- Translators can use what they know of Fluent, but must keep to the subset. Terms, functions and nested selectors can be added later without breaking files that work now.
- Custom drawing that places things by `x` itself does not mirror. A canvas opts out, or reads the layout direction and mirrors what it draws.

## Alternatives considered

- **Localisation crates** (`fluent`, `icu4x`, `sys-locale`): proven and complete, but against D0002. ICU4X's data alone is larger than the tables we need.
- **gettext `.po` files:** translators know them, but plural rules are a C expression in each file, and keys are the English text, so changing the English breaks every translation.
- **A message format of our own:** the simplest parser, but no translator would know it.
- **All of CLDR's modern locales:** around 100 languages and several MB of tables in every application.
- **Only the languages Dovetail translates:** the smallest, but applications could not write numbers and dates for anyone else.
- **Start and end in the layout API,** as CSS's logical properties: more precise, but `Edges`, `Align` and every layout in the examples and the guide would change, and left-to-right applications would gain nothing.
