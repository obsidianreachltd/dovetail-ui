# M06 — Text and input

| Field | Value |
|---|---|
| ID | M06 |
| Status | In progress |
| Depends on | M04 |
| Last updated | 2026-12-09 |

## Summary

Builds Dovetail's own text stack in `dovetail-text` (font reading, rasterising, fallback, kerning, editing), text fields with selection, input methods (IME) and the clipboard, and keyboard focus with key routing. Professional applications depend on text input that behaves like the platform, and this is the largest risk in building our own stack.

## Scope

- **In:** real fonts, a rasteriser, shaping for Latin and CJK, and font fallback.
- **In:** single-line and multi-line text fields with caret, selection and editing.
- **In:** IME composition, for languages such as Chinese and Japanese.
- **In:** copy, cut and paste with the system clipboard.
- **In:** focus order, a visible focus ring, and keys sent to the focused component.
- **Out:** complex scripts, right-to-left text and `GPOS` mark positioning ([M13](M13-complex-scripts.md)).
- **Out:** accessibility of text fields ([M07](M07-accessibility.md)).
- **Out:** rich text styles ([M26](M26-rich-text.md)).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Latin text and Chinese, Japanese or Korean text are shaped correctly, with font fallback. | Met | `dovetail-text` font, CFF and kerning tests; snapshots |
| 2 | Single-line and multi-line text fields support a caret, selection with mouse and keyboard, and editing. | Met | `crates/dovetail-controls/tests/text_field.rs`; `the_selection_is_under_the_text_and_the_caret_is_drawn`; `example-text-field --self-test` |
| 3 | IME composition works on Windows, Linux and macOS. | Partly met | Simulated IME tests and self-test; checklist passed by hand on Linux (X11, Wayland) and macOS 2026-12-08; Windows not yet |
| 4 | Copy, cut and paste work with the system clipboard. | Met | Ignored real-clipboard test and real key presses on Windows; by hand on Linux and macOS 2026-12-08 |
| 5 | Tab and Shift+Tab move focus in a predictable order, and the focused component is visible. | Met | `crates/dovetail-layout/tests/focus.rs`; focus ring GPU test; counter self-test |
| 6 | Keyboard events go to the focused component, and unhandled shortcuts pass to its parents. | Met | `dispatch_key` tests; field tests (Enter in a single-line field reaches parents) |
| 7 | Text is sharp at 100%, 150% and 200% display scale. | Met | `crates/dovetail-render/tests/sharpness.rs` |

## Decisions

### D0014 — Unicode tables generated from the Unicode Character Database (Accepted, 2026-11-20)

- **Decision:** `tools/ucd-gen` reads UCD files and writes compact Rust range tables into `dovetail-text/src/unicode/`, plus conformance test data.
- **Decision:** UCD files are downloaded from unicode.org into `tools/ucd/data` (git ignores it) when the generator first needs them, and only the files needed: `GraphemeBreakProperty.txt`, `emoji-data.txt`, `LineBreak.txt`, `Scripts.txt`, and for M13 `DerivedBidiClass.txt` and `ArabicShaping.txt`.
- **Decision:** the generated tables are committed with their Unicode version (17.0.0) and the UCD licence notice. A build never downloads anything. Never edit the tables by hand.
- **Why:** [D0002](M00-workspace-foundation.md) rules out Unicode crates, and hand-written tables would be wrong and stale.
- **Consequences:** upgrading Unicode means running the generator with a new version.
- **Consequences:** the Unicode licence notice is kept next to the tables and in `NOTICE`.
- **Consequences:** tables add tens of kilobytes to `dovetail-text`.
- **Rejected:** `unicode-segmentation`, `unicode-bidi` and similar: against D0002.
- **Rejected:** hand-written tables.
- **Settled in the plan:** the clipboard uses Dovetail's own platform code with scoped `unsafe` ([D0013](M00-workspace-foundation.md)), not a library.
- **Settled in the plan:** the rasteriser is signed-area accumulation, exact, with no hinting and grey-scale anti-aliasing only (no sub-pixel rendering).

## Built

- `crates/dovetail-text/src/font.rs`, `read.rs`: `Font`; TrueType and collections (`.ttc`): `head`, `hhea`, `maxp`, `hmtx`, `cmap` 4 and 12, `loca`, `glyf` simple and composite, `name`. Bounds-checked; bad data fails cleanly.
- `crates/dovetail-text/src/cff.rs`: CFF outlines (`OTTO` fonts), including CID-keyed fonts (`FDArray`, `FDSelect` 0 and 3); Type 2 charstrings with subroutines and flex; limits of 10 subroutine levels and 100,000 operators per glyph. `CFF2` gives `FontError::UnsupportedOutlines`.
- `crates/dovetail-text/src/raster.rs`: the rasteriser; curves split to within 0.02 pixels.
- `crates/dovetail-text/src/fonts.rs`: `Fonts::system()` (per-system list, read lazily, `DOVETAIL_FONTS` overrides), fallback, `shape`, `caret_x`, `byte_at`, `line_metrics`, kerning-pair cache.
- `crates/dovetail-text/src/language.rs`: Han characters and CJK punctuation use a font for the text's language.
- `crates/dovetail-text/src/kern.rs`: `GPOS` pair adjustment (formats 1 and 2, extension lookups), else the old `kern` table (format 0).
- `crates/dovetail-text/src/unicode/`: grapheme clusters (UAX #29) and later line breaks, from generated tables.
- `crates/dovetail-text/src/edit.rs`: `TextBuffer`; grapheme-aware caret and selection, word moves, `word_at`, `select_words`, typing undone in runs.
- `crates/dovetail-text/tests/`: `fonts.rs`, `cff.rs`, `cff_fonts.rs` (skipped unless the Adobe fonts are in `tools/fonts/`), `graphemes.rs` (766 of 766 UCD cases).
- `dovetail-core`: `KeyEvent`, `KeyCode`, `NamedKey`, `Modifiers`, `KeyHandler`, `PointerEvent`, `PointerHandler`, `ImeEvent`, `TextCursor` (caret, selection, composing range), the `Clipboard` trait and `MemoryClipboard` (used until the desktop installs the system one; line breaks read as `\n`).
- `Element` fields: `focusable`, `on_key`, `on_pointer`, `on_focus`, `on_ime`, `text_cursor`; `Style::scroll`.
- `dovetail-layout`: `focus_order`, `focus_next`, `focusable_at`, `dispatch_key` (focused element, then parents, then Enter or Space presses), `focus_ring`, `Layout::text_at`, `Layout::caret_rect`, `Layout::scroll_by` (48 pixels a notch, Shift sideways, passes to the outer element at the end), keeping a shown caret in view, multi-line measuring; `Measure::caret_x`, `byte_at`, `line_height`.
- `crates/dovetail-layout/tests/focus.rs`, `scroll.rs`.
- `dovetail-render`: `font_measure()` (real fonts; stroke font only if none can be read), `PaintInput`, focus ring, selection under text, caret (at least one physical pixel) and composing underline over it, glyphs on whole pixels at the window's scale.
- `crates/dovetail-render/tests/sharpness.rs`, `text_weight.rs`.
- `dovetail-desktop`: winit keys to `KeyEvent`, modifiers, Tab and Shift+Tab, click focuses without the ring, pointer capture and double-click counting, `set_ime_allowed` while the focused element has `on_ime`, `set_ime_cursor_area` from `caret_rect`, caret blink (Windows `GetCaretBlinkTime`, else 530 ms; hidden in background windows).
- `Context::key`, `Context::pointer`, `Context::ime`, `Context::ime_allowed`: input for self-tests.
- `crates/dovetail-desktop/src/platform/`: clipboard on Windows (`CF_UNICODETEXT`), macOS (`NSPasteboard` through the Objective-C runtime) and X11 (`libX11` by `dlopen`; a thread with its own connection and hidden window owns `CLIPBOARD`).
- `crates/dovetail-controls/src/text_field.rs`: `TextField`, one line or several, `rows`, scrolling, a long line stops at the padding as it scrolls ([#45](https://github.com/obsidianreachltd/dovetail-ui/issues/45)), Up/Down keep the column, word drag, clipboard keys, IME composing at the caret.
- `examples/text-field`: `--self-test` types, drags, undoes, adds a line, copies, pastes and composes.
- `examples/form`: a contact form; `--self-test` fills in, corrects, submits and clears it.
- `tools/ucd-gen`: generates the Unicode tables and test data.

## Left to do

- [ ] Run the IME checklist by hand on Windows with a real Japanese input method and a real Chinese pinyin one. Then mark criterion 3 Met and the milestone Done.

IME checklist, with `cargo run -p example-text-field`, for each input method:

1. Click the name field and type "nihon" (Japanese) or "zhongwen" (pinyin). The text shows underlined at the caret, and the greeting does not change yet.
2. The candidate window opens next to the caret.
3. Convert with Space and commit with Enter. The characters replace the underlined text once, nothing doubled, and the greeting shows them.
4. Ctrl+Z removes the committed text in one step.
5. Select text, then compose: the selection goes. Escape while composing leaves the text as it was.
6. Switch to direct input and type: each letter appears once.
7. Compose in the notes field, then click the name field part way: the unfinished text does not stay.

## Notes

- Keys in `TextField`: Ctrl moves or deletes by word (Alt on macOS); Ctrl+A, Z, Y, Shift+Z, C, X, V (Command on macOS). Enter adds a line only in a multi-line field. Pasted line breaks become spaces on one line.
- On Windows, AltGr arrives as Ctrl+Alt. It must type characters such as "@", not act as a shortcut.
- Text weight: coverage blended in linear light made small text too light on light backgrounds (72% of GDI+'s ink) and too heavy on dark (146%). Each glyph now carries its backdrop, the nearest element background, to the shader, which corrects to sRGB-like blending. Text over an image or translucent layer can still come out wrong.
- Sharpness at 13 px: 31/31, 178/178 and 541/541 fully covered pixels are solid at 100%, 150% and 200%, with no stray ink; ink grows 2.25× and 4.0×.
- The fallback language comes from kana or Hangul in the text, then `DOVETAIL_LANG`, then the system display language (Windows `GetUserDefaultUILanguage`, macOS `CFLocaleCopyPreferredLanguages`, else `LC_ALL`, `LC_MESSAGES`, `LANG`).
- Kerning uses every `kern` lookup, not chosen by script or language. Only the first glyph's x advance is used, between glyphs of the same font.
- The CFF `FontMatrix` is not read; outlines are taken to be in `head` units.
- Linux clipboard is X11 only; most Wayland desktops pass it on through XWayland. A native Wayland clipboard needs winit's Wayland connection, which winit does not share.
- Tests that send real key presses must check, before every key, that the window under test is in front.
- Up and Down in a multi-line field measure at the field's own `size`, not an inherited size. Dragging past a field's edge scrolls only while the pointer moves.

## Follow-up

- Native Wayland clipboard (`wl_data_device`).
- X11 `INCR` for very large text, and handing copied text to a clipboard manager when an X11 application exits.
- Insert-key clipboard shortcuts (Ctrl+Insert, Shift+Insert, Shift+Delete).
- Text fields: scroll while the pointer is held still past the edge; measure Up and Down with the inherited font size.
- Multi-line text fields: wrap long lines, as most systems' do. Up and Down would then move by the lines laid out.
- A language for each piece of text, so fallback need not guess.
- Choosing `kern` lookups by script; `CFF2` and the CFF `FontMatrix`.
- Run the text-field self-test on Linux and macOS.
- Colour emoji: no colour font tables (`COLR`, `CBDT`, `sbix`) are read, and the Linux fallback list has no emoji font, so emoji show as empty boxes there. Needs its own milestone.
