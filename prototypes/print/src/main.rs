//! M24 prototype: printing and saving as PDF (D0034).
//!
//! It builds a busy two-page document, in points with y down: wrapped
//! text, a line of Arabic, a table, shapes and an image with alpha. Then:
//!
//! - writes it as PDF with Dovetail's own writer, three times: streams not
//!   compressed, in stored deflate blocks, and with fixed Huffman codes;
//!   checks each file's cross-reference table and that each compressed
//!   stream inflates to what went in;
//! - on Windows, prints it with GDI to "Microsoft Print to PDF" twice,
//!   with text as glyph indices (`ExtTextOutW`) and as outlines, into
//!   files, so no dialog asks where;
//! - draws each page for a preview on the CPU at 96 and 192 pixels an
//!   inch, timed, and saves them as PNG;
//! - checks that text measured in points lays out the same at a printer's
//!   resolution;
//! - counts the system's font files with TrueType and with CFF outlines.
//!
//! Everything goes in `target/print-prototype`. `--print NAME` prints on a
//! named printer, by hand; `--lp` prints the PDF with `lp` on Linux and
//! macOS; `--pdfkit` shows macOS's print dialog.
//!
//! Throw-away code. Its `unsafe` lives in `dovetail-desktop`'s platform
//! modules (D0013), behind `dovetail_desktop::prototype_print`.

mod deflate;
mod page;
mod pdf;
mod preview;
mod sfnt;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Instant;

use dovetail_desktop::prototype_print::{self as print, PageItem};
use dovetail_text::Fonts;

use page::{Document, FontFile, Item, Page, circle, line, rect};

/// A font file every system has, for the prototype.
fn font_file() -> Option<PathBuf> {
  let candidates: &[&str] = if cfg!(windows) {
    &[
      r"C:\Windows\Fonts\segoeui.ttf",
      r"C:\Windows\Fonts\arial.ttf",
    ]
  } else if cfg!(target_os = "macos") {
    &[
      "/System/Library/Fonts/Supplemental/Arial.ttf",
      "/Library/Fonts/Arial.ttf",
    ]
  } else {
    &[
      "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
      "/usr/share/fonts/TTF/DejaVuSans.ttf",
      "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    ]
  };
  candidates
    .iter()
    .map(PathBuf::from)
    .find(|p| p.exists())
}

const BODY: &str = "Printing lays out pages at the paper's size, and draws each one with \
the same shapes, text and images as the screen. Text stays text, so it can be selected \
and searched in the PDF, and shapes stay sharp at the printer's resolution. This page \
is busy on purpose: a preview must draw it quickly, and a PDF must stay small.";

const ARABIC: &str = "\u{0628}\u{0650}\u{0633}\u{0652}\u{0645}\u{0650} \u{0627}\u{0644}\u{0644}\u{0651}\u{064e}\u{0647}\u{0650} \u{0633}\u{0644}\u{0627}\u{0645}";

/// Breaks `text` into lines no wider than `width` points, at spaces.
fn wrap(
  fonts: &Fonts,
  text: &str,
  size: f32,
  width: f32,
) -> Vec<String> {
  let mut lines = Vec::new();
  let mut current = String::new();
  for word in text.split(' ') {
    let tried = if current.is_empty() {
      word.to_owned()
    } else {
      format!("{current} {word}")
    };
    if fonts.shape(&tried, size).width > width && !current.is_empty() {
      lines.push(std::mem::replace(&mut current, word.to_owned()));
    } else {
      current = tried;
    }
  }
  if !current.is_empty() {
    lines.push(current);
  }
  lines
}

fn build(font_path: &Path) -> Result<Document, String> {
  let bytes = std::fs::read(font_path)
    .map_err(|e| format!("{}: {e}", font_path.display()))?;
  let fonts = Fonts::from_files([(font_path.to_owned(), 0)]);
  let family = fonts
    .font(0)
    .map(|f| f.family().to_owned())
    .ok_or("the font cannot be read")?;
  let mut doc = Document {
    size: (595.0, 842.0),
    fonts: vec![FontFile { bytes, family, fonts }],
    pages: Vec::new(),
  };
  let ink = [0x1e, 0x1e, 0x2e];
  let accent = [0x1e, 0x66, 0xf5];

  // Page 1: a title, wrapped paragraphs, and Arabic.
  let mut items =
    vec![doc.text(0, "Printing prototype", 22.0, (56.0, 80.0), accent)];
  let mut y = 116.0;
  for paragraph in 0..7 {
    for l in wrap(
      &doc.fonts[0].fonts,
      &format!("{} {BODY}", paragraph + 1),
      10.5,
      483.0,
    ) {
      items.push(doc.text(0, &l, 10.5, (56.0, y), ink));
      y += 14.0;
    }
    y += 8.0;
  }
  items.push(doc.text(0, ARABIC, 16.0, (56.0, y + 10.0), ink));
  items.push(Item::Stroke {
    path: line((56.0, 790.0), (539.0, 790.0)),
    width: 0.5,
    rgb: ink,
  });
  items.push(doc.text(0, "Page 1 of 2", 9.0, (56.0, 806.0), ink));
  doc.pages.push(Page { items });

  // Page 2: a table, shapes and an image.
  let mut items = vec![doc.text(0, "Parts list", 18.0, (56.0, 80.0), accent)];
  let (left, top, row, cols) = (56.0, 100.0, 22.0, [40.0, 160.0, 180.0, 103.0]);
  let headings = ["Ref", "Part", "Value", "Count"];
  for r in 0..=16 {
    let ty = top + row * r as f32;
    if r % 2 == 1 {
      items.push(Item::Fill {
        path: rect(left, ty, 483.0, row),
        rgb: [0xee, 0xf1, 0xf8],
      });
    }
    let mut x = left;
    for (c, w) in cols.iter().enumerate() {
      let cell = if r == 0 {
        headings[c].to_owned()
      } else {
        [
          format!("R{r}"),
          format!("Resistor, 0603, {}%", r % 3 + 1),
          format!("{} kΩ", r * 47 % 100),
          format!("{}", r % 4 + 1),
        ][c]
          .clone()
      };
      items.push(doc.text(0, &cell, 10.0, (x + 6.0, ty + 15.0), ink));
      x += w;
    }
  }
  for r in 0..=17 {
    let ty = top + row * r as f32;
    items.push(Item::Stroke {
      path: line((left, ty), (left + 483.0, ty)),
      width: 0.5,
      rgb: ink,
    });
  }
  let mut x = left;
  for w in cols.iter().chain([&0.0]) {
    items.push(Item::Stroke {
      path: line((x, top), (x, top + row * 17.0)),
      width: 0.5,
      rgb: ink,
    });
    x += w;
  }
  for i in 0..12 {
    let cx = 80.0 + i as f32 * 40.0;
    items.push(Item::Fill {
      path: circle(cx, 520.0, 14.0),
      rgb: [
        (i * 20) as u8,
        0x66,
        0xf5 - (i * 10) as u8,
      ],
    });
  }
  let image: Vec<u8> = (0..96u32 * 96)
    .flat_map(|i| {
      let (x, y) = (i % 96, i / 96);
      [
        (x * 255 / 95) as u8,
        (y * 255 / 95) as u8,
        0xa0,
        if (x / 12 + y / 12) % 2 == 0 { 255 } else { 128 },
      ]
    })
    .collect();
  items.push(Item::Image {
    rect: (56.0, 560.0, 144.0, 144.0),
    width: 96,
    height: 96,
    rgba: Rc::new(image),
  });
  items.push(Item::Stroke {
    path: line((56.0, 790.0), (539.0, 790.0)),
    width: 0.5,
    rgb: ink,
  });
  items.push(doc.text(0, "Page 2 of 2", 9.0, (56.0, 806.0), ink));
  doc.pages.push(Page { items });
  Ok(doc)
}

/// The pages for GDI, with text as glyph indices or as outlines. Images
/// are left out.
fn for_gdi(
  doc: &Document,
  outlines: bool,
) -> Vec<Vec<PageItem>> {
  doc
    .pages
    .iter()
    .map(|page| {
      let mut items = Vec::new();
      for item in &page.items {
        match item {
          Item::Fill { path, rgb } => {
            items.push(PageItem::Fill { path: path.clone(), rgb: *rgb })
          },
          Item::Stroke { path, width, rgb } => {
            items.push(PageItem::Stroke {
              path: path.clone(),
              width: *width,
              rgb: *rgb,
            });
          },
          Item::Text(run) if outlines => {
            let path = run
              .glyphs
              .iter()
              .flat_map(|g| doc.glyph_path(run, g))
              .collect();
            items.push(PageItem::Fill { path, rgb: run.rgb });
          },
          Item::Text(run) => items.push(PageItem::Glyphs {
            face: doc.fonts[run.font].family.clone(),
            size: run.size,
            origin: run.origin,
            glyphs: run.glyphs.iter().map(|g| (g.id, g.x)).collect(),
            rgb: run.rgb,
          }),
          Item::Image { .. } => {},
        }
      }
      items
    })
    .collect()
}

/// The folders the system keeps fonts in.
fn font_folders() -> Vec<PathBuf> {
  if cfg!(windows) {
    let mut v = vec![PathBuf::from(r"C:\Windows\Fonts")];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
      v.push(PathBuf::from(local).join(r"Microsoft\Windows\Fonts"));
    }
    v
  } else if cfg!(target_os = "macos") {
    vec![
      "/System/Library/Fonts".into(),
      "/Library/Fonts".into(),
    ]
  } else {
    vec![
      "/usr/share/fonts".into(),
      "/usr/local/share/fonts".into(),
    ]
  }
}

/// Counts font files by kind, and TrueType ones that may not be embedded.
fn count_fonts() -> String {
  let mut counts = [0usize; 4];
  let mut restricted = 0;
  let mut todo = font_folders();
  while let Some(dir) = todo.pop() {
    let Ok(entries) = std::fs::read_dir(&dir) else {
      continue;
    };
    for e in entries.flatten() {
      let path = e.path();
      if path.is_dir() {
        todo.push(path);
        continue;
      }
      let Ok(bytes) = std::fs::read(&path) else {
        continue;
      };
      let k = sfnt::kind(&bytes);
      counts[k as usize] += 1;
      if k == sfnt::Kind::TrueType
        && sfnt::Sfnt::new(&bytes).is_some_and(|s| !s.embeddable())
      {
        restricted += 1;
      }
    }
  }
  format!(
    "{} TrueType ({restricted} not to be embedded), {} CFF, {} collections, {} other files",
    counts[0], counts[1], counts[2], counts[3]
  )
}

fn log(
  start: Instant,
  text: &str,
) {
  eprintln!("{:>8.3} {text}", start.elapsed().as_secs_f64());
}

fn main() -> ExitCode {
  let start = Instant::now();
  let args: Vec<String> = std::env::args().skip(1).collect();
  let mut failures: Vec<String> = Vec::new();
  let Some(font_path) = font_file() else {
    eprintln!("no font file to use");
    return ExitCode::FAILURE;
  };
  let doc = match build(&font_path) {
    Ok(d) => d,
    Err(e) => {
      eprintln!("could not build the document: {e}");
      return ExitCode::FAILURE;
    },
  };
  let out = PathBuf::from("target/print-prototype");
  if let Err(e) = std::fs::create_dir_all(&out) {
    eprintln!("could not make {}: {e}", out.display());
    return ExitCode::FAILURE;
  }
  log(
    start,
    &format!("the document is built, with {}", font_path.display()),
  );

  // Our own PDF, three ways.
  let mut chosen = Vec::new();
  for (compression, name) in [
    (pdf::Compression::None, "dovetail-plain.pdf"),
    (pdf::Compression::Stored, "dovetail-stored.pdf"),
    (pdf::Compression::Fixed, "dovetail.pdf"),
  ] {
    let t = Instant::now();
    let written = pdf::write(&doc, "Printing prototype", compression);
    let took = t.elapsed();
    match pdf::check_xref(&written.bytes) {
      Ok(n) => log(
        start,
        &format!(
          "{name}: {} bytes, {n} objects, written in {took:?}",
          written.bytes.len()
        ),
      ),
      Err(e) => failures.push(format!("{name}: {e}")),
    }
    if !written.outlined_fonts.is_empty() {
      log(
        start,
        &format!("fonts drawn as outlines: {:?}", written.outlined_fonts),
      );
    }
    if compression == pdf::Compression::Fixed {
      for (stream, raw, compressed) in &written.streams {
        log(
          start,
          &format!("  {stream}: {raw} bytes, {compressed} compressed"),
        );
      }
      // Each compressed stream inflates to what went in.
      let text = &written.bytes;
      let mut at = 0;
      let mut checked = 0;
      while let Some(i) = find(&text[at..], b">>\nstream\n") {
        let s = at + i + 10;
        let Some(e) = find(&text[s..], b"\nendstream") else {
          break;
        };
        let body = &text[s..s + e];
        if body.len() > 6 && body[0] == 0x78 {
          let inflated = deflate::inflate(&body[2..body.len() - 4]);
          if deflate::adler32(&inflated).to_be_bytes() != body[body.len() - 4..]
          {
            failures.push(format!(
              "a stream in {name} does not inflate to what went in"
            ));
          }
          checked += 1;
        }
        at = s + e;
      }
      log(
        start,
        &format!("  {checked} streams inflate to what went in"),
      );
    }
    if let Err(e) = std::fs::write(out.join(name), &written.bytes) {
      failures.push(format!("{name}: {e}"));
    }
    chosen = written.bytes;
  }

  // Printing with GDI, to files.
  if cfg!(windows) {
    for (outlines, name) in [
      (false, "gdi-glyphs.pdf"),
      (true, "gdi-outlines.pdf"),
    ] {
      let file = std::env::current_dir()
        .unwrap_or_default()
        .join(&out)
        .join(name);
      let _ = std::fs::remove_file(&file);
      let t = Instant::now();
      match print::print_with_gdi(
        "Microsoft Print to PDF",
        Some(&file),
        "Printing prototype",
        &for_gdi(&doc, outlines),
      ) {
        Ok(p) => {
          let size = std::fs::metadata(&file)
            .map(|m| m.len())
            .unwrap_or(0);
          log(
            start,
            &format!(
              "{name}: printed in {:?} at {:?} dpi, offset {:?}; {size} bytes",
              t.elapsed(),
              p.dpi,
              p.offset
            ),
          );
          if size == 0 {
            failures.push(format!("{name} was not written"));
          }
        },
        Err(e) => failures.push(format!("{name}: {e}")),
      }
    }
  }

  // The preview, timed.
  for dpi in [96.0f32, 192.0] {
    let scale = dpi / 72.0;
    for (i, page) in doc.pages.iter().enumerate() {
      let t = Instant::now();
      let picture = preview::draw(&doc, page, scale);
      let took = t.elapsed();
      log(
        start,
        &format!(
          "preview of page {} at {dpi} dpi ({} × {}): {took:?}",
          i + 1,
          picture.width,
          picture.height
        ),
      );
      let png = dovetail_image::encode_png(
        &dovetail_image::Rgba::new(picture.width, picture.height, picture.rgba)
          .expect("four bytes for each pixel"),
      );
      let _ =
        std::fs::write(out.join(format!("preview-{}-{dpi}.png", i + 1)), png);
    }
  }

  // Text measured in points, at a printer's resolution.
  let fonts = &doc.fonts[0].fonts;
  let mut worst = 0.0f32;
  for text in [BODY, ARABIC, "Resistor, 0603, 2%"] {
    for size in [9.0f32, 10.5, 22.0] {
      let points = fonts.shape(text, size).width;
      let device = fonts.shape(text, size * 600.0 / 72.0).width * 72.0 / 600.0;
      worst = worst.max((points - device).abs());
    }
  }
  log(
    start,
    &format!(
      "text width in points against 600 dpi: at most {worst:.4} points apart"
    ),
  );
  if worst > 0.05 {
    failures.push(format!(
      "text lays out differently at 600 dpi, by {worst} points"
    ));
  }

  log(start, &format!("the system's fonts: {}", count_fonts()));

  // By hand.
  if let Some(i) = args.iter().position(|a| a == "--print") {
    let name = args.get(i + 1).map_or("", String::as_str);
    match print::print_with_gdi(
      name,
      None,
      "Printing prototype",
      &for_gdi(&doc, false),
    ) {
      Ok(p) => log(start, &format!("printed on {name} at {:?} dpi", p.dpi)),
      Err(e) => failures.push(format!("printing on {name}: {e}")),
    }
  }
  if args.iter().any(|a| a == "--lp") {
    let file = out.join("dovetail.pdf");
    match std::process::Command::new("lp")
      .arg(&file)
      .status()
    {
      Ok(s) => log(start, &format!("lp: {s}")),
      Err(e) => failures.push(format!("lp: {e}")),
    }
  }
  if args.iter().any(|a| a == "--pdfkit") {
    log(
      start,
      &format!("PDFKit printed: {}", print::print_pdf_with_pdfkit(&chosen)),
    );
  }

  if failures.is_empty() {
    log(start, "every check passed");
    ExitCode::SUCCESS
  } else {
    for f in &failures {
      eprintln!("failed: {f}");
    }
    ExitCode::FAILURE
  }
}

fn find(
  haystack: &[u8],
  needle: &[u8],
) -> Option<usize> {
  haystack
    .windows(needle.len())
    .position(|w| w == needle)
}
