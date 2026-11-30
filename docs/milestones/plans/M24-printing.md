# M24 plan — Printing

| Field | Value |
|---|---|
| ID | M24 |
| Status | Done |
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

1. [x] **Settle the open questions** below, in a decision record, D0034, after the prototype.
   - The prototype, `prototypes/print`, was built on 2026-11-30, with its [report](../../architecture/print-prototype.md). Its checks passed on Windows. Its PDF writer, deflate, font subsetting and preview are in the prototype; printing is in `platform/windows_print.rs` and `platform/macos_print.rs`, behind the hidden `dovetail_desktop::prototype_print`. The macOS and Linux printing is type-checked only. [D0034](../../decisions/D0034-printing.md) was accepted on 2026-11-30, following the report's recommendation; the report's checks by hand are part of step 16.
2. [x] **A new package, `dovetail-print`**, with the rules in `crates.md` updated. It holds the page model, page drawing, PDF writing and the preview, so no other package carries printing. Its reason: printing is a second way of drawing, which the screen's packages do not need.
   - Done. `dovetail-desktop` depends on it to install the system's printer, and the facade re-exports it as `dovetail::print`. `dovetail-image` gained public `path` and `raster` modules, a `deflate` module and `Icon::outlines`; `dovetail-text`'s `Font` gained `table_bytes` and `is_cff`.
3. [x] **Pages:**
   - `PageSetup`: the paper size (A4, Letter and others, or any size), the orientation and the margins, in points;
   - `Pages`: how many pages there are for a page setup, and the drawing of each, given by the application;
   - the page count can change with the page setup, as text flows onto more pages.
   - Done: `PageSetup`, `Paper`, `Orientation`, `Margins` and the trait `Pages`, with `DrawnPages` for two closures and `render` for a whole `PrintDocument`.
4. [x] **Page drawing**, `PageCanvas`, in points from the top-left corner:
   - paths from `dovetail-image`'s path type, filled and stroked, with transforms and clipping;
   - rectangles and rounded rectangles, with fill, border and the theme's colours;
   - text: a shaped run in a font, size and colour, kept as glyphs with the text they came from;
   - images, at their size or any other;
   - recorded as a list of commands, so the same page can be written to PDF, sent to a printer and drawn in the preview.
   - Done: `PageCanvas` records `Command`s, with icons drawn as vectors and links. A page holds no `Rc`, so a PDF is written on a task's thread. Text is shaped with `PageMeasure`, the screen's fonts measured in points.
5. [x] **Views on pages:** a view made with `ui!` is laid out at a given width with layout's lines, and its boxes drawn on a page: backgrounds, borders, rounded corners, styled text with underlines and links, and pictures. A tall view is split across pages at line boundaries. A GPU canvas inside it is left blank, with a warning in development.
   - Done: `ViewPages`, which also breaks above pictures and empty boxes, and draws more on each page with `decorate`, such as page numbers. A view is built in a tree of its own, with the light theme unless it brings its own.
6. [x] **PDF output,** written by Dovetail's own code ([D0002](../../decisions/D0002-build-own-stack.md)):
   - objects, page tree, content streams and the cross-reference table, for PDF 1.7;
   - deflate compression, with a compressor of our own in `dovetail-image` beside its inflate;
   - fonts: TrueType fonts subset to the glyphs used, as CID fonts with `Identity-H`; CFF fonts as D0034 decides; each with a `ToUnicode` map, so text can be selected and searched;
   - a font whose licence forbids embedding (its `OS/2` table says so) is drawn as outlines instead;
   - images with their alpha as a soft mask, JPEGs kept as they are;
   - links as link annotations, and the document's title and author;
   - saving runs as a task, with progress.
   - Done. Subsets are numbered again from 1, and carry an empty `cmap`. Synthetic italic is a slanted text matrix and synthetic bold is filled and stroked text. Colours with alpha use a graphics state of their own.
7. [x] **Printing on Windows:** the print dialog (`PrintDlgExW`) and page setup (`PageSetupDlgW`), then each page drawn with GDI into the printer's device context: paths, fills, clipping, and text as D0034 decides.
   - Done in `platform/windows_printer.rs`. GDI works in hundredths of a point through a world transform. The font GDI finds is compared with Dovetail's by its `head` table, and loaded with `AddFontMemResourceEx` when it differs. The printer and its settings are kept between dialogs. Printed through GDI to "Microsoft Print to PDF", the example's report kept its text: 36 text operators and two embedded fonts with `ToUnicode` maps, 189 KB. `dovetail_desktop::print_without_dialog` prints with no dialog, for checks by hand.
8. [x] **Printing on macOS:** the pages written to PDF in memory, opened with PDFKit, and printed with its print operation, which gives the system's dialog with its own preview and page setup (`NSPageLayout`).
   - Done in `platform/macos_printer.rs`, type-checked only. Page setup goes through the shared `NSPrintInfo`.
9. [x] **Printing on Linux:** the pages written to PDF and handed to the desktop's printing portal (`org.freedesktop.portal.Print`: `PreparePrint` for the dialog and page setup, `Print` for the file). Where there is no portal, as D0034 decides.
   - Done in `platform/linux_print.rs`, type-checked only. The D-Bus client from M23's prototype moved to `dovetail-desktop/src/dbus.rs`, with fd passing (`platform/linux_fd.rs`, `sendmsg` with `SCM_RIGHTS`). Page Setup shows Dovetail's own dialog, because `PreparePrint` shows the whole print dialog; the paper can still be changed there. Where there is no portal, Print shows Dovetail's own dialog and prints with `lp`. Unsure until checked by hand: the portal's page-setup keys, and GTK's name for Tabloid paper.
10. [x] **Print preview:** a `PrintPreview` control that shows the pages as they will print, drawn on the CPU to bitmaps at the screen's scale and kept while they do not change, with zoom, page by page and two pages side by side, and the keyboard.
   - Done. Only the pages in sight are drawn, at the largest monitor scale, and kept until the pages, setup or zoom change.
11. [x] **Commands:** Print (Mod+P), Page Setup and Save as PDF, defined for an application's `Pages` the way `Document::add_commands` defines saving.
   - Done: `Printing`, made with `use_state`, and `Printing::add_commands`. `PrintDialogs` shows its questions, the progress of saving, and Dovetail's own print dialog (with `lp`) and page setup where the system has none.
12. [x] **Accessibility:** the preview has a role and a label for each page. The PDF has its text in reading order; tagged PDF is a follow-up.
13. [x] **Testing tools:** a fake printer for `TestUi` that records the pages printed, and a small PDF reader for tests only, which reads the pages, the text through `ToUnicode`, and the fonts.
   - Done: `dovetail_print::testing::{TestPrinter, PdfReader}`. The reader also checks the cross-reference table, and reads images, links and the title.
14. [x] **Example:** a new `examples/printing`, a short report with a table, styled text, a drawing and an image, printed, previewed and saved as PDF. Its `--self-test` saves a PDF and checks its pages, text and fonts with the test reader. Add it to `examples/README.md` and the root README.
   - Done, with a chart drawn on a page of its own and page numbers. Its self-test passes on Windows, and CI runs it on all three systems. It also writes pictures of its pages (`--pictures`), prints without the dialog (`--print-to`), and measures (`--measure`).
15. [x] **Tests**, listed under Testing below.
   - Done: unit tests in `dovetail-print` and `dovetail-image`, `crates/dovetail-print/tests/print.rs`, and a picture of a page of shapes in `tests/pictures/`. Measured on 2026-11-30 on Windows in a release build: 99 A4 pages laid out and drawn in 411 ms, written as PDF in 82 ms, 269 KB; one page previewed at 96 dpi in 18 ms.
16. [x] **Checks by hand** on Windows, Linux and macOS, then the report.
   - Checked by hand on Windows, Linux and macOS on 2026-11-30, and all looked right: the PDFs open with their text selectable and searchable, Arabic included, and printing through each system's dialog works, through the portal and `lp` on Linux and PDFKit on macOS. The [report](../reports/M24-printing.md) is written. Counting CFF fonts on macOS and Linux is a follow-up.
   - The checks were: open the example's PDF (`--pictures DIR`) and a GDI print to "Microsoft Print to PDF" (`--print-to`) in Acrobat Reader, a browser, macOS Preview and a Linux reader, and select and search their text, Arabic included; print on a real printer through each system's dialog; the portal and `lp` on Linux; PDFKit and `NSPageLayout` on macOS; a screen reader on the preview; and counting CFF fonts on macOS and Linux.

## Prototypes and open decisions

Decided in [D0034](../../decisions/D0034-printing.md). The prototype, `prototypes/print`, and its [report](../../architecture/print-prototype.md) answer each question below; its recommendation is in the report.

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
