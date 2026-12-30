# M24 — Printing

| Field | Value |
|---|---|
| ID | M24 |
| Status | Done |
| Depends on | M11, M13, M15, M17 |
| Last updated | 2026-12-30 |

## Summary

Lets applications print and save as PDF: pages laid out and drawn by the application, the system's print dialog, and a preview. The painter draws only to the screen through the GPU, so printing is a second way of drawing, as vectors, shared by the PDF, the printer and the preview. [R01](R01-first-release.md)'s validation editor prints its board and saves it as PDF.

## Scope

- **In:** pages with paper size, orientation and margins, drawn by the application.
- **In:** page drawing as vectors: paths, rectangles, text kept as text, images, links.
- **In:** views made with `ui!` laid out and drawn on pages.
- **In:** a PDF writer of our own with fonts embedded.
- **In:** the system's print dialog and page setup on each system, and a print preview control.
- **In:** an example with a `--self-test` that saves a PDF and checks it.
- **Out:** reading or editing PDF files.
- **Out:** printing the screen as it is.
- **Out:** printing what a GPU canvas ([M09](M09-custom-gpu-canvas.md)) draws: the application draws its pages again with `PageCanvas`.
- **Out:** printer-specific features beyond the system's dialog.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | An application's pages save as a PDF that opens in common readers, with text that can be selected and searched. | Met | `crates/dovetail-print/tests/print.rs` and the example's self-test read the PDF back; opened by hand on all three systems, Arabic included. |
| 2 | Printing through the system's dialog prints the same pages on Windows, Linux and macOS. | Met | Checked by hand: GDI on Windows, PDFKit on macOS, the portal and `lp` on Linux. |
| 3 | Text and shapes are drawn as vectors, sharp at the printer's resolution. | Met | The PDF holds text and paths; GDI to "Microsoft Print to PDF" kept the text; checked on paper. |
| 4 | A view made with `ui!` prints as it is laid out on the page. | Met | `a_tall_view_is_split_between_lines`; the example's report pages. |
| 5 | The print preview shows the pages as they will print. | Met | `the_preview_draws_a_page_as_its_saved_picture`; the self-test finds each page by its label. |
| 6 | The example's self-test saves a PDF and checks its pages, text and fonts. | Met | `cargo run -p example-printing -- --self-test`, in CI on all three systems. |

## Decisions

### D0034 — Printing: a page list in points, our own PDF writer, GDI on Windows, PDFKit on macOS and the portal on Linux (Accepted, 2026-11-30)

- **Decision:** a new package, `dovetail-print`. A page is a list of drawing commands in points from the top-left, y down: filled and stroked paths with transforms and clips, runs of shaped glyphs each keeping its text, images and links. The same list is written to PDF, drawn on a Windows printer and drawn in the preview.
- **Pages:** a page holds no `Rc`, so a PDF is written on a task's thread. Text is shaped by `dovetail-text` in points with the fonts' own metrics. Dovetail does not hint, so this matches 600 dpi within 0.003 points. Views are laid out once, in points, with no printer measure.
- **PDF:** PDF 1.7 with a cross-reference table. Each TrueType font is a `Type0` font with a `CIDFontType2` descendant and `Identity-H`. Subsets hold only the glyphs used, numbered again from 1 with glyph 0 kept; the PDF's glyph codes are the new numbers. Each has a `ToUnicode` map.
- **Fonts drawn as outlines instead:** fonts whose `OS/2` `fsType` forbids embedding, and CFF fonts (until macOS and Linux are counted; Windows has none).
- **Synthetic styles:** italic is a slanted text matrix; bold is filled and stroked text. Colours with alpha use a graphics state of their own.
- **Images:** RGB with alpha as a soft mask. JPEGs kept as they are, with `DCTDecode`.
- **Deflate:** our own in `dovetail-image`, beside inflate: one block of fixed Huffman codes, matches found by a hash of each three bytes. A stream is stored when compressing would make it larger.
- **Windows:** `PrintDlgExW` and `PageSetupDlgW`. GDI draws in points through `SetWorldTransform`; paths, `SelectClipPath`, images through `StretchDIBits` on white. Text is `ExtTextOutW` with glyph indices in a font made by name; the font GDI picks is compared with Dovetail's by its `head` table. If it differs, Dovetail's font is loaded with `AddFontMemResourceEx` and compared again. If it still differs, or the text is synthetic bold or italic, glyphs are drawn as outlines.
- **macOS:** the pages written to PDF in memory, opened as a `PDFDocument`, printed with its print operation (system dialog, preview, PDF button). Page setup is `NSPageLayout`.
- **Linux:** `org.freedesktop.portal.Print` through our own D-Bus client: `PreparePrint` for the dialog, `Print` with the PDF as a file descriptor (`sendmsg` with `SCM_RIGHTS`, in platform code). Without a portal, a small Dovetail dialog lists printers from `lpstat` and prints with `lp`. Page Setup always shows Dovetail's own dialog, because `PreparePrint` shows the whole print dialog with a Print button.
- **The host:** `dovetail-print` defines a `Printer` host, installed per thread like file dialogs. It returns false when it cannot, and the caller falls back to the `lp` dialog or to saving as PDF. `dovetail-desktop` depends on `dovetail-print` and installs the system's printer. Tests install `TestPrinter`.
- **Preview:** drawn on the CPU with `dovetail-image`'s rasteriser and the glyph rasteriser, at the screen's scale, and kept until the page or zoom changes.
- **Consequences:** one model, so a test that reads the PDF checks what the printer and preview get. A font that cannot be embedded or loaded by GDI prints as outlines, not selectable in a PDF printer's output. Images compress poorly until dynamic codes exist.
- **Rejected:** glyph outlines on Windows (text lost, files five times larger). Keeping glyph numbers in subsets (a `loca` and `hmtx` entry per font glyph: Segoe UI's subset was 25 KB compressed). Subsetting CFF (hard; no CFF fonts on Windows). GPU preview (more code, nothing gained at 4–12 ms a page). Only saving as PDF on Linux without a portal. A PDF or compression library ([D0002](M00-workspace-foundation.md)).

### D0056 — Pages may have sizes of their own, and are made smaller where the printer has no such paper (Accepted, 2026-12-29)

- **Decision:** `Pages::page_size` gives the size of each page for a page setup. Its default is the setup's size, so applications that do not use it do not change. `render`, the PDF and the preview use it.
- **Decision:** a page larger than its paper is made smaller to fit, in the middle, and is never cut off. A smaller page keeps its size. A page on its side stays on its side.
- **Decision:** the application is told with `PrintOutcome::Reduced`, which names the pages made smaller. `Printed` still means that every page is at its own size.
- **Windows:** `ResetDCW` changes the paper between pages, to one the driver lists of the page's size. If there is none, or the driver refuses, the page is fitted to the paper it has.
- **macOS:** a job has one paper, the one in the dialog. AppKit, PDFKit and Core Printing were each tried, printing to a file. PDFKit cuts off larger pages, or with scaling shrinks every page a little. So pages of other sizes are printed from a view of our own, which fits each to the paper. A document on one size still goes through PDFKit.
- **Linux:** the portal takes one page setup for a job, so pages are fitted to the paper chosen in the dialog. `lp` is the same.
- **Consequences:** a new `PrintOutcome` variant, so an application that matches every outcome must handle it. On macOS and Linux a mixed document never uses two papers in one job: to do so, the application prints each size by itself.
- **Rejected:** a job for each size of paper on macOS and Linux: several entries in the queue, copies in the wrong order, and more than one file from the dialog's PDF button.

### D0064 — Pages give a copy of themselves to be drawn on a task's thread (Proposed, 2026-12-30)

- **Decision:** `Pages::for_task` gives a copy of the pages that can go to another thread, or `None`, the default. With a copy, Save as PDF and printing with `lp` count and draw the pages on their task's thread. Progress and Cancel then cover the drawing. With `None`, the pages are drawn on the UI thread before the task starts, as before.
- **Decision:** the copy is taken when saving starts, so the PDF shows the pages as they were then, whatever changes while it is drawn. The task's fonts are chosen for the same language as the UI thread's.
- **Why:** a long or detailed document stopped the window until every page was drawn, with no progress and no way to cancel.
- **Consequences:** `ViewPages` is still drawn on the UI thread, because a view is built from signals and shared parts that cannot leave it. So are pages for the system's print dialog.
- **Consequences:** the task's thread reads the system's fonts again, since each thread has its own.
- **Rejected:** requiring every `Pages` to be `Send`: views, and pages that read signals, could not be printed.
- **Rejected:** drawing a page at a time on the UI thread between frames: one detailed page would still stop the window, and pages drawn at different times could disagree.

## Built

- `crates/dovetail-print`, re-exported as `dovetail::print`:
  - `setup.rs`: `PageSetup`, `Paper`, `Orientation`, `Margins`, in points.
  - `page.rs`: `Page` and `PrintDocument`; `fitted_to` puts pages on a printer's paper, smaller where they must be.
  - `pages.rs`: the `Pages` trait, with a size for each page ([#109](https://github.com/obsidianreachltd/dovetail-ui/issues/109)), `DrawnPages`, `render`, `PrintDocument`, and `ViewPages` (lays out a view at the page width, breaks between lines, above pictures and empty boxes; `decorate` adds page numbers). A view is built in its own tree, with the light theme unless it brings one. A GPU canvas in it is left blank, with a warning in development.
  - `canvas.rs`: `PageCanvas`, recording `Command`s; icons as vectors.
  - `measure.rs`: `PageMeasure`, the screen's fonts measured in points.
  - `pdf.rs`: `write_pdf`, `write_pdf_to`, `write_pdf_with`. `subset.rs`: TrueType subsetting with an empty `cmap`.
  - `preview.rs`: `draw_page` on the CPU.
  - `printing.rs`: `Printing` (made with `use_state`) and `Printing::add_commands`: Print (Mod+P), Page Setup, Save as PDF, saving as a task with progress, which draws the pages too when `Pages::for_task` gives a copy of them ([#127](https://github.com/obsidianreachltd/dovetail-ui/issues/127), D0064). A file is replaced only by a whole one, with `write_whole`. `set_author` names the PDF's author.
  - `views.rs`: `PrintDialogs` (questions, progress, the `lp` dialog and page setup) and the `PrintPreview` control (zoom, one or two pages, keyboard; draws only pages in sight, at the largest monitor's scale; a role and a label per page).
  - `host.rs`: the `Printer` trait.
  - `testing.rs`: `TestPrinter` and `PdfReader` (cross-reference table, pages, text through `ToUnicode`, fonts, images, links, title, author).
- `dovetail-image`: `deflate` module, public `path` and `raster` modules, `Icon::outlines`.
- `dovetail-text`: `Font::table_bytes` and `Font::is_cff`.
- `crates/dovetail-desktop/src/platform/windows_printer.rs` (GDI; keeps printer and settings between dialogs; changes the paper between pages), `macos_printer.rs` (PDFKit, `NSPageLayout` through the shared `NSPrintInfo`), `macos_sheets.rs` (pages of different sizes, from a view), `linux_print.rs` (portal and `lp`), `linux_fd.rs` (fd passing).
- `crates/dovetail-desktop/src/dbus.rs`: the D-Bus client, shared with [M23](M23-notifications-and-tray.md).
- `dovetail_desktop::print_without_dialog`, for checks by hand, on Windows and, to a file, on macOS.
- `crates/dovetail-print/tests/print.rs` and `tests/pictures/` (a page of shapes); unit tests in `dovetail-print` and `dovetail-image`.
- `examples/printing`: a report with a table, styled text, a chart, an image and page numbers. Options `--self-test`, `--pictures DIR`, `--print-to` (with `--drawings`, pages on A4, A3 and A5), `--measure`. CI runs the self-test on all three systems.
- `prototypes/print`: `--print "Printer"`, `--lp`, `--pdfkit`; output in `target/print-prototype`.

## Left to do

- Check pages of different sizes by hand (D0056): on a Windows printer with A4 and A3, and with "Microsoft Print to PDF" (`--print-to "Microsoft Print to PDF" --output drawings.pdf --drawings`); through the macOS dialog, with its preview; through the Linux portal.

## Notes

- Measured on Windows, release build: 99 A4 pages laid out and drawn in 411 ms, written as PDF in 82 ms (269 KB). One A4 page previewed at 96 dpi in 18 ms. A busy page drawn on the CPU takes 4–6 ms at 96 dpi and 12 ms at 192 dpi.
- Fixed Huffman codes shrank page contents twelvefold and fonts by more than half, but made a 96 × 96 image larger. Hence storing when larger, and dynamic codes as a follow-up.
- GDI through "Microsoft Print to PDF": glyph indices give a PDF with text about a fifth of the size of outlines (97 KB against 455 KB).
- Windows has 524 TrueType font files, none forbidding embedding, and no CFF fonts.
- Unsure until checked further: the portal's page-setup keys, and GTK's name for Tabloid paper.
- Images larger than 8192 pixels print at their own size, though the GPU draws them from a smaller copy ([#33](https://github.com/obsidianreachltd/dovetail-ui/issues/33)). `Bitmap` keeps such an image's file, or its pixels when it has no file.

## Follow-up

- Count the CFF fonts on macOS and Linux; until then CFF text is drawn as outlines.
- Dynamic Huffman codes for images.
- Tagged PDF, for screen readers reading PDFs.
- Explicit page breaks in `ViewPages`, such as before a heading.
- Pass the window to the Linux portal as `parent_window`, so its dialog belongs to Dovetail's window.
- Draw pages for the system's print dialog on a task's thread too, where `Pages::for_task` gives a copy.
