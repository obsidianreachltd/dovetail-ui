# M24 report — Printing

| Field | Value |
|---|---|
| ID | M24 |
| Finished on | 2026-11-30 |
| Commit or tag | Not yet committed |
| Plan | [M24 plan](../plans/M24-printing.md) |

## Summary

Applications can now print and save as PDF. An application's pages are drawn as vectors, from its own drawing or from a view made with `ui!`. The same pages are written to a PDF with its fonts embedded, printed through each system's dialog, and shown in a print preview.

All six criteria are met. The tests and the example's self-test passed on Windows, and the checks by hand passed on Windows, Linux and macOS.

## What was delivered

- **[D0034](../../decisions/D0034-printing.md):** a page list in points, our own PDF writer, GDI on Windows, PDFKit on macOS, and the portal on Linux.
- **`dovetail-print`, a new package:**
  - **Pages:**
    - `PageSetup`, `Paper`, `Orientation` and `Margins`;
    - the `Pages` trait, with `DrawnPages`, and `render`;
    - `PageCanvas`, which records each page as `Command`s: paths, rectangles, shaped text, images, icons as vectors, links, transforms and clips;
    - `ViewPages`, which lays out a view on pages and breaks it between lines.
  - **Output:**
    - `write_pdf`: font subsets numbered again, `ToUnicode` maps, images with soft masks, JPEGs kept as they are, links, and the title;
    - `draw_page`: the preview, drawn on the CPU.
  - **Using it:**
    - `Printing`, with Print (Mod+P), Page Setup and Save as PDF;
    - `PrintDialogs`, with Dovetail's own print dialog, using `lp`, and its own page setup;
    - the `PrintPreview` control;
    - the `Printer` host.
  - **For tests:** `testing::TestPrinter` and `testing::PdfReader`.
- **`dovetail-image`:**
  - a `deflate` module;
  - public `path` and `raster` modules;
  - `Icon::outlines`.
- **`dovetail-text`:** `Font::table_bytes` and `Font::is_cff`.
- **`dovetail-desktop`:**
  - the system's printer: `windows_printer.rs` (GDI), `macos_printer.rs` (PDFKit and `NSPageLayout`) and `linux_print.rs` (the printing portal);
  - a D-Bus client of our own (`dbus.rs`), with fd passing (`linux_fd.rs`);
  - `print_without_dialog`.
- **The facade:** re-exports the package as `dovetail::print`.
- **`examples/printing`:**
  - a report with a chart, shown in the preview;
  - `--self-test`, `--pictures`, `--print-to` and `--measure`.
  - CI runs its self-test on all three systems.

## Results

| # | Criterion | Result | Evidence |
|---|---|---|---|
| 1 | Pages save as a PDF that opens in common readers, with text that can be selected and searched | Met | `tests/print.rs` and the example's self-test read the PDF back. Opened in readers by hand on Windows, Linux and macOS, Arabic included. |
| 2 | Printing through the system's dialog prints the same pages on all three systems | Met | Checked by hand: GDI on Windows, PDFKit on macOS, and the portal and `lp` on Linux. |
| 3 | Text and shapes are vectors, sharp at the printer's resolution | Met | The PDF holds text and paths. Printing to "Microsoft Print to PDF" through GDI kept the text (36 text operators, two embedded fonts). Checked on paper by hand. |
| 4 | A view made with `ui!` prints as it is laid out | Met | `a_tall_view_is_split_between_lines`; the example's report pages, compared by eye with the window. |
| 5 | The print preview shows the pages as they will print | Met | `the_preview_draws_a_page_as_its_saved_picture`; the example's self-test finds each page by its label. |
| 6 | The example's self-test saves a PDF and checks its pages, text and fonts | Met | `cargo run -p example-printing -- --self-test`: 12 checks pass. |

## Changes from the plan

- **Linux page setup:** Page Setup on Linux shows Dovetail's own dialog. The portal's `PreparePrint` shows the whole print dialog, whose button says Print, so it is used for Print only.
- **The D-Bus client:** M23's step 3 was partly done here. The client is blocking, with no thread of its own, which M23 still needs.
- **Extra options:** the example gained `--pictures` and `--print-to`, for the checks by hand.
- **`ViewPages` breaks:** it also breaks above pictures and empty boxes. It can draw more on each page with `decorate`, such as page numbers.
- **No new bugs.**

## Known issues

None.

## Measurements

| What | Platform | Result |
|---|---|---|
| A report of 99 A4 pages, laid out and drawn | Windows, release | 411 ms |
| The same, written as PDF | Windows, release | 82 ms; 268,845 bytes |
| One A4 page previewed at 96 dpi (794 × 1123) | Windows, release | 18 ms |
| The example's two pages printed through GDI to "Microsoft Print to PDF" | Windows, debug | 188,640 bytes, with text |

## Follow-up

- Count the CFF fonts on macOS and Linux. Until then, CFF text is drawn as outlines (D0034).
- Dynamic Huffman codes for images, which fixed codes make larger.
- Tagged PDF, for screen readers reading PDFs.
- Explicit page breaks in `ViewPages`, such as before a heading.
- Pass the window to the Linux portal as `parent_window`, so its dialog belongs to Dovetail's window.
- M23: a D-Bus thread and signals handed to the UI thread, built on `dbus.rs`.
