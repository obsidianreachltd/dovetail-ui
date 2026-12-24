# M26 — Rich text

| Field | Value |
|---|---|
| ID | M26 |
| Status | In progress |
| Depends on | M08, M13, M15, M25 |
| Last updated | 2026-12-24 |

## Summary

Adds text with styles: a rich text view and editor with bold, italic, sizes, colours, links, headings and lists, a formatting toolbar, and copy and paste with other applications. Help text, notes and release notes need styles inside a paragraph, and text pasted from a browser should keep them. It also gave every text box wrapping to a width, with UAX #14 line breaks.

## Scope

- **In:** a model of paragraphs of styled runs, changed only through `History`.
- **In:** wrapping in layout for any text box, across runs of different fonts and sizes, in both directions.
- **In:** italic and three generic font families.
- **In:** a read-only `RichTextView` with links, and a `RichTextEditor` with a formatting toolbar and commands.
- **In:** clipboard with HTML and RTF; Dovetail's own format, Markdown, HTML and RTF read and written.
- **In:** AccessKit text runs with styles and links; an example with a `--self-test`.
- **Out:** tables, pictures and objects inside text.
- **Out:** pages, columns, headers and footers.
- **Out:** spelling checks.
- **Out:** several people editing at once.
- **Out:** printing: [M24](M24-printing.md).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Text can be made bold, italic, underlined, larger and coloured, from the toolbar and with shortcuts, and every change can be undone. | Met | `crates/dovetail-richtext/tests/controls.rs`; editor unit tests; `example-rich-text --self-test`. |
| 2 | Headings and lists with bullets or numbers can be made and taken away again. | Met | Model and editor unit tests; self-test. |
| 3 | Text with styles, in English and Arabic, is laid out and edited correctly, including with an input method. | Partly met | `crates/dovetail-layout/tests/lines.rs`; checks by hand with input methods on Linux and macOS. Windows Japanese input method still to check. |
| 4 | Text with styles copied from a web browser keeps its styles when pasted, and text copied from the editor keeps them in a word processor, on Windows, Linux and macOS. | Partly met | Checks by hand on Linux and macOS; an ignored real-clipboard round trip passes on Windows. Windows by hand still to do. |
| 5 | Text written to Markdown and read back has the same styles, for the styles Markdown has. | Met | Format round-trip unit tests in `dovetail-richtext`. |
| 6 | Assistive tools read the text, its links, and which parts are bold or italic. | Partly met | AccessKit test for styled runs; Orca and VoiceOver checked by hand. Narrator still to check. |

## Decisions

### D0031 — Rich text: wrapping in layout, styled spans in one text box, and a model of paragraphs and runs (Accepted, 2026-11-27)

- **Wrapping in layout:** `Style::wrap`, inherited, wraps text to the width given. Breaks come from UAX #14 (`dovetail_text::line_breaks`, tables from `tools/ucd-gen` per [D0014](M06-text-and-input.md)). A word is broken only when wider than the line. `dovetail-layout` depends on `dovetail-text`. A box whose height depends on its width is measured at the width offered. Text that does not wrap is laid out as before.
- **Lines are the one source:** layout keeps each text box's lines (bytes, place, height, baseline, and pieces of one style and direction in visual order). Painting, caret and selection, hit testing, `caret_move` and AccessKit runs all read them. Code must not split text at `\n` itself.
- **Bidirectional order:** levels are found for the whole paragraph, lines are broken, then each line's pieces are ordered (L2). Spaces at a wrapped line's end hang past it.
- **One text box with spans:** a paragraph or a whole document is one text box. `Element::rich_text` gives spans of style (size, weight, italic, underline, strikethrough, colour, background, family, link) and paragraph styles (alignment, indent, space above and below, a mark such as a bullet or number). Each line is as tall as its tallest piece. So caret, selection, input methods and AccessKit work across styles with byte offsets into the whole text.
- **Fonts:** `TextStyle` gains italic and a family. Italic uses the system's italic file (Segoe UI and DejaVu Sans have one), else slants outlines by a fifth of their height (`Outline::slanted`). Families are three generic ones: sans-serif (default), serif (Georgia or Times, DejaVu Serif) and monospace (Consolas or Courier, Menlo, DejaVu Sans Mono). `Fonts::system_style(weight, italic, family)` finds them.
- **Two editors:** `TextField` stays on `TextBuffer`; `RichTextEditor` is new. Both use layout's lines.
- **Model:** `dovetail-richtext` holds a `RichDocument` of paragraphs, each with a format and runs sharing a style. Places are byte offsets into the text with paragraphs joined by `\n`, on grapheme boundaries.
- **Undo:** every change goes through `History`. `History::apply_joined` takes a key; an edit with the same key as the last step joins it if nothing was undone since. The editor uses one key for typing and one for deleting; `History::seal` ends a run when the caret moves.
- **Clipboard:** `Clipboard` gains `format` and `set_formats` with defaults, so other clipboards work with text alone. Windows `HTML Format` (with its offset header) and `Rich Text Format`; macOS `public.html` and `public.rtf`; X11 `text/html` only (also UTF-16 HTML from some browsers). Plain text always goes too. HTML and RTF are read only as far as the model's styles go, by our own readers; when reading fails the plain text is used. Paste order: HTML, RTF, text.
- **Links:** `on_link` gets a followed link first. By default, `http`, `https` and `mailto` open in the browser through core's `open_url`, a hook the desktop installs (`ShellExecuteW`, `NSWorkspace openURL:`, `xdg-open`). Tests have no opener.
- **Accessibility:** the editor is a multi-line text input; the view a read-only one. Each AccessKit text run is one piece of one line, with font size, weight, italic, underline, strikethrough, colours and link URL.
- **Large text:** each paragraph's lines are cached by a hash of all they depend on, so typing lays out only the paragraph that changed.
- **Consequences:** every text box can wrap. Only three families until a font scan exists. On Linux, styled copy and paste goes through X11 and XWayland, not Wayland's own clipboard.
- **Rejected:** rich layout outside layout (components cannot measure text; caret, selection, IME and AccessKit redone). A box per run (a run across lines is not one rectangle). One string with style ranges (paragraph styles fit paragraphs better; every range moves on each edit). `TextField` on the rich model (large change for no gain). Links as focusable elements (cannot live inside one text box).

## Built

- `tools/ucd-gen/src/line.rs`: reads `LineBreak.txt`, `EastAsianWidth.txt`, `DerivedGeneralCategory.txt` and pictographic ranges; writes `crates/dovetail-text/src/unicode/line_tables.rs` and a sample of every 12th conformance case.
- `crates/dovetail-text/src/unicode/line.rs`: `line_breaks`, UAX #14 rules LB4 to LB31 for Unicode 17, marks joined to the character before (LB9).
- `crates/dovetail-text/src/fonts.rs`: `Fonts::system_style`; `Outline::slanted`.
- `crates/dovetail-layout/src/lines.rs`: line layout kept in `LayoutBox::lines`; `Layout::caret_move` for Up, Down, Home and End by laid-out lines (for elements with `line_keys`, keeping the place across). Each glyph's pen is rounded to a whole pixel once, from the piece's exact place.
- `dovetail-layout`: in a row too full for its children, text that wraps takes its share of what the others leave, as a title beside an icon does.
- `dovetail-core`: `Style::wrap`, `Element::rich_text`, `Element::read_only`, `line_keys`, `takes_tab`, `ClipFormat`, `clipboard_format`, `set_clipboard_formats`, `set_url_opener`, `open_url` (in `clipboard.rs`).
- `crates/dovetail-desktop/src/cf_html.rs`: Windows `HTML Format` header, tested on every system. `open_url` in `platform/windows.rs` and `platform/macos.rs`; `xdg-open` elsewhere.
- `crates/dovetail-commands`: `History::apply_joined` and `seal`; `Commands::mixed_when` and `CommandInfo::mixed`.
- `dovetail-controls`: half-pressed (mixed) `ToggleButton` and `GroupButton`, read as mixed.
- `crates/dovetail-richtext`:
  - `model.rs`: `RichDocument`, `Paragraph`, `ParagraphFormat` (`Block`: body, heading 1–6, bulleted or numbered item nested up to 8 deep; alignment), `Run`, `RunStyle`, `Styles` (on, off or mixed). Insert, delete, slice, paste, restyle, reformat.
  - `show.rs`: `show` and `RichText`: text and spans for an element, with heading sizes, list marks and link colours from the theme.
  - `editor.rs`: `RichEditor`, a state handle made with `use_state`. Enter starts a paragraph or list item (body after a heading); Enter on an empty item or Backspace at its start ends the list; Tab and Shift+Tab nest items in a list, else move focus. Mod+click or Mod+Enter follows a link. Mod+Shift+V pastes plain text.
  - `controls.rs`: `RichTextEditor` and `RichTextView` (read-only; Tab and Shift+Tab select the next or previous link, then focus moves on).
  - `format.rs`: `define_format_commands` (bold, italic, underline, strikethrough, heading levels, lists, alignment, colour, link) and `FormattingToolbar` (with a link address box on Mod+K; commands send focus back to the editor).
  - `native.rs` (`to_native`/`from_native`, `dovetail-rich-text 1`), `markdown.rs` (code as monospace), `html.rs`, `rtf.rs`.
- `crates/dovetail-theme`: `RichTextTheme` and `rich_text_look`; the editor takes the text field's look.
- Icon set: seven formatting icons (55 in all).
- Tests: `crates/dovetail-text/tests/line_breaks.rs` (committed sample of 1,612 cases; all 19,338 pass), `crates/dovetail-layout/tests/lines.rs`, unit tests in `dovetail-richtext`, `crates/dovetail-richtext/tests/controls.rs`, `tests/large.rs` (ignored; 100,000 words), `History` joined edits, clipboard and URL tests in core, an ignored real-clipboard round trip, and an AccessKit test for styled runs.
- `examples/rich-text`: release notes in a view, an editor with its toolbar, Markdown in and out. `--self-test` makes 11 checks in a real window.

## Left to do

- [ ] Checks by hand on Windows (Linux and macOS passed on 2026-12-08):
  - copy from a browser and paste into the editor; copy from the editor into a word processor;
  - the Japanese input method typing into styled text, English and Arabic;
  - links opening in the browser;
  - Narrator reading the text, its styles and its links.
- [ ] Then mark the milestone Done.

## Notes

- Large text, release build, fixed-pitch measuring: about 100,000 words open in 109 ms and take 15.6 ms a key. Before per-paragraph caching, a key took 215 ms.
- Rounding each piece's start as well as each glyph's pen moved glyphs by a pixel at 150% scale. Round only the pen, once.
- In a button group, the group asks for focus before running a pressed button's command, so the command can move focus elsewhere. The toolbar's More layer closes when focus leaves the button and the layer.
- On Windows, clipboard calls must stay on one thread; a real-clipboard test once found two threads touching it.
- Wrapping touches every text box that asks for it: run every example's self-test after a change to `lines.rs`.

## Follow-up

- Choosing any installed font by name, which needs a scan of the system's font files.
- A command for a run's own size (the model and formats keep it).
- UAX #9's L1: reset spaces at the end of each wrapped line to the paragraph's level.
- Undo keeps a whole copy of the document per step; long documents want steps that keep only what changed.
- The AccessKit tree has a run for every piece of every line, which is large for long documents.
- A selection under a piece with a background colour is hidden by it.
- Wrapped text with a background shows it only behind each line's pieces.
