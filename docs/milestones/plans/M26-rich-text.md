# M26 plan — Rich text

| Field | Value |
|---|---|
| ID | M26 |
| Status | In progress |
| Overview | [M26 overview](../overviews/M26-rich-text.md) |
| Last updated | 2026-12-08 |

## Goal

Add text with styles: a rich text view and editor, with bold, italic, sizes, colours, links, headings and lists, its own toolbar, and copy and paste with other applications.

## Starting point

- **Text** in `dovetail-text`, from M06 and M13:
  - `Font`, `Fonts`, shaping with `GSUB` and `GPOS`, kerning, fallback, and the bidirectional algorithm;
  - `Fonts::system_weight` finds a font for a weight, and thickens glyphs where no bold file exists. There is no italic: fonts are found by weight alone;
  - `TextBuffer` holds a plain `String` with a caret, a selection, and its own undo of typing. It does not use `History`.
- **Unicode tables** from `tools/ucd-gen` (D0014): grapheme clusters, bidirectional classes and joining types. There are no line break classes (UAX #14) yet.
- **Layout:**
  - `Content::Text` has one font size, one colour and one weight for the whole box;
  - text breaks into lines only at `\n`. Lines are never wrapped to a width;
  - `cursor_geometry` and `text_at` find the caret, the selection and the place under the pointer in such a box.
- **`TextField`** in `dovetail-controls` turns keys, the pointer and input methods into `TextBuffer` calls, on one line or several.
- **Clipboard:** `dovetail_core::Clipboard` has `text` and `set_text` only. Windows uses `CF_UNICODETEXT`, macOS `NSPasteboardTypeString`, and Linux the X11 `CLIPBOARD` selection, which reaches Wayland through XWayland.
- **Commands and undo** (M08): `Commands`, shortcuts, `History`, and `Document::edit`.
- **Accessibility:** `Role::Link` exists, used by the `Link` control. Text fields give AccessKit their value, caret and selection.
- **M25** gives toggle buttons, button groups, commands that are on or off, a toolbar that overflows into a menu, and `ColourButton`.
- Nothing opens a web address in the user's browser.

## Steps

1. [x] **Settle the open questions** below, in a decision record, [D0031](../../decisions/D0031-rich-text.md), accepted on 2026-11-27.
2. [x] **Unicode:** line break classes (UAX #14) from the UCD, made by `tools/ucd-gen` as D0014 says, with the conformance test `LineBreakTest.txt`.
   - Done on 2026-11-27. `tools/ucd-gen/src/line.rs` reads `LineBreak.txt`, `EastAsianWidth.txt`, `DerivedGeneralCategory.txt` and the pictographic ranges, and writes `crates/dovetail-text/src/unicode/line_tables.rs` and a sample of every 12th test case. The four new UCD files were downloaded on 2026-11-27, with the user's agreement.
   - `dovetail_text::line_breaks` applies UAX #14's rules for Unicode 17 one by one, LB4 to LB31, with marks joined to the character before them (LB9). All 19,338 cases of `LineBreakTest.txt` pass; the committed sample of 1,612 runs in every test run.
3. [x] **Wrapping:**
   - text wraps to the width it is given, at the places UAX #14 allows, and breaks inside a word only when a word is wider than the line;
   - in both directions, with each line put in order by the bidirectional algorithm after it is broken (rules L1 to L4);
   - plain text boxes and `TextField` can ask for it too. Text that does not ask keeps its present layout.
   - Done on 2026-11-27: `Style::wrap`, inherited. `crates/dovetail-layout/src/lines.rs` lays out each text box's lines and keeps them in `LayoutBox::lines`: each line's bytes, place, height and baseline, and its pieces of one style and one direction in visual order. Spaces at a wrapped line's end hang past it. Painting, `cursor_geometry`, `text_at`, `caret_move` and the AccessKit text runs all read the lines.
   - The bidirectional levels are found for the whole paragraph, then each line's pieces are ordered by them (L2). L1's reset of spaces at the end of each wrapped line is not done yet.
4. [x] **Fonts:**
   - italic: find the system's italic and oblique files, and slant the glyphs where there are none, as bold does;
   - a family by name, with its weights and styles, so a run can ask for another font than the theme's.
   - Done on 2026-11-27: `Fonts::system_style(weight, italic, family)`. Italic uses Segoe UI's and DejaVu Sans's italic files, and otherwise slants outlines by a fifth of their height (`Outline::slanted`). Families are the three generic ones of D0031: sans-serif, serif (Georgia or Times, DejaVu Serif) and monospace (Consolas or Courier, Menlo, DejaVu Sans Mono). Any installed font by name is a follow-up.
5. [x] **The text model**, in a new `dovetail-richtext` package, with the rules in `crates.md` updated.
   - Done on 2026-11-27: `RichDocument` of `Paragraph`s, each with a `ParagraphFormat` (a `Block`: body, a heading of level 1 to 6, or a bulleted or numbered list item nested up to 8 deep; and an alignment) and `Run`s with a `RunStyle`. Places are byte offsets into the text with paragraphs joined by `\n`. It inserts, deletes, slices, pastes documents, restyles, reformats, and reports a selection's `Styles`, on, off or mixed.
   - `show` turns a document into the text and `RichText` an element shows, with heading sizes, list marks and numbers, and link colours from the theme.
6. [x] **Rich layout:**
   - lines broken across runs of different fonts and sizes, with each line as tall as its largest run;
   - the caret, the selection and the place under the pointer across runs and lines, in both directions;
   - list marks and numbers, indents, and the space between paragraphs;
   - painting of underlines, strikethroughs and backgrounds.
   - Done on 2026-11-27, with steps 3 and 5: one text box holds a whole document, and `Element::rich_text` gives it spans of style and paragraph styles.
   - Each paragraph's lines are cached by a hash of all they depend on, so typing lays out only the paragraph that changed.
   - Each glyph's pen is rounded to a whole pixel once, from the piece's exact place. Rounding the piece's start as well moved glyphs by a pixel at 150%, which the sharpness test (M06) found in CI on 2026-11-30.
7. [x] **`RichTextView`:**
   - read-only, in a scroll view;
   - text can be selected with the pointer and the keyboard, and copied;
   - links can be followed by a click and by Enter, and are Tab stops. The application chooses what a link does; a web address opens in the user's browser.
   - Done on 2026-11-27: a read-only multi-line text input. Tab and Shift+Tab select the next and previous link, and focus moves on past the last. `on_link` is given a followed link; by default a web address opens in the browser.
8. [x] **Platform:** opening a web address in the browser on Windows, Linux and macOS, in `crates/dovetail-desktop/src/platform/`, with a `// SAFETY:` comment on every `unsafe` block.
   - Done on 2026-11-28: `ShellExecuteW` on Windows, `NSWorkspace openURL:` on macOS, and `xdg-open` elsewhere, installed as core's `set_url_opener`. `open_url` opens only `http`, `https` and `mailto` addresses. Tests have no opener. macOS and Linux are type-checked only.
   - 2026-12-08: the checks by hand passed on Linux and macOS.
9. [x] **`RichTextEditor`:**
   - typing, deleting, moving by character, word, line and paragraph, and selecting, as in `TextField`;
   - input methods across runs: composed text takes the style at the caret;
   - the style at the caret is used for what is typed next, and can be changed with no selection;
   - Enter starts a paragraph, and in a list a new item. Enter on an empty item, or Backspace at its start, ends the list;
   - Tab and Shift+Tab nest list items, and Ctrl+Tab leaves the editor;
   - typing runs, as one undo step each, as `TextBuffer` does now.
   - Done on 2026-11-27: `RichEditor`, a state handle made with `use_state`, and `RichTextEditor`. Every change goes through `History`; `History::apply_joined` joins a run of typing or deleting into one step, and `History::seal` ends it when the caret moves.
   - Up, Down, Home and End move by laid-out lines: an element with `line_keys` gets them from the session, which works them out from layout's lines (`Layout::caret_move`) and keeps the place across for Up and Down.
   - Tab reaches an element with `takes_tab` first. Outside a list the editor does not use it, so Tab moves focus on; Ctrl+Tab is not needed.
   - After a heading, Enter starts body text. A click with the shortcut modifier, or Mod+Enter, follows a link.
10. [x] **Commands:** bold, italic, underline and strikethrough, with their usual shortcuts; size; colour; heading levels; bullets and numbers; alignment; and making and removing a link. Each is on or off for the selection, through M25's command state.
    - Done on 2026-11-27: `define_format_commands`. Toggles show as mixed where the selection is partly styled: `Commands::mixed_when`, `CommandInfo::mixed`, and a half-pressed `ToggleButton` and `GroupButton`, read as mixed by assistive tools. Sizes come from the heading levels; a size of its own for a run is kept in the model and the formats but has no command yet.
11. [x] **Formatting toolbar:**
    - made from M25's toggle buttons, button groups and `ColourButton`;
    - follows the selection, and shows a mixed state where the selection is mixed;
    - overflows into a menu when narrow, as M25's toolbar does.
    - Done on 2026-11-27: `FormattingToolbar`, with a box for a link's address (Mod+K). Every command sends focus back to the editor.
    - Seven icons were added for it, 55 in all: bold, italic, underline, strikethrough, bulleted and numbered lists, and a link.
    - Two fixes it needed: a button group now asks for focus before running a pressed button's command, so the command can send focus elsewhere; and the toolbar's More layer closes when focus leaves the More button and the layer.
12. [x] **Clipboard with styles:**
    - `Clipboard` gains formats besides text. Plain text always goes with styled text;
    - HTML in and out: Windows' `HTML Format`, macOS's `public.html`, and X11's `text/html`;
    - RTF in and out on Windows and macOS, where word processors use it;
    - on paste, styles the model has are kept, and the rest are dropped. A plain paste command pastes text alone.
    - Done on 2026-11-28: `ClipFormat`, `Clipboard::format` and `set_formats` with defaults, `clipboard_format` and `set_clipboard_formats`. Windows writes `HTML Format` with its offset header (`cf_html.rs`, tested on every system) and `Rich Text Format`; macOS uses the pasteboard's HTML and RTF types; X11 offers and reads `text/html`, and UTF-16 HTML as some browsers give it. The editor pastes HTML first, then RTF, then text, and Mod+Shift+V pastes text in the style where it goes.
    - An ignored test round-trips text, HTML and RTF through the real clipboard, and passes on Windows. It found [B0016](../../bugs/B0016-windows-clipboard-two-threads.md), now fixed.
    - 2026-12-08: copying and pasting with a browser and a word processor passed the checks by hand on Linux and macOS.
13. [x] **Reading and writing:**
    - Dovetail's own format, which keeps every style, with a version number;
    - Markdown in and out, for headings, bold, italic, strikethrough, links and lists;
    - HTML and RTF read only as much as step 12 needs. Each parser is Dovetail's own code ([D0002](../../decisions/D0002-build-own-stack.md)).
    - Done on 2026-11-27: `to_native` and `from_native` (`dovetail-rich-text 1`, lines of paragraphs and runs), `to_markdown` and `from_markdown` (with code as monospace), `to_html` and `from_html`, `to_rtf` and `from_rtf`. Each writes a document the reader gives back the same, for what the format can hold.
14. [x] **Accessibility:** the editor and view as AccessKit text, with their runs, so assistive tools read the text, the caret, the selection, bold and italic, and the links.
    - Done on 2026-11-27: one text run for each piece of each line, in text order, with its font size, weight, italic, underline, strikethrough, colours and link URL. The view is read-only (`Element::read_only`).
15. [x] **Theme:** text styles for the six headings, list marks, link colours, and the editor's look, from `theme()`, with `..._look` functions as in M15.
    - Done on 2026-11-28: `RichTextTheme` and `rich_text_look`. The editor takes the text field's look.
16. [x] **Example:** a new `examples/rich-text` with a view of release notes and an editor with its toolbar, reading and writing Markdown. Its `--self-test` uses every style, with `TestWindows`. Add it to `examples/README.md` and the root README.
    - Done on 2026-11-28. The self-test makes 11 checks in a real window. The README lists it, with `dovetail-richtext`.
17. [x] **Tests**, listed under Testing below.
    - Done on 2026-11-28: `crates/dovetail-text/tests/line_breaks.rs`, `crates/dovetail-layout/tests/lines.rs` (8), the model, show, format and editor unit tests in `dovetail-richtext` (21), `crates/dovetail-richtext/tests/controls.rs` (6), `History`'s joined edits, the clipboard and URL tests in core, `cf_html`'s, and an AccessKit test for styled runs.
    - `crates/dovetail-richtext/tests/large.rs`, ignored, measures a document of about 100,000 words in a release build: 109 ms to open and 15.6 ms a key, with fixed-pitch measuring. Before paragraphs were cached and spans grouped by paragraph, a key took 215 ms.
18. [ ] **Checks by hand** on Windows, Linux and macOS, then the report.
    - 2026-12-08: the checks by hand passed on Linux and macOS, with input methods, Orca and VoiceOver. Still to do: the checks on Windows, with Narrator and the Japanese input method, then the report.

## Prototypes and open decisions

All decided in [D0031](../../decisions/D0031-rich-text.md):

- **Where wrapping lives:** decided, in layout, for any text box that asks with `Style::wrap`.
- **One editor or two:** decided, two. `TextField` stays on `TextBuffer`; `RichTextEditor` is new. Both use layout's lines.
- **The model's shape:** decided, paragraphs of runs. The prototype against 100,000 words was the measurement in step 17, which led to caching each paragraph's lines.
- **Undo:** decided, `History::apply_joined` with a key for typing and one for deleting, sealed when the caret moves.
- **Clipboard formats on Linux:** decided, `text/html` beside the plain text. RTF is not offered on X11.
- **What a link does:** decided, `on_link`, whose default opens web addresses in the browser. Other links do nothing unless the application handles them.
- **AccessKit's text runs:** decided, one run for each piece of each line, carrying its style and link. Whether each screen reader reads them is for the checks by hand.
- **Large text:** decided, each paragraph's lines are cached, so only the paragraph that changed is laid out again.
- **Follow-ups, after M26:**
  - Choosing any installed font by name needs a scan of the system's font files.
  - A size of its own for a run has no command yet.
  - UAX #9's L1, which resets spaces at the end of each wrapped line to the paragraph's level, is not done.
  - Undo keeps a copy of the whole document for each step. Long documents would want steps that keep only what changed.
  - The AccessKit tree has a run for every piece of every line, which is large for long documents.
  - A selection under a piece with a background colour is hidden by it.
  - Text with a background that wraps shows the background only behind each line's pieces.

## Risks

- **Wrapping touches layout.** Every box with text could move. Keep wrapping to text that asks for it, and run every self-test.
- **Rich text is large.** It is at least as much work as all of M25. Wrap plain text first, then the model and the view, then the editor, then the clipboard and the formats. Each can be checked on its own.
- **HTML from browsers is messy.** Pasted HTML has styles in many shapes. Read only what the model has, test with copies from the main browsers on each system, and keep the plain text when reading fails.
- **Clipboard formats are platform code.** The Linux and macOS formats can only be type-checked here. They need CI, and a check by hand with a word processor and a browser on each system.
- **Input methods across runs** may show composed text in the wrong style or place. Test with the Windows Japanese input method, and on Linux and macOS by hand.
- **Assistive tools differ** in how much of the styles they read. Done when 6 needs a check by hand with Narrator, Orca and VoiceOver.

## Testing

- **Unit tests:**
  - all of `LineBreakTest.txt`;
  - wrapping: widths, long words, spaces at the ends of lines, and lines that mix directions;
  - the model: inserting and deleting across runs and paragraphs, styles of a range, and lists;
  - undo and redo of every kind of change, through `History`;
  - Markdown, HTML and RTF there and back, against files kept in the tests, with English and Arabic text.
- **Headless tests with `TestUi`:**
  - the editor and view with the pointer and with the keyboard alone, found by role and label;
  - every command and shortcut, and the toolbar following the selection, mixed state included;
  - typing after a style change with no selection;
  - lists: Enter, Backspace, Tab and Shift+Tab;
  - copy and paste through the clipboard inside the application.
- **AccessKit tree tests:** the text, its runs, bold and italic, the caret and selection, and links.
- **Self-tests:** `examples/rich-text`, in light and dark, in real windows. Run every example's self-test after the wrapping change.
- **By hand, on each system:**
  - copy from a web browser and paste into the editor, and copy from the editor into a word processor;
  - an input method typing into styled text;
  - links opening in the browser;
  - a screen reader reading the text, its styles and its links.
  - 2026-12-08: passed on Linux and macOS. Windows is still to do.

## Done when

Copied from the overview.

1. Text can be made bold, italic, underlined, larger and coloured, from the toolbar and with shortcuts, and every change can be undone.
2. Headings and lists with bullets or numbers can be made and taken away again.
3. Text with styles, in English and Arabic, is laid out and edited correctly, including with an input method.
4. Text with styles copied from a web browser keeps its styles when pasted, and text copied from the editor keeps them in a word processor, on Windows, Linux and macOS.
5. Text written to Markdown and read back has the same styles, for the styles Markdown has.
6. Assistive tools read the text, its links, and which parts are bold or italic.
