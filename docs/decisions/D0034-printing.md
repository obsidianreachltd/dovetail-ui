# D0034 — Printing: a page list in points, our own PDF writer, GDI on Windows, PDFKit on macOS and the portal on Linux

| Field | Value |
|---|---|
| ID | D0034 |
| Status | Accepted |
| Date | 2026-11-30 |

## Context

M24 lets applications print and save as PDF ([M24 plan](../milestones/plans/M24-printing.md), step 1). The painter draws only to the screen, through the GPU, but a printer and a PDF need the page as vectors.

The plan left six questions open:

- whether text on a Windows printer is drawn as glyph indices or as outlines;
- how CFF fonts go into a PDF;
- what Linux does without a printing portal;
- whether the preview is drawn on the CPU or the GPU;
- how PDF streams are compressed;
- whether views need a measure that matches the printer.

The prototype in `prototypes/print` answered each of them on Windows. Its [report](../architecture/print-prototype.md) has the results.

## Decision

### A page is a list of commands in points

- A new package, `dovetail-print`, holds printing.
- A page is a list of drawing commands, in points from the top-left corner with y down, as Dovetail's layout uses. The commands are:
  - filled and stroked paths, with transforms and clipping;
  - runs of shaped glyphs, each glyph keeping the text it shows;
  - images;
  - links.
- The same list is written to PDF, drawn on a Windows printer, and drawn in the preview, so the three cannot disagree.
- A page holds no `Rc`, so a document can be written to PDF on a task's thread.
- Text is shaped by `dovetail-text` at its size in points, with the fonts' own metrics. Dovetail does not hint, so text measured in points is the same at any resolution (within 0.003 points at 600 dpi). Views are laid out once, in points, with no measure of the printer's own.

### PDF: our own writer

- PDF 1.7, with a cross-reference table.
- Each TrueType font becomes a `Type0` font with a `CIDFontType2` descendant and `Identity-H`.
- Its subset holds only the glyphs used, numbered again from 1, with glyph 0 kept. The PDF's glyph codes are the new numbers, so a subset is a few kilobytes instead of tens.
- A `ToUnicode` map gives each glyph's text, so text can be selected and searched.
- These fonts are drawn as outlines instead:
  - fonts whose `OS/2` table forbids embedding;
  - CFF fonts, until macOS and Linux are counted. Windows has none.
- Synthetic italic is a slanted text matrix. Synthetic bold is text that is filled and stroked.
- Images are RGB with their alpha as a soft mask. JPEGs are kept as they are, with `DCTDecode`.

### Deflate: our own

- A compressor in `dovetail-image`, beside its inflate. It uses one block of the fixed Huffman codes, with matches found through a hash of each three bytes.
- A stream is stored instead when compressing would make it larger.
- Dynamic codes are a follow-up for images.

### Windows: GDI, with text as glyph indices

- `PrintDlgExW` gives the print dialog and the printer's device context, and `PageSetupDlgW` gives page setup.
- Each page is drawn with GDI in points, through a world transform. Paths, clipping and transforms map to GDI's paths, `SelectClipPath` and `SetWorldTransform`. Images go through `StretchDIBits`, on white.
- Text is drawn with `ExtTextOutW` and glyph indices, in a font made by name. The font GDI chooses is compared with Dovetail's by its `head` table.
- When the font differs, Dovetail's own font is loaded for the process with `AddFontMemResourceEx`, and compared again. When it still differs, or the text is synthetic bold or italic, the glyphs are drawn as outlines.

### macOS: our PDF through PDFKit

- The pages are written to PDF in memory, opened as a `PDFDocument`, and printed with its print operation. This gives the system's dialog, its preview and its PDF button.
- Page setup is `NSPageLayout`.

### Linux: the printing portal, and `lp` where there is none

- **The portal:** `org.freedesktop.portal.Print`, through a small D-Bus client of Dovetail's own. M23's step 3 needs the same client.
  - `PreparePrint` shows the system's dialog and page setup.
  - `Print` takes the PDF as a file descriptor. That needs `sendmsg` with `SCM_RIGHTS`, in `dovetail-desktop`'s platform code ([D0013](D0013-scoped-unsafe-for-platform-code.md)).
- **Without a portal:** `dovetail-print` shows a small dialog of its own. It lists the printers from `lpstat` and asks for copies, paper and orientation, then prints the PDF with `lp`.

### The host

- `dovetail-print` defines a `Printer` host, installed for each thread, as file dialogs are.
  - It shows page setup, and prints a job.
  - It returns false when it cannot, so the caller falls back: to the `lp` dialog on Linux, or to saving as PDF.
- `dovetail-desktop` depends on `dovetail-print` and installs the system's printer.
- Tests install `TestPrinter`, which records the pages printed.

### The preview is drawn on the CPU

- Each page is drawn into a bitmap with `dovetail-image`'s rasteriser and `dovetail-text`'s glyph rasteriser, at the screen's scale.
- The bitmap is kept until the page or the zoom changes.
- A busy A4 page takes 4 to 12 ms, and it is the same drawing as the PDF.

## Consequences

- Printing has one model, so a test that reads the PDF also checks what the printer and the preview are given.
- `dovetail-desktop` links `dovetail-print`, and through it the controls the `lp` dialog and the preview use. The facade links them all already.
- A font Dovetail cannot embed or GDI cannot load prints as outlines: correct on paper, but not selectable in a PDF printer's output.
- What a GPU canvas draws cannot be printed. Applications draw their pages again with `PageCanvas`, which their canvas can share.
- Only the subset's numbering is ours. A PDF reader that shows a glyph's number shows the new one, which is allowed.
- Images compress poorly until dynamic codes are added.

## Alternatives considered

- **Glyph outlines on Windows:** these always match, but text is lost in a PDF printer's output, and the files are five times larger.
- **Keeping glyph numbers in the subset:** simpler, but every glyph of the font costs a `loca` and an `hmtx` entry. The Segoe UI subset was 25 KB compressed.
- **Subsetting CFF:** this is harder, and Windows has no CFF fonts. It waits for a count on macOS and Linux.
- **Teaching the GPU painter paths for the preview:** this means more code, a second drawing of the same page, and nothing gained at 4 to 12 ms a page.
- **Only saving as PDF on Linux without a portal:** this leaves desktops without the portal unable to print at all.
- **A PDF or compression library:** not allowed by [D0002](D0002-build-own-stack.md), and the writer is small.
