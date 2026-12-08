# Localisation

How Dovetail shows an application in its users' languages (M22): translated text, numbers and dates in the user's format, and a layout mirrored for languages written right to left. The choices are in [D0037](../decisions/D0037-localisation.md) and [D0038](../decisions/D0038-english-base-messages.md). The guide's [chapter 9](../guide/09-accessibility-and-localisation.md#text-in-other-languages) shows an application doing it.

## The parts

| Part | Where | What it does |
|---|---|---|
| `Locale`, `LayoutDirection` | `dovetail-core` | A checked BCP 47 tag, such as `en-GB` or `ar-EG`, and which way a layout runs. |
| The system's locales | `dovetail-core`'s `SystemSettings` | The language the user reads the system in, and the locale of their region settings, read by `dovetail-desktop` on each system. |
| `Localised` | `dovetail-locale` | Gives a locale to everything inside it: the system's, or one the application chooses. |
| `messages!`, `tr!` | `dovetail-locale` | Embed a package's message files, and give one message in the current locale. |
| `NumberFormat`, `DateFormat` | `dovetail-locale` | Write and read numbers, dates and times in a locale's way. |
| `PluralRules` | `dovetail-locale` | Which form of a word a number takes. |
| The tables | `dovetail-locale/src/cldr/` | Generated from the Unicode CLDR by `tools/cldr-gen`. Never edited by hand. |

## Which locale

- **A component reads its locale while it builds,** with `locale()` for messages and `format_locale()` for numbers and dates. They come from the nearest `Localised` around it. With none, they are the system's. When they change, the components that read them are built again, as for the theme.
- **Two locales, not one.** A user may read the system in English but write dates as in Germany. Messages follow the first, and numbers and dates the second. A `Localised` with a `locale` sets both.
- **Text made outside a build,** such as an Undo step's name made when a command runs, uses the system's locale. A command that is shown in menus gets its name when it is shown, with `Commands::named_by`.
- **`DOVETAIL_LOCALE`,** such as `DOVETAIL_LOCALE=ar-EG`, takes the place of both of the system's locales when the desktop starts, to try an application in another language.
- **Tests run in English.** `TestUi` and `TestWindows` start in English whatever the machine's language. `Options::in_locale` and `TestWindows::set_locale` choose another.

## Messages

Each package keeps its messages in a `messages` folder beside its `Cargo.toml`, one file for each language, named by its tag: `en.ftl`, `de.ftl`, `pt-PT.ftl`. English is always there, and is the base (D0038): the build checks the code against it, and it is the last fallback.

`messages!()` at the crate's root builds the files into the program, so an installed application needs no files beside it. It also makes a test that fails when a file cannot be read, or has a message or a placeholder that English lacks. `messages!(complete)` also fails when a language lacks one of English's messages; Dovetail's own packages use it.

`tr!("key")` and `tr!("key", name = value)` give a message in the locale of the component that is building. The build fails when `en.ftl` has no such message, or when the names given are not its placeholders.

### The format

The files are a subset of [Fluent](https://projectfluent.org):

- **Messages,** `name = text`, which may run on to indented lines;
- **attributes,** `.tooltip = text` under a message, looked up as `tr!("name.tooltip")`;
- **placeholders,** `{ $name }`;
- **variants chosen by a number,** first by its exact value, such as `[0]`, then by its plural form: `zero`, `one`, `two`, `few`, `many` or `other`, by the CLDR's rules for the language;
- **variants chosen by text,** such as `[file]` and `[folder]`;
- the variant marked `*`, used when none matches;
- comments, `#`.

Terms (`-brand`), functions (`NUMBER()`), references to other messages and variants inside variants are refused, with the file, line and column, so a file written for full Fluent fails at once.

### Looking a message up

For a locale such as `pt-BR`, the files are tried in order: `pt-BR.ftl`, its parents in the CLDR, `pt.ftl`, then `en.ftl`. The first that has the message gives it. In a debug build a missing message is reported once on stderr.

Values are written in the locale's way: a number given to a placeholder uses `NumberFormat`. In a right-to-left locale each value is put between the Unicode isolates U+2068 and U+2069, so a Latin name does not reorder the Arabic around it.

### Rules for writing messages

- **One whole sentence in one message,** with placeholders for what changes. Never join translated pieces in code: other languages put words in other orders.
- **A count is a placeholder, not a separate word,** so each language can choose its plural form.
- **A comment above each message** tells translators where it is shown and what each placeholder holds.
- **Names stay names.** A product's name, or a language's own name in a language menu, is not translated.

### Overriding a package's messages

An application can replace some of a package's messages, or add a language, with `override_messages!("dovetail-controls", "messages/controls")` when it starts. For each language, the override's file is looked in before the package's, so an override in German does not hide the package's Arabic.

### Dovetail's own words

Every word Dovetail's packages show is a message, in English, German and Arabic. `crates/dovetail-locale/tests/no_fixed_text.rs` scans their `src` folders for text given as a label, title, description, tooltip, placeholder, button or view text, and fails on any written in the code.

## Numbers and dates

`NumberFormat::current()` and `DateFormat::current()` use the format locale of the component that is building. They follow the CLDR's data for the locale: the decimal and group marks, its own digits (Arabic's `٠١٢`), percentages, the order of day, month and year, the names of months and days, the first day of the week, and the 12- or 24-hour clock. `NumberFormat::parse` and `DateFormat::parse_date` read what users type in the same way, and the number, date and time fields use them. `uses_inches` says whether a locale measures paper in inches.

## Mirroring

A layout runs right to left when its locale's language is written that way, by the CLDR's data: Arabic, Hebrew, Persian, Urdu and others. Applications change nothing: `Edges`, `Corners`, `Align` and rows keep left and right, and mean them in a left-to-right window.

- **Where the direction comes from.** Each box has one. The window's comes from the system's locale, which the session gives to layout with `Layout::set_direction`. A component that provides a `LayoutDirection`, as `Localised` does, gives it to what is inside it. `Element::direction` and `Element::keep_left_to_right` set an element's own.
- **How layout mirrors.** Sizes are worked out as for left to right, and cached the same way. When a right-to-left box places its children, each goes at the box's width less its left-to-right place and its width. Rows, padding, margins, alignment and justification are mirrored with it. `Style::offset` moves the other way across. A layer below its parent lines up with the parent's right edge.
- **Text is not flipped.** Its lines are already in order ([M13](../milestones/overviews/M13-complex-scripts.md)), and `TextAlign::Start` follows the paragraph's own direction.
- **Scrolling** starts at the right. Layout keeps a right-to-left element's offset as how far it is from its start, but the scroll functions and the bars measure from the left, as the pointer does, so the wheel and dragging work as in any window. The vertical bar is on the left.
- **What is not mirrored:** canvases, which draw by their own coordinates; anything marked `keep_left_to_right`; the colour picker's area and hue bar; and the time field, as times are written with the hours on the left in every language.
- **Icons that point a way** are drawn flipped: `Picture::mirrors`, set from `Icon::points`. Dovetail's are in `icons::POINTING`: Undo, Redo, the left and right arrows and chevrons, and the bulleted list. The alignment icons are not, as they show the text's left and right, and nor is the numbered list, whose numbers would be backwards.
- **Keys.** A control written for left to right reads its keys through `mirror_key(event, layout_direction())`, which swaps Left and Right, so each arrow still moves towards the side it names. Text fields keep their own caret keys, which follow the text.
- **Pointers.** A control that turns a pointer's position into a value, as a slider does, measures from its right.
- **Assistive tools** are told each node's direction (`AccessNode::direction`, and AccessKit's `TextDirection`), so they read in the right order.

## Testing

- Headless: `TestUi::with_options(view, Options::default().in_locale(locale))` runs a view as a user of that locale sees it. Find elements by their translated text, or by role.
- A test in another language is worth one for each package that shows words: Dovetail's are in each package's tests, and `crates/dovetail-controls/tests/mirrored.rs` checks mirroring.
- `examples/languages` changes language while it runs, and its self-test checks each language and the mirrored window.
