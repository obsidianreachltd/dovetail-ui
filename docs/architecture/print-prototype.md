# Printing and PDF: prototype report

This report answers the open questions in the [M24 plan](../milestones/plans/M24-printing.md):

- on a Windows printer, should text be drawn as glyph indices in a font GDI finds by name, or as outlines?
- how should CFF fonts go into a PDF, and how many system fonts are CFF?
- what should Linux do without a printing portal?
- should the preview be drawn on the CPU or the GPU?
- does a compressor of our own make PDFs small enough?
- does text measured in points lay out the same at a printer's resolution?

[D0034](../decisions/D0034-printing.md) decided them on 2026-11-30, with this report as its evidence. It follows the recommendation at the end of this report.

The code is in `prototypes/print`. It is throw-away code, but it stays in the repository so these results can be checked again. Its PDF writer, deflate compressor, font subsetting and preview are safe code in the prototype. Printing on Windows with GDI and on macOS with PDFKit needs `unsafe`, so it lives in `dovetail-desktop`'s platform modules, as [D0013](../decisions/D0013-scoped-unsafe-for-platform-code.md) requires: `platform/windows_print.rs` and `platform/macos_print.rs`. The prototype reaches them through `dovetail_desktop::prototype_print`, which is hidden from the documentation and, since M30, there only with the `prototypes` feature and will be replaced by M24's real interface.

Run it:

```sh
cargo run --release -p prototype-print
cargo run --release -p prototype-print -- --print "Printer name"
cargo run --release -p prototype-print -- --lp
cargo run --release -p prototype-print -- --pdfkit
```

It writes everything to `target/print-prototype`. With no arguments it runs every check that needs no person. `--print` prints on a named Windows printer, `--lp` prints the PDF with `lp` on Linux and macOS, and `--pdfkit` shows macOS's print dialog.

## The question

- **The painter draws only to the screen,** through the GPU. A printer and a PDF need the page as vectors: paths, text and images.
- **Windows printers** are drawn on with GDI. GDI draws text in a font it chooses by name, which may not be the file Dovetail shaped the text with. Outlines always match, but they are not text.
- **PDF fonts:** TrueType fonts embed simply. CFF fonts need other handling, and subsetting them is harder.
- **Compression:** PDF streams are compressed with deflate. Dovetail has inflate, in `dovetail-image`, but no deflate.
- **The preview** could draw the same page list on the CPU, as the PDF is written, or teach the GPU painter paths.

## The design tried

- **A page** is a list of things to draw, in points from the top-left corner with y down, as Dovetail's layout uses: filled and stroked paths, runs of shaped glyphs, and images. The same list is written to PDF, drawn on a Windows printer, and drawn in the preview.
- **Text** is shaped by `dovetail-text` at its size in points. Each glyph keeps its pen position, and the text it came from.
- **The PDF writer** (`pdf.rs`) writes PDF 1.7 with a cross-reference table:
  - paths with `m l c h f S`;
  - text with one `TJ` for each run, placing each glyph where Dovetail shaped it, from the font's own widths;
  - images as RGB with their alpha as a soft mask;
  - each TrueType font as a `Type0` font with a `CIDFontType2` descendant, `Identity-H`, glyph widths, the font file as a subset, and a `ToUnicode` map from each glyph to its text, so text can be selected and searched;
  - fonts whose licence forbids embedding (`OS/2`'s `fsType`) drawn as outlines instead.
- **The subset** (`sfnt.rs`) keeps every glyph's number and empties the glyphs not used, following composite glyphs' parts. The PDF then maps its glyph numbers straight to the font's (`/CIDToGIDMap /Identity`).
- **Deflate** (`deflate.rs`): stored blocks, and one block of the fixed Huffman codes with matches found through a hash of each three bytes. Dynamic codes are not tried.
- **Windows** (`windows_print.rs`): the printer's device context with `CreateDCW`, each page's paths with `BeginPath`, `PolyBezierTo`, `FillPath` and `StrokePath`, and text with `ExtTextOutW` and glyph indices in a font made with `CreateFontW` from the family's name. For outlines, the prototype turns each glyph into a path first. Images are left out.
- **macOS** (`macos_print.rs`): the PDF opened as a `PDFDocument` and printed with its own print operation, which gives the system's dialog with its preview and page setup.
- **Linux:** the PDF printed with `lp`.
- **The preview** (`preview.rs`): each filled path and glyph drawn with `dovetail-text`'s glyph rasteriser, and straight strokes as thin rectangles.

## Results

Run on 2026-11-30, on Windows 11, in a release build, with a two-page A4 document: wrapped text, a line of Arabic with marks, a table of 17 rows, twelve circles and an image with alpha. Segoe UI was the font. Everything passed:

| Check | Result |
|---|---|
| Our PDF's cross-reference table | Every object is where the table says, in all three files. |
| Our PDF's compressed streams | All six inflate to what went in, with our own inflater and with Python's `zlib`. |
| Our PDF's text | 111 text operators, one embedded font subset and one `ToUnicode` map. |
| GDI to "Microsoft Print to PDF", glyph indices | Printed, at 600 dpi with no offset. The PDF Windows wrote has text: 65 text operators, an embedded font and a `ToUnicode` map. |
| GDI to "Microsoft Print to PDF", outlines | Printed. The PDF has no text at all: no text operators and no fonts. |
| The preview | Both pages drawn: the text, the Arabic with its marks, the table, the colours and the image's alpha all show as they should. |
| Text measured in points against 600 dpi | The widths agree to within 0.003 points: Dovetail does not hint, so text scales exactly. |
| The deflate compressor | Its tests pass: what goes in comes out, in both ways. |
| Type-checked for Linux and macOS (arm64) | Passed. |

### Glyph indices keep text; outlines lose it

Printing through GDI with `ExtTextOutW` and glyph indices kept the text: the PDF that "Microsoft Print to PDF" wrote has text operators and a `ToUnicode` map, so its text can be selected and searched. Printing the same glyphs as outlines gave a PDF with no text, nearly five times larger: 455 KB against 97 KB.

GDI found Segoe UI by name, which is the same file Dovetail shaped with, so the glyph numbers matched. A font that GDI does not know by name, such as one an application carries with it, would need loading for GDI first, with `AddFontMemResourceEx`. That is left to M24.

### Keeping glyph numbers makes the font subset large

The subset of Segoe UI for the glyphs used was 63 KB before compression and 25 KB after. Keeping every glyph's number costs a `loca` entry and an `hmtx` entry for every glyph of the font, used or not, and Segoe UI has thousands. Numbering the kept glyphs again from 0 would make the subset a few kilobytes, at the cost of mapping glyph numbers in the PDF.

### Fixed codes make an image larger

The fixed Huffman codes shrank the page contents twelvefold (16,052 bytes to 1,112) and the font by more than half. But they made the 96 × 96 image larger: 27,648 bytes to 29,816. Fixed codes give each byte 8 or 9 bits, and an image with few repeats gains little from matches. Dynamic codes, or PNG's predictors, which PDF also has, would help. At the least, a stream should be stored when compressing makes it larger.

## Measurements

| Measurement | Result |
|---|---|
| Our PDF, streams not compressed | 130,937 bytes, written in 1.2 ms |
| Our PDF, stored deflate blocks | 131,129 bytes, written in 1.3 ms |
| Our PDF, fixed Huffman codes | 61,530 bytes, written in 4.3 ms |
| GDI to "Microsoft Print to PDF", glyph indices | 1.5 s; 96,994 bytes |
| GDI to "Microsoft Print to PDF", outlines | 1.4 s; 455,418 bytes |
| Preview, one page at 96 dpi (794 × 1123) | 4–6 ms |
| Preview, one page at 192 dpi (1587 × 2246) | 12 ms |
| Windows' font files | 524 TrueType (none forbidding embedding), 0 CFF, 15 collections |

### Still to check by hand

| Check | Windows | Linux | macOS |
|---|---|---|---|
| `dovetail.pdf` opens in a browser, Acrobat Reader and the system's reader, and looks like the preview | done | done | done |
| Its text can be selected, copied and searched, including the Arabic | done | done | done |
| `gdi-glyphs.pdf` and `gdi-outlines.pdf` look the same, and only the first has text to select | done | n/a | n/a |
| A real printer prints the pages (`--print`), with sharp text and thin lines | done | n/a | n/a |
| `lp` prints the PDF (`--lp`) | n/a | done | done |
| PDFKit's print dialog shows the PDF and prints it (`--pdfkit`) | n/a | n/a | done |
| The system's font files: how many are CFF, or forbid embedding | done | | |

## What decides

- **Text on Windows printers:** glyph indices keep text that can be selected in a PDF printer's output, and make smaller files. They need GDI to know the font: system fonts by name, and an application's own fonts loaded for GDI first. Outlines always work, so they serve fonts GDI cannot load.
- **CFF fonts:** Windows has none among its fonts. macOS and Linux are to be counted. Until they are, CFF text can be drawn as outlines in the PDF, which the writer already does for fonts it cannot embed.
- **Compression:** our own deflate is small and fast. Fixed codes are enough for text and fonts. Images need better, or should be stored.
- **The preview:** the CPU draws a busy page in 4–12 ms, the same drawing as the PDF, with no new GPU code. A preview draws each page once and keeps it, so this is fast enough.
- **Measuring:** text measured in points with the fonts' own metrics is the same at any resolution, so a page laid out once is right for the preview, the PDF and the printer.

## Recommendation

For D0034:

1. **The page list** is M24's model: paths, shaped glyph runs with their text, and images, in points. A view on a page becomes this list, laid out once in points.
2. **PDF:** our own writer, as tried, with TrueType subsets numbered again from 0, `ToUnicode` maps, and fonts that forbid embedding drawn as outlines. CFF text is drawn as outlines until a count on macOS and Linux says CFF embedding is worth doing.
3. **Deflate:** our own, beside `dovetail-image`'s inflate. Fixed codes first, a stream stored when that is smaller, and dynamic codes as a follow-up for images.
4. **Windows printing:** GDI, with text as glyph indices. An application's own fonts are loaded for GDI with `AddFontMemResourceEx`; outlines where a font cannot be loaded. Images with `StretchDIBits`.
5. **macOS printing:** our PDF, printed through PDFKit's print operation.
6. **Linux printing:** the printing portal through M23's D-Bus client, and `lp` with a small dialog of Dovetail's own where there is no portal. Saving as PDF works everywhere.
7. **The preview:** drawn on the CPU, as tried, once a page, and kept.
