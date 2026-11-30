# D0031 — Rich text: wrapping in layout, styled spans in one text box, and a model of paragraphs and runs

| Field | Value |
|---|---|
| ID | D0031 |
| Status | Accepted |
| Date | 2026-11-27 |

## Context

M26 adds text with styles: a view and an editor, a formatting toolbar, copy and paste with other applications, and Markdown ([M26 plan](../milestones/plans/M26-rich-text.md), step 1). Its plan leaves eight questions open:

- **Where wrapping lives:** in layout for every text box, or in rich text alone.
- **One editor or two:** whether `TextField` is built on the rich model.
- **The model's shape:** paragraphs of runs, or one string with style ranges over it.
- **Undo:** how runs of typing join into one step in `History`.
- **Clipboard formats on Linux.**
- **What a link does.**
- **AccessKit's text runs:** how far they carry bold, italic and links.
- **Large text:** whether only the paragraphs that changed are laid out again.

Today a text box has one size, one colour and one weight, and breaks lines only at `\n`. Painting, the caret and selection, the place under the pointer, and the AccessKit tree each split the text at `\n` themselves.

## Decision

### Wrapping lives in layout

- `Style::wrap`, inherited like the font size, makes the text inside wrap to the width it is given.
- Layout finds where lines may end with UAX #14, in `dovetail-text` (`line_breaks`, with tables from `tools/ucd-gen`, D0014). It breaks inside a word only when a word is wider than the line. `dovetail-layout` now depends on `dovetail-text`, which depends on nothing.
- Layout keeps each text box's lines: the bytes each holds, where it is, and its pieces in visual order. Painting, the caret and selection, the place under the pointer and the AccessKit tree all read those lines, so they cannot disagree.
- A box whose height depends on its width is measured at the width it is offered. A box that does not wrap is laid out as before.

### Styled text is one text box with spans

- A paragraph, or a whole document, is one text box. `Element::rich_text` gives the text inside spans of style (a size, a weight, italic, underline, strikethrough, a colour, a background, a font family and a link) and a style for each paragraph (alignment, an indent, space above and below, and a mark such as a bullet or a number).
- Layout measures each piece of a line in its own style, and each line is as tall as its tallest piece. The bidirectional algorithm runs on the whole paragraph, then the lines are broken, then each line's pieces are put in visual order.
- Since it is one text box, the caret, the selection, the input method and the AccessKit text runs work across styles as they do in plain text, with byte offsets into the whole text.

### Fonts

- `TextStyle` gains italic and a family. Italic uses the system's italic file where it has one (Segoe UI and DejaVu Sans do), and otherwise slants the glyphs by a fifth of their height, as bold is thickened where no file exists.
- A family is one of three generic ones: sans-serif (the default), serif and monospace, each mapped to known files on each system. Naming any font installed is left for later: it needs a scan of every font file.

### Two editors

- `TextField` stays on `TextBuffer`. `RichTextEditor` is a new control on the rich model. Both lay out through the same code in layout, so wrapping and geometry are shared.

### The model: paragraphs of runs

- A new package, `dovetail-richtext`, holds a `RichDocument`: paragraphs, each with a style and runs of text that share a style. Positions are a paragraph and a byte in it, kept on grapheme boundaries.
- For showing, the document becomes one string, with paragraphs joined by `\n`, and the spans and paragraph styles for `rich_text`.

### Undo joins typing

- Every change goes through `History`. `History::apply_joined` takes a key: an edit with the same key as the last step, when nothing was undone since, joins that step. The editor uses one key for each run of typing and one for each run of deleting, as `TextBuffer` does.

### Clipboard formats

- `Clipboard` gains `formats`, which returns what is on the clipboard in HTML and RTF where there is any, and `set_formats`, which puts several on at once. Both have defaults, so other clipboards still work with text alone.
- Windows: `HTML Format` and `Rich Text Format`. macOS: `public.html` and `public.rtf`. X11: `text/html`. Plain text always goes with them.
- HTML and RTF are read only as far as the model's styles go, with Dovetail's own small readers ([D0002](D0002-build-own-stack.md)). Anything else is dropped, and when reading fails the plain text is used.

### Links

- The view and the editor give a pressed link to the application first, through `on_link`. If it does nothing with it, a web address (`http`, `https` or `mailto`) opens in the user's browser, through a hook in core that the desktop installs (`ShellExecuteW` on Windows, `NSWorkspace` on macOS, `xdg-open` elsewhere).
- In the view, links are reached with the keyboard by moving the caret into them, with the arrow keys, and Enter follows the one the caret is in. Tab moves to the next link. Assistive tools read links as text runs with a URL.

### Accessibility

- The editor is a multi-line text input and the view a read-only one. Each AccessKit text run is one piece of one line, so it has one style: its font size, weight, italic, underline, strikethrough and colour, and its link's URL.

### Large text

- The whole text box is laid out again when it changes, using the cache of shaped lines. M26 measures this against a document of 100,000 words. Laying out only the paragraphs that changed is left for later if that is too slow.

## Consequences

- Every text box can wrap, not only rich text. Labels and multi-line fields can use it.
- Code that read text boxes by splitting at `\n` reads layout's lines instead.
- A whole rich document is one text box: simple to edit, but laid out whole on every change.
- Only three families can be chosen until a font scan exists.
- On Linux, styled copy and paste works through X11 and XWayland, not Wayland's own clipboard.

## Alternatives considered

- **Rich layout of its own, outside layout:** each paragraph built as rows of boxes measured while building. Components cannot measure text, and caret, selection, input methods and AccessKit would all need doing again.
- **A box for each run, flowed by layout:** a run that crosses lines is not one rectangle, so painting and hit testing would need fragments of boxes.
- **One string with style ranges as the model:** simpler to search, but paragraph styles and lists fit paragraphs better, and editing would have to move every range after each change.
- **`TextField` on the rich model:** one editor to fix, but a large change to a control that works, for no gain to plain fields.
- **Links as their own focusable elements:** they cannot be inside one text box, which is what makes selection and input methods simple.
