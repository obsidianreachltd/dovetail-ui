# M24 plan — Printing

| Field | Value |
|---|---|
| ID | M24 |
| Status | In progress |
| Overview | [M24 overview](../overviews/M24-printing.md) |
| Last updated | 2026-11-30 |

## Goal

Let applications print and save as PDF: pages laid out and drawn by the application, the system's print dialog, and a preview.

## Starting point

- **The painter** (`dovetail-render`) draws layout's boxes with the GPU: rectangles, rounded corners, borders, glyphs from an atlas, and images. Layout's `Content` is an element with its style, text with its laid-out lines and styled pieces (M26), or a picture (M17).
- **GPU canvases** (M09) draw with wgpu directly, through `CanvasPainter`. What they draw cannot become vectors.
- **Text** (`dovetail-text`): TrueType and CFF fonts are read by Dovetail's own code, with outlines, metrics, kerning, shaping for complex scripts (M13), and the system's font files, with italic and the three generic families (M26). Layout breaks text into lines (M26) with any `Measure`.
- **Images** (`dovetail-image`): PNG, JPEG and GIF decoding, a CPU rasteriser for paths with strokes and affine transforms (used for icons), and inflate. There is no deflate, so nothing can be compressed yet.
- **Documents** (M11): the system's file dialogs to choose where to save, behind `FileDialogs` with a fake for tests. Tasks run off the UI thread with progress.
- **Rich text** (M26): a `RichTextView` lays out a whole document in one text box.
- **Platform code** ([D0013](../../decisions/D0013-scoped-unsafe-for-platform-code.md)): nothing prints yet. On Linux, the printing portal needs D-Bus, which [M23](M23-notifications-and-tray.md)'s step 3 adds. If M24 reaches Linux printing first, it does that step.

## Steps

1. [ ] **Settle the open questions** below, in a decision record, D0034, after the prototype.
   - The prototype, `prototypes/print`, was built on 2026-11-30, with its [report](../../architecture/print-prototype.md). Its checks passed on Windows. Its PDF writer, deflate, font subsetting and preview are in the prototype; printing is in `platform/windows_print.rs` and `platform/macos_print.rs`, behind the hidden `dovetail_desktop::prototype_print`. The macOS and Linux printing is type-checked only. D0034 is written after the report's checks by hand.
2. [ ] **A new package, `dovetail-print`**, with the rules in `crates.md` updated. It holds the page model, page drawing, PDF writing and the preview, so no other package carries printing. Its reason: printing is a second way of drawing, which the screen's packages do not need.
3. [ ] **Pages:**
   - `PageSetup`: the paper size (A4, Letter and others, or any size), the orientation and the margins, in points;
   - `Pages`: how many pages there are for a page setup, and the drawing of each, given by the application;
   - the page count can change with the page setup, as text flows onto more pages.
4. [ ] **Page drawing**, `PageCanvas`, in points from the top-left corner:
   - paths from `dovetail-image`'s path type, filled and stroked, with transforms and clipping;
   - rectangles and rounded rectangles, with fill, border and the theme's colours;
   - text: a shaped run in a font, size and colour, kept as glyphs with the text they came from;
   - images, at their size or any other;
   - recorded as a list of commands, so the same page can be written to PDF, sent to a printer and drawn in the preview.
5. [ ] **Views on pages:** a view made with `ui!` is laid out at a given width with layout's lines, and its boxes drawn on a page: backgrounds, borders, rounded corners, styled text with underlines and links, and pictures. A tall view is split across pages at line boundaries. A GPU canvas inside it is left blank, with a warning in development.
6. [ ] **PDF output,** written by Dovetail's own code ([D0002](../../decisions/D0002-build-own-stack.md)):
   - objects, page tree, content streams and the cross-reference table, for PDF 1.7;
   - deflate compression, with a compressor of our own in `dovetail-image` beside its inflate;
   - fonts: TrueType fonts subset to the glyphs used, as CID fonts with `Identity-H`; CFF fonts as D0034 decides; each with a `ToUnicode` map, so text can be selected and searched;
   - a font whose licence forbids embedding (its `OS/2` table says so) is drawn as outlines instead;
   - images with their alpha as a soft mask, JPEGs kept as they are;
   - links as link annotations, and the document's title and author;
   - saving runs as a task, with progress.
7. [ ] **Printing on Windows:** the print dialog (`PrintDlgExW`) and page setup (`PageSetupDlgW`), then each page drawn with GDI into the printer's device context: paths, fills, clipping, and text as D0034 decides.
8. [ ] **Printing on macOS:** the pages written to PDF in memory, opened with PDFKit, and printed with its print operation, which gives the system's dialog with its own preview and page setup (`NSPageLayout`).
9. [ ] **Printing on Linux:** the pages written to PDF and handed to the desktop's printing portal (`org.freedesktop.portal.Print`: `PreparePrint` for the dialog and page setup, `Print` for the file). Where there is no portal, as D0034 decides.
10. [ ] **Print preview:** a `PrintPreview` control that shows the pages as they will print, drawn on the CPU to bitmaps at the screen's scale and kept while they do not change, with zoom, page by page and two pages side by side, and the keyboard.
11. [ ] **Commands:** Print (Mod+P), Page Setup and Save as PDF, defined for an application's `Pages` the way `Document::add_commands` defines saving.
12. [ ] **Accessibility:** the preview has a role and a label for each page. The PDF has its text in reading order; tagged PDF is a follow-up.
13. [ ] **Testing tools:** a fake printer for `TestUi` that records the pages printed, and a small PDF reader for tests only, which reads the pages, the text through `ToUnicode`, and the fonts.
14. [ ] **Example:** a new `examples/printing`, a short report with a table, styled text, a drawing and an image, printed, previewed and saved as PDF. Its `--self-test` saves a PDF and checks its pages, text and fonts with the test reader. Add it to `examples/README.md` and the root README.
15. [ ] **Tests**, listed under Testing below.
16. [ ] **Checks by hand** on Windows, Linux and macOS, then the report.

## Prototypes and open decisions

To be decided in D0034. The prototype, `prototypes/print`, and its [report](../../architecture/print-prototype.md) answer each question below; its recommendation is in the report.

- **Text on a Windows printer:** GDI draws text with `ExtTextOutW` and glyph indices, in a font chosen by name, which may not be the file Dovetail shaped with. Drawing each glyph's outline as a path always matches, but the text cannot be selected when printed to a PDF printer. The prototype tries both, with "Microsoft Print to PDF" and a real printer.
  - Prototyped: glyph indices kept the text, selectable in the PDF that "Microsoft Print to PDF" wrote, at a fifth of the size; outlines lost it. An application's own fonts would need loading for GDI.
- **CFF fonts in PDF:** subsetting CFF is harder than TrueType. Embed the whole font, subset it, or draw CFF text as outlines. Most system fonts are TrueType; the prototype counts which are not on each system.
  - Prototyped: Windows has 524 TrueType font files and no CFF ones. macOS and Linux are to be counted.
- **Linux without a portal:** on a desktop with no printing portal, use Dovetail's own small dialog that lists printers with `lpstat` and prints with `lp`, or only save as PDF.
  - Prototyped: `lp` prints a PDF; not yet run. The portal needs M23's D-Bus client.
- **The preview:** drawn on the CPU with `dovetail-image`'s rasteriser and the glyph rasteriser, or drawn on the GPU by teaching the painter paths. The CPU is simpler and is the same drawing as the PDF; the prototype measures a busy page.
  - Prototyped: the CPU draws a busy A4 page in 4–6 ms at 96 dpi and 12 ms at 192 dpi.
- **Deflate:** a compressor of our own (fixed or dynamic Huffman codes with a simple match search), or stored blocks only at first. The prototype measures the sizes.
  - Prototyped: fixed codes shrank page contents twelvefold and the font by more than half, but made an image larger. Images need dynamic codes or storing.
- **Views on pages:** whether drawing layout's boxes needs a `Measure` that matches the printer, or whether measuring in points with the fonts' own metrics is enough. Text must break the same in the preview, the PDF and on paper.
  - Prototyped: text measured in points is within 0.003 points of the same text at 600 dpi, since Dovetail does not hint.

## Risks

- **PDF readers are strict in different ways.** Every PDF is checked with the test reader in CI, and with Adobe Acrobat Reader, a browser, macOS Preview and a Linux reader by hand.
- **Font licences** may forbid embedding. Those fonts are drawn as outlines, and the PDF says nothing false about them.
- **GDI's text and paths** differ from what Dovetail draws, especially for curves and thin lines. The prototype prints a test sheet with each.
- **Printers cannot be tested in CI.** The fake printer and "Microsoft Print to PDF" on Windows, `cups-pdf` on Linux and saving to PDF from the macOS dialog stand in for paper; a real printer is a check by hand.
- **Large documents** could be slow to write. Writing runs as a task, and a 100-page document is measured.

## Testing

- **Unit tests:**
  - deflate against inflate, for random and real data;
  - font subsetting: the subset font is read back by `dovetail-text`, with the same outlines for each glyph used;
  - the `ToUnicode` map for ligatures and Arabic;
  - page setups, the page count as text flows, and splitting a tall view at line boundaries;
  - each `PageCanvas` command written to PDF and read back by the test reader.
- **Picture tests:** each page drawn by the preview, compared with saved pictures, as M20's are.
- **Tests without a window** (`TestUi`): Print, Page Setup and Save as PDF run through the fake printer and the fake file dialogs.
- **The example's self-test,** run in CI on all three systems: a PDF with the right pages, text and embedded fonts.
- **Measurements:** the time and size to write a 100-page report, and the time to draw a busy page in the preview.
- **Checks by hand,** on Windows, Linux and macOS:
  - the PDF opens in Acrobat Reader, a browser, macOS Preview and a Linux reader, and its text can be selected and searched, including Arabic;
  - the system's print dialog shows, its page setup changes the pages, and a printer, or the system's PDF printer, prints what the preview shows;
  - text and thin lines are sharp on paper, at 600 dpi or more;
  - a screen reader reads the preview's pages.

## Done when

Copied from the overview.

1. An application's pages save as a PDF that opens in common readers, with text that can be selected and searched.
2. Printing through the system's dialog prints the same pages on Windows, Linux and macOS.
3. Text and shapes are drawn as vectors, sharp at the printer's resolution.
4. A view made with `ui!` prints as it is laid out on the page.
5. The print preview shows the pages as they will print.
6. The example's self-test saves a PDF and checks its pages, text and fonts.
