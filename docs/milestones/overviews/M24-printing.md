# M24 — Printing

| Field | Value |
|---|---|
| ID | M24 |
| Status | Done |
| Depends on | M11, M13, M15, M17 |
| Plan | [M24 plan](../plans/M24-printing.md) |
| Report | [M24 report](../reports/M24-printing.md) |

## Summary

Let applications print and save as PDF: pages laid out and drawn by the application, the system's print dialog, and a preview.

## Why it matters

- **What applications need:** document applications print. A PCB tool prints drawings and assembly sheets, and saves them as PDF to send.
- **What exists:** the painter draws to the screen only, through the GPU. A GPU canvas ([M09](M09-custom-gpu-canvas.md)) draws with wgpu directly. Printers and PDF files need sharp vector output, not pictures of the screen.
- **The first release:** since 2026-11-30, [R01](R01-first-release.md) includes it. The validation editor prints its board and saves it as PDF.
- **It needs a second way of drawing:** a page is drawn with shapes, text and images as vectors, and the same drawing is shown in the preview, written to PDF and sent to the printer.

## What it includes

- **Pages:** the application says how many pages there are and draws each one, with the page size, margins and orientation.
- **Drawing pages** with paths, rectangles, text and images, as vectors: text stays text, and shapes stay sharp at the printer's resolution.
- **Views on pages:** a view made with `ui!`, such as a table or a rich text document, laid out at the page's size and drawn on a page, so an application does not draw it twice.
- **PDF output** written by Dovetail, with fonts embedded, so text can be selected and searched.
- **The system's print dialog** and page setup, on each system.
- **A print preview** control.
- **An example** that prints a few pages, with a `--self-test` that saves them as PDF and checks the file.

## What it leaves out

- Reading or editing PDF files.
- Printing the screen as it is, without the application laying out pages.
- Printing what a GPU canvas draws: an application draws its pages again with the page drawing, which its canvas can share.
- Printer-specific features beyond what the system's dialog offers.

## Done when

1. An application's pages save as a PDF that opens in common readers, with text that can be selected and searched.
2. Printing through the system's dialog prints the same pages on Windows, Linux and macOS.
3. Text and shapes are drawn as vectors, sharp at the printer's resolution.
4. A view made with `ui!` prints as it is laid out on the page.
5. The print preview shows the pages as they will print.
6. The example's self-test saves a PDF and checks its pages, text and fonts.
