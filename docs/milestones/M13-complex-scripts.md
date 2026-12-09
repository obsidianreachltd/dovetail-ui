# M13 — Complex scripts

| Field | Value |
|---|---|
| ID | M13 |
| Status | In progress |
| Depends on | M06 |
| Last updated | 2026-12-09 |

## Summary

Shape and lay out text in scripts whose letters change form or whose direction runs right to left, starting with Arabic. Applications must show their users' languages correctly, and Arabic tests both hard parts at once: letters that join in context, and right-to-left text mixed with left-to-right on one line.

## Scope

- **In:** OpenType `GSUB` for Arabic joining forms (`isol`, `init`, `medi`, `fina`) and required ligatures (`rlig`).
- **In:** `GPOS` mark positioning.
- **In:** Arabic joining types from the generated Unicode tables ([D0014](M06-text-and-input.md)).
- **In:** the Unicode bidirectional algorithm: levels and run order on a line.
- **In:** caret movement and selection in mixed-direction text in `TextField`.
- **Out:** scripts that need a full shaping engine, such as Indic scripts: after the first release ([R01](R01-first-release.md)).
- **Out:** vertical text: after the first release.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Arabic words join correctly (isolated, initial, medial and final forms, and lam-alef), checked against known glyph sequences for a system font. | Met | `dovetail-text/tests/arabic.rs`: Segoe UI against its presentation forms and against Uniscribe's `ScriptShape` |
| 2 | A line mixing Arabic and English shows each run in the right order, checked against the bidirectional test data. | Met | `dovetail-text/tests/bidi.rs`: every case of `BidiTest.txt` (770,241) and `BidiCharacterTest.txt` (91,707) where downloaded; a sample everywhere |
| 3 | The caret moves and selection works in mixed-direction text, in visual order. | Met | `arabic.rs` caret tests; `examples/text-field --self-test` |
| 4 | Arabic text is sharp at 100%, 150% and 200% display scale. | Met | `dovetail-render/tests/sharpness.rs` |

## Decisions

### D0018 — Complex scripts: the full bidirectional algorithm, paragraph direction, one caret (Accepted, 2026-11-23)

- **Decision:** build the whole UAX #9: P2–P3, X1–X10 (embeddings, overrides, isolates), W1–W7, N0–N2 with bracket pairs, I1–I2, L1–L2. Data comes from `tools/ucd-gen`.
- **Decision:** a paragraph takes its direction from its first strong letter (P2, P3). A right-to-left paragraph lines up on the right of its box.
- **Decision:** one caret. At a direction change it sits next to the character before it in the text, as Windows, macOS and browsers do. Left and Right move it in visual order: Left always moves left on the screen.
- **Why:** text with explicit direction characters, isolates and brackets must show as Unicode says; Arabic labels must line up as readers expect without work from the application.
- **Consequences:** nothing has to be added to the algorithm later. With one caret, the side a new character goes at a direction boundary is not always shown.
- **Consequences:** each hard line break starts a new paragraph, as UAX #9 says for paragraph separators.
- **Rejected:** only implicit levels: text with explicit characters or brackets shows wrongly.
- **Rejected:** always left-to-right paragraphs: a mainly Arabic label reads oddly.
- **Rejected:** a split caret: clearer about where typing goes, but rarely seen now.

## Built

- `tools/ucd-gen` writes `crates/dovetail-text/src/unicode/bidi_tables.rs`: Bidi_Class (with `@missing` defaults), brackets, mirrors, Joining_Type. UCD 17.0.0 files in `tools/ucd/data/17.0.0/`.
- `crates/dovetail-text/src/bidi.rs`: `BidiLevels` resolves a line; `visual_order` gives its order.
- `crates/dovetail-text/src/otl.rs`: `GSUB` lookup types 1, 2, 4, 5, 6 (all formats), 7, nested lookups, `GDEF` lookup flags (skip bases, ligatures, marks, mark attachment classes, mark filtering sets); `GPOS` mark to base, mark to ligature, mark to mark, extension lookups.
- `crates/dovetail-text/src/shaping.rs`: Arabic joining (skipping transparent characters); features `ccmp`, `isol`, `fina`, `medi`, `init`, `rlig`, `calt`, `liga`, `mark`, `mkmk`; runs split by level, font and script, put in visual order; mirrored brackets in right-to-left runs; marks use their letter's font.
- `ShapedGlyph` has `byte_end`, `y`, `rtl`; `ShapedLine` has `rtl`, `clusters`, `caret_x`, `byte_at`, `selection` (one piece per on-screen run) and `move_visually`.
- `Fonts` (`fonts.rs`) offers the same caret calls and keeps the last 512 shaped lines.
- Geeza Pro (macOS) and Noto Sans Arabic (Linux) are in the system font lists; Segoe UI and Arial cover Windows.
- `dovetail-layout`'s `Measure` trait: `selection`, `is_rtl`, `line_start`, `graphemes`, with left-to-right defaults.
- `TextBuffer::move_visually` (`edit.rs`), used by `TextField` for Left and Right.
- Right-to-left lines line up on the right in painting, cursor geometry, clicks and AccessKit text runs (which carry their direction). A right-to-left text box goes to the right of a `Box` or `Stack` that places children at the start.
- Tests: `crates/dovetail-text/tests/bidi.rs`, `crates/dovetail-text/tests/arabic.rs`, samples in `crates/dovetail-text/tests/data`, `crates/dovetail-render/tests/sharpness.rs`.
- `examples/text-field --self-test`: mixed text typed in; Right visits all 11 caret places once; Shift+Right across a direction change gives two pieces; Arabic lines up on the right.

## Left to do

- [ ] Windows: read Arabic and mixed text in the `text-field` example by hand (joining, order, caret, selection). Done on Linux and macOS.

## Notes

- Segoe UI's lam-alef is two joined glyphs made by chained-context rules, not the single presentation-form glyph. Windows' own shaper gives the same, so tests check against that.
- Glyph numbers depend on the font. Glyph-sequence tests look glyphs up by name or the font's own forms, and are skipped where Segoe UI is missing.
- The full bidirectional test files are about 15 MB. Only every 40th `BidiTest.txt` case and every 50th `BidiCharacterTest.txt` case are committed.
- Sharpness is tested at 20 pixels: at 13 pixels Arabic strokes cover no pixel fully.
- In right-to-left runs, kerning is moved to the glyph on the left.
- Shaping runs for every measure; the 512-line cache keeps carets and clicks from shaping a line more than once.

## Follow-up

- A setting to force a paragraph's direction (D0018).
- `GPOS` cursive attachment (`curs`), needed by Nastaliq fonts.
- Moving by word in visual order: Ctrl+Left and Ctrl+Right still move in text order.
- A right-to-left text box in a `Row` or `Column` that places children at the start still goes at the start.
- Screen reader checks of right-to-left text runs, with [M07](M07-accessibility.md)'s checks by hand.
