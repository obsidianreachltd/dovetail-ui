# M17 — Icons and images

| Field | Value |
|---|---|
| ID | M17 |
| Status | In progress |
| Depends on | M14 |
| Last updated | 2026-12-09 |

## Summary

Show pictures and icons: raster images (PNG, JPEG, GIF, APNG) from files and memory, and icons drawn from SVG outlines in the theme's colours, sharp at every display scale. Toolbars, menus, trees and tabs look bare without icons, and applications need logos, previews and thumbnails.

## Scope

- **In:** an `Image` control (still and animated) and our own PNG, APNG, JPEG and GIF decoders.
- **In:** SVG-subset icons in the text or theme colour, multicolour icons, and Dovetail's own icon set.
- **In:** icons in controls and on commands, the macOS menu bar included.
- **In:** images on the GPU; labels or decoration for accessibility; an example.
- **Out:** a full SVG renderer, editing images, icon fonts and system icon sets.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A PNG and a JPEG show at their size, fitted and filled, sharp at 100%, 150% and 200%. | Met | `dovetail-render/tests/images.rs` (GPU, ignored by default) |
| 2 | An icon follows the text colour and theme, in light and dark, and is sharp at every scale. | Met | `images.rs`; `examples/images --self-test` |
| 3 | Buttons, menu items, toolbar buttons, tabs and tree rows show a command's icon. | Met | controls and commands tests; self-test |
| 4 | Loading a large image does not stop the window from drawing. | Met | self-test: 4096 × 4096 image, no frame over 20 ms in release |
| 5 | Every image and icon has a label or is decoration, checked on the AccessKit tree. | Met | AccessKit tree test in `dovetail-desktop` |
| 6 | The example's self-test checks images and icons in each theme. | Met | `examples/images --self-test` (17 steps) |
| 7 | Animated GIF and APNG play at their delays and loop counts, and stop when paused. | Met | animation tests in `dovetail-image` and `dovetail-controls` |
| 8 | A multicolour icon keeps its colours, with `currentColor` parts in the text colour, in light and dark. | Met | `dovetail-image` icon tests; `images.rs` |

## Decisions

### D0024 — Images, icons and animation: our own decoders, SVG outlines in their colours, a texture for each image (Accepted, 2026-11-24)

- **Decision:** `dovetail-image` reads PNG, JPEG and GIF itself, with no dependency beyond `dovetail-core`.
  - **PNG:** every colour type and bit depth, palettes, `tRNS`, interlacing, its own inflate (zlib, Adler-32). **APNG:** `acTL`, `fcTL`, `fdAT`, delays, loop count, blend and dispose.
  - **JPEG:** baseline, extended and progressive Huffman; restarts; any chroma subsampling (blended between samples, as libjpeg does); greyscale, RGB, Adobe CMYK and YCCK; EXIF orientation; files cut short. Not read: arithmetic coding, 12-bit samples.
  - **GIF:** 87a and 89a, global and local palettes, transparency, interlacing, every disposal method, delays, loop count.
- **Decision:** an animation is a list of whole frames, each a decoded image with its delay, plus a play count. Frames are completed when decoded, off the UI thread. A delay under 20 ms counts as 100 ms, as in browsers.
- **Decision:** icons are a small SVG subset.
  - Elements: `svg` with `viewBox`, `g`, `path` (every command, arcs included), `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`.
  - Painting: fills with either rule; strokes with butt, round or square caps and miter, round or bevel joins; opacity; `transform`; the `style` attribute.
  - Colour: an icon whose painted parts all share one colour is drawn in the text's (or given) colour, whatever that colour is. Two or more colours are kept; `currentColor` and unpainted parts take the text colour. Colours: `#rgb` to `#rrggbbaa`, `rgb()`, `rgba()`, basic CSS names.
  - Not read: gradients, text, filters, masks, `use`, CSS beyond `style`.
- **Decision:** each image and each animation frame has its own texture with mipmaps. Smaller copies are made at decode, off the UI thread. Large images upload over several frames. Textures are released when dropped, or least recently drawn first past a budget.
- **Decision:** one-colour icons are drawn at the size shown, per display scale, into the glyph atlas. Multicolour and large icons are drawn once at that size as images.
- **Decision:** pixels are premultiplied in linear light, stored as sRGB, so filtering and blending are right at transparent edges.
- **Decision:** `Image`s showing the same file or bytes share one decoding, kept only while one still shows it.
- **Decision:** the macOS menu bar shows command icons, drawn at twice their size. A one-colour icon is a template image, so the system colours it.
- **Consequences:** decoding bugs are ours; the decoders are tested against PngSuite, other encoders' files and files from the tests' own encoders.
- **Consequences:** icons are ordinary `.svg` files from design tools, if they keep to the subset. Black icon sets follow the theme because they have one colour.
- **Consequences:** animations hold every frame in memory; very large ones are refused, as very large images are.
- **Consequences:** each text colour a multicolour icon appears in is another texture. Mipmaps add a third to an image's memory.
- **Consequences:** a picture is a leaf in the view tree, as text is; an icon is as tall as the text round it would make it unless given a size.
- **Rejected:** the `png`, `zune-jpeg` and `gif` crates: dependencies outside [D0002](M00-workspace-foundation.md).
- **Rejected:** icon outlines as Rust path data with fills only: stroked icons would need redrawing, and other tools' files could not be used.
- **Rejected:** every icon in one colour (the replaced first decision): a red badge on a grey shape could not be shown.
- **Rejected:** decoding animation frames as shown: work on the UI thread, or a task per frame.
- **Rejected:** one shared colour atlas for images: more code, and worse shrinking without mipmaps.
- **Rejected:** baseline JPEG only: many web photos are progressive.

## Built

- `crates/dovetail-image/src/`: `inflate.rs`, `deflate.rs`, `png.rs` (`encode_apng`, `ApngFrame`), `jpeg.rs`, `gif.rs` (`encode_gif`, `GifFrame`), `animation.rs` (`Animation`, `Frame`, `WeakAnimation`), `bitmap.rs` (`Bitmap`, `MAX_TEXTURE`), `lib.rs` (`decode_rgba`, `encode_png`, `decode_jpeg_nearest`, `Bitmap::picture_at`).
- `Bitmap` keeps every smaller copy and is made smaller when over 8192 pixels.
- `xml.rs`, `svg.rs` (`SvgError`), `path.rs` (paths flattened, arcs included; strokes made into pieces wound one way), `raster.rs` (counts windings, either fill rule, exact across, 16 samples down each pixel).
- `icon.rs`: `Icon` (`is_multicolour`, `render_rgba`), `IconOutline`, `Coverage`. `icons.rs`: Dovetail's set on a 24-pixel grid, listed in `icons::ALL`.
- `crates/dovetail-image/examples/icon_sheet.rs`: shows the icon set.
- `crates/dovetail-core/src/picture.rs`: `Picture` (`View::Picture`), label or decoration, natural size, `size`, density, `Fit` (contain, cover, stretch, none), colour, `Fit::fit` placement.
- `crates/dovetail-core/src/menu.rs`: `MenuIcon` on `MenuItemSpec::Command` (32 pixels for 16 points).
- Layout `Content::Picture`, with inherited text colour and font size. Default icon height is 8/7 of the font size (16 pixels beside 14-pixel text).
- `crates/dovetail-render/src/paint.rs`: image pipeline with premultiplied blending and a mipmapped smooth sampler; uploads at most 16 MB a paint; textures released when dropped, after 2,000 paints undrawn, or past the budget (256 MB, `set_image_budget`); icons up to 256 pixels in the glyph atlas, larger as images.
- Desktop: labelled pictures become AccessKit image nodes and name an icon-only button; decoration is skipped; the window repaints until uploads finish; `Context::ui_pixels` reads a window's pixels for self-tests. macOS makes `MenuIcon` an `NSImage`.
- `crates/dovetail-controls/src/media.rs`: `Image` (file or bytes via a task, placeholder, error icon and description on failure, `playing`, `ImageSource::Animation`), `Icon`, `IconButton`, `image_decodes` (count, for tests). Cache keyed by file length and change time, or bytes.
- Icons in `Button`, `Tabs`, `Dialog`; arrow and check icons in `CheckBox`, `Select`, `Collapsible`, `NumberField`, `DataTree`, `DataTable`.
- `Commands::with_icon`, shown by `CommandButton` (`icon_only` for toolbars), `MenuBar`, `ContextMenu`, `CommandSearch`.
- `examples/images`: PNG and JPEG at size, fitted and filled; a 4096 × 4096 image made and loaded while drawing; icons in menus, toolbar, button, tabs, tree and dialog; light and dark. `--self-test` of 17 steps.
- Tests: `crates/dovetail-image/tests/decode.rs` with `tests/pngsuite` (15 basic PngSuite images, licence in `NOTICE`) and `tests/fixtures` (Windows-encoder files made by `make.ps1`); unit tests in each module; `crates/dovetail-render/tests/images.rs` (8 GPU tests: `cargo test -p dovetail-render --test images -- --ignored`); AccessKit test in `dovetail-desktop`; menu icon model tests against a stand-in menu bar.

## Left to do

- [ ] Windows: check by hand that images and icons in `examples/images` look right in light and dark. Done on Linux and macOS.

## Notes

- Optional test data: copy Go's `src/image/testdata/*` and `src/image/png/testdata/*.png` into `tools/images/go/`, and `src/image/png/testdata/pngsuite/*` into `tools/images/pngsuite/` (git-ignored). Without them those tests are skipped.
- Tolerances: Windows' JPEG within 1.5 in 255 on average; Go's JPEGs within 0.42 (CMYK 0.24, greyscale 0.80) using `decode_jpeg_nearest`, because Go takes the nearest chroma sample. Go's GIFs: grey within 0.45, colour within 3.2; interlaced equals plain. Progressive files decode exactly as their baseline twins.
- Robustness: 24,000 randomly damaged images and 6,000 damaged animations decode with no panic. JPEG coefficients are kept in 16 bits, as libjpeg does, and Huffman tables are checked before filling. Every sequential scan reads its table, since a scan header may ask for a refining pass.
- Icons cannot use the glyph rasteriser: it adds areas, so overlapping stroke pieces would be too dark. Icons count windings instead. Glyph outlines do not overlap, so text keeps the exact rasteriser.
- The 4096 × 4096 image (64 MB, 85 MB with smaller copies) is made, decoded and shown in 1.2 s release over 59 frames, no frame over 20 ms; 9.2 s and 129 ms frames in debug.
- An icon beside text in a button is decoration by default; an icon-only button's icon carries the label that names the button.
- `Image` pauses when `playing` is false, and stops on its first frame when the system asks for less motion unless `always_play` is set ([M18](M18-system-settings-and-motion.md)).

## Follow-up

- Play very long animations without decoding every frame first.
