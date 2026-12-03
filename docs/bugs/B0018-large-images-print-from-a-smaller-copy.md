# B0018 — Large images print from a smaller copy

| Field | Value |
|---|---|
| ID | B0018 |
| Status | Open |
| Severity | Low |
| Milestone | M24 |
| Found on | 2026-12-02 |
| Platform | All |

## Summary

An image wider or taller than `MAX_TEXTURE` (8192 pixels) prints at a lower resolution than the file has. `PrintImage::from_bitmap` reads the bitmap's pixels with `Bitmap::to_rgba`, which gives the first level the GPU uses, and that level is already halved to fit a texture.

## Steps to reproduce

1. Make a `Bitmap` from a 10000 by 10000 image.
2. Make a `PrintImage` from it with `PrintImage::from_bitmap`, and print it or save it as PDF.

## Expected

The PDF holds the image at 10000 by 10000 pixels.

## Actual

The PDF holds it at 5000 by 5000 pixels.

## Notes

- `Bitmap::to_rgba` (`crates/dovetail-image/src/bitmap.rs`) says it is for tests, but `PrintImage::from_bitmap` (`crates/dovetail-print/src/page.rs`) uses it.
- The first level is also premultiplied, so `to_rgba` gives back colours that lost some precision where the image is nearly transparent.
- Found in the review against the Rust API Guidelines.
- A fix could keep the original pixels in the bitmap when it is too large for a texture, or let printing decode the image again from its file.

## Fix

Empty until fixed.
