//! M24: pages written to PDF and read back, views split across pages, the
//! preview, and Print, Page Setup and Save as PDF with a test printer and
//! test file dialogs.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};

use dovetail::host::{FileDialogs, set_file_dialogs};
use dovetail::{
  Callback, Color, Element, ElementKind, FileDialog, NoDialog, Role, Style,
  View, use_state,
};
use dovetail_commands::Commands;
use dovetail_image::{Bitmap, MAX_TEXTURE, Rgba, encode_png};
use dovetail_layout::{Rect, TextStyle};
use dovetail_macros::{component, ui};
use dovetail_print::testing::{PdfReader, TestPrinter};
use dovetail_print::{
  DrawnPages, Orientation, PageCanvas, PageSetup, Pages, Paper, PrintDialogs,
  PrintDocument, PrintImage, PrintOutcome, PrintPreview, Printing, ViewPages,
  circle_path, draw_page, rect_path, render, write_pdf,
};
use dovetail_testing::{TestUi, role};

extern crate dovetail_core as dovetail;

/// True when the system has fonts to shape text with. Text checks are
/// skipped where it has none.
fn has_fonts() -> bool {
  dovetail_text::Fonts::system().font(0).is_some()
}

fn ink(
  r: u8,
  g: u8,
  b: u8,
) -> Color {
  let mut c = Color::TRANSPARENT;
  c.r = f32::from(r) / 255.0;
  c.g = f32::from(g) / 255.0;
  c.b = f32::from(b) / 255.0;
  c.a = 1.0;
  c
}

/// A page with every kind of command on it.
fn busy_page() -> PrintDocument {
  let setup = PageSetup::new(Paper::A4);
  let pages = DrawnPages::new(
    |_: &PageSetup| 2,
    |i: usize, setup: &PageSetup, c: &mut PageCanvas| {
      let area = setup.content();
      let style = TextStyle::from(12.0);
      c.text(
        "Quarterly report",
        (area.x, area.y + 12.0),
        style,
        ink(0, 0, 0),
      );
      c.text("نص عربي", (area.x, area.y + 40.0), style, ink(0, 0, 0));
      c.text("ﬁne office", (area.x, area.y + 60.0), style, ink(0, 0, 0));
      c.fill(
        rect_path(Rect::new(area.x, 100.0, 50.0, 20.0)),
        ink(200, 30, 30),
      );
      c.stroke(circle_path((200.0, 200.0), 30.0), 1.5, ink(30, 30, 200));
      let mut half = ink(0, 128, 0);
      half.a = 0.5;
      c.fill(rect_path(Rect::new(300.0, 100.0, 40.0, 40.0)), half);
      let image = PrintImage::from_rgba(
        Rgba::new(
          2,
          2,
          vec![
            255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 255, 255, 255, 0,
          ],
        )
        .expect("four bytes for each pixel"),
      );
      c.image(&image, Rect::new(100.0, 300.0, 40.0, 40.0));
      c.link(
        Rect::new(area.x, 400.0, 100.0, 14.0),
        "https://example.com/a",
      );
      c.text(
        &format!("Page {}", i + 1),
        (area.x, 500.0),
        style,
        ink(0, 0, 0),
      );
    },
  );
  render(&pages, &setup, "Busy pages")
}

#[test]
fn an_image_too_large_for_the_gpu_prints_at_its_own_size() {
  let (width, height) = (MAX_TEXTURE + 8, 2);
  let pixels = [10, 20, 30, 255].repeat((width * height) as usize);
  let image = Rgba::new(width, height, pixels).expect("four bytes each");
  let file = encode_png(&image);
  for bitmap in [
    Bitmap::from_rgba(image),
    Bitmap::decode(&file).unwrap(),
  ] {
    let pages = DrawnPages::new(
      |_: &PageSetup| 1,
      move |_: usize, setup: &PageSetup, c: &mut PageCanvas| {
        c.bitmap(&bitmap, setup.content(), dovetail::Fit::Contain);
      },
    );
    let doc = render(&pages, &PageSetup::new(Paper::A4), "A wide image");
    let pdf = write_pdf(&doc);
    let reader = PdfReader::new(&pdf).expect("the PDF reads back");
    assert_eq!(reader.page_images(0), [(width, height)]);
  }
}

#[test]
fn a_jpeg_to_be_turned_prints_upright() {
  let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    .join("../dovetail-image/tests/fixtures/gdi.jpg");
  let file = std::fs::read(fixture).unwrap();
  let upright = PrintImage::decode(&file).unwrap();
  assert_eq!(upright.jpeg(), Some(&file[..]), "kept as it is");
  // An APP1 segment after SOI, saying "turn 90° clockwise to show" (6), in
  // big-endian TIFF.
  let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01".to_vec();
  exif.extend([
    0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0,
  ]);
  let mut turned = file[..2].to_vec();
  turned.extend([0xff, 0xe1, 0, exif.len() as u8 + 2]);
  turned.extend(&exif);
  turned.extend(&file[2..]);
  let turned = PrintImage::decode(&turned).unwrap();
  let (w, h) = upright.size();
  assert_eq!(turned.size(), (h, w));
  assert_eq!(turned.jpeg(), None, "a PDF would not turn the file");
}

#[test]
fn a_pdf_reads_back_with_its_pages_text_fonts_images_and_links() {
  let doc = busy_page();
  let pdf = write_pdf(&doc);
  let reader = PdfReader::new(&pdf).expect("the PDF reads back");
  assert_eq!(reader.page_count(), 2);
  assert_eq!(reader.title().as_deref(), Some("Busy pages"));
  let (w, h) = reader.page_size(0).unwrap();
  assert!((w - 595.28).abs() < 0.01 && (h - 841.89).abs() < 0.01);
  assert_eq!(reader.page_images(0), [(2, 2)]);
  assert_eq!(reader.page_links(0), ["https://example.com/a"]);
  if !has_fonts() {
    return;
  }
  let text = reader.page_text(0).unwrap();
  assert!(text.contains("Quarterly report"), "{text}");
  assert!(text.contains("Page 1"), "{text}");
  assert!(
    text.contains("ﬁne office") || text.contains("fine office"),
    "{text}"
  );
  for c in "نصعربي".chars() {
    assert!(text.contains(c), "{c} in {text}");
  }
  assert!(reader.page_text(1).unwrap().contains("Page 2"));
  let fonts = reader.page_fonts(0);
  assert!(!fonts.is_empty());
  for f in &fonts {
    assert!(f.embedded && f.to_unicode, "{f:?}");
    assert_eq!(f.name.as_bytes()[6], b'+', "a subset's name: {}", f.name);
  }
}

#[test]
fn the_page_list_is_what_the_pdf_shows() {
  let doc = busy_page();
  let pdf = write_pdf(&doc);
  let reader = PdfReader::new(&pdf).unwrap();
  if has_fonts() {
    // The same text, run by run, without spaces between runs.
    let listed: String = doc.pages[0].text().split([' ', '\n']).collect();
    let read: String = reader
      .page_text(0)
      .unwrap()
      .split([' ', '\n'])
      .collect();
    assert_eq!(listed.chars().count(), read.chars().count());
  }
}

#[component]
fn Report(rows: usize) -> View {
  let mut children = vec![
    Element::new(ElementKind::Box)
      .style(Style {
        font_size: Some(20.0),
        ..Style::default()
      })
      .role(Role::Heading)
      .children([View::text("Monthly figures")])
      .into(),
  ];
  for i in 0..rows {
    children.push(View::text(format!("Row {i}: the value is {}", i * 7)));
  }
  Element::new(ElementKind::Column)
    .style(Style { gap: 4.0, ..Style::default() })
    .children(children)
    .into()
}

#[test]
fn a_tall_view_is_split_between_lines() {
  let pages = ViewPages::new(|| ui! { Report { rows: 120 } });
  let a4 = PageSetup::new(Paper::A4);
  let count = pages.count(&a4);
  assert!(count >= 2, "{count} pages");
  // Turned on its side, a page holds fewer lines, so there are more.
  let wide = a4.orientation(Orientation::Landscape);
  assert!(pages.count(&wide) > count);
  let doc = render(&pages, &a4, "Report");
  assert_eq!(doc.pages.len(), count);
  if !has_fonts() {
    return;
  }
  // Every row is printed once, whole, on one page.
  let reader = PdfReader::new(&write_pdf(&doc)).unwrap();
  let all: Vec<String> = (0..reader.page_count())
    .map(|i| reader.page_text(i).unwrap())
    .collect();
  for i in 0..120 {
    let row = format!("Row {i}: the value is {}", i * 7);
    let found = all
      .iter()
      .filter(|t| t.lines().any(|l| l == row))
      .count();
    assert_eq!(found, 1, "{row} is on one page");
  }
  assert!(all[0].starts_with("Monthly figures"));
}

/// File dialogs that answer with the path given.
struct SaveTo(PathBuf, RefCell<Vec<FileDialog>>);

impl FileDialogs for SaveTo {
  fn show(
    &self,
    dialog: FileDialog,
    done: Callback<Option<PathBuf>>,
  ) -> Result<(), NoDialog> {
    self.1.borrow_mut().push(dialog);
    done.call(Some(self.0.clone()));
    Ok(())
  }
}

thread_local! {
  static MADE: RefCell<Option<(Printing, Commands)>> = const { RefCell::new(None) };
}

#[component]
fn App() -> View {
  let printing = use_state(|| {
    Printing::new(
      "Monthly figures",
      ViewPages::new(|| ui! { Report { rows: 80 } }),
    )
  })
  .get();
  let commands = use_state(|| printing.add_commands(Commands::new())).get();
  MADE.with_borrow_mut(|m| *m = Some((printing, commands)));
  Element::new(ElementKind::Column)
    .children([
      ui! { PrintPreview { printing: printing } },
      ui! { PrintDialogs { printing: printing } },
    ])
    .into()
}

#[test]
fn print_page_setup_and_save_as_pdf_run_as_commands() {
  let printer = TestPrinter::install();
  let mut ui = TestUi::new(ui! { App {} });
  let (printing, commands) = MADE.with_borrow(Clone::clone).unwrap();

  // The preview shows the first page, labelled for assistive tools.
  let count = printing.pages().count(&printing.setup());
  let first = ui.find(role(Role::Image).label(format!("Page 1 of {count}")));
  assert!(first.rect().width > 100.0);
  ui.click(role(Role::Button).label("Next"));
  assert!(ui.has(role(Role::Image).label(format!("Page 2 of {count}"))));

  // Page Setup asks the system's dialog, which chose landscape Letter.
  let letter =
    PageSetup::new(Paper::Letter).orientation(Orientation::Landscape);
  printer.answer_page_setup(Some(letter));
  assert!(commands.run("file.page_setup"));
  assert_eq!(printer.page_setups_shown(), 1);
  assert_eq!(printing.setup(), letter);
  ui.update();
  let landscape = printing.pages().count(&letter);
  assert!(ui.has(role(Role::Image).label(format!("Page 2 of {landscape}"))));

  // Print sends every page, drawn for the setup.
  assert!(commands.run("file.print"));
  let printed = printer.printed();
  assert_eq!(printed.len(), 1);
  assert_eq!(printed[0].pages.len(), landscape);
  assert_eq!(printed[0].pages[0].size, letter.size());
  assert_eq!(printing.outcome(), Some(PrintOutcome::Printed(landscape)));
  // A cancelled print dialog prints nothing.
  printer.cancel_next();
  assert!(commands.run("file.print"));
  assert_eq!(printer.printed().len(), 1);
  assert_eq!(printing.outcome(), Some(PrintOutcome::Cancelled));

  // Save as PDF asks where, then writes the file as a task.
  let path = std::env::temp_dir()
    .join(format!("dovetail-print-test-{}.pdf", std::process::id()));
  let dialogs = Rc::new(SaveTo(path.clone(), RefCell::new(Vec::new())));
  set_file_dialogs(Some(dialogs.clone()));
  assert!(commands.run("file.save_pdf"));
  assert_eq!(
    dialogs.1.borrow()[0].name.as_deref(),
    Some("Monthly figures.pdf")
  );
  assert_eq!(dialogs.1.borrow()[0].default_extension(), Some("pdf"));
  ui.run_tasks();
  assert_eq!(printing.outcome(), Some(PrintOutcome::Printed(landscape)));
  let pdf = std::fs::read(&path).expect("the PDF was saved");
  let reader = PdfReader::new(&pdf).unwrap();
  assert_eq!(reader.page_count(), landscape);
  assert_eq!(reader.title().as_deref(), Some("Monthly figures"));
  if has_fonts() {
    assert!(
      reader
        .page_text(0)
        .unwrap()
        .starts_with("Monthly figures")
    );
  }
  let _ = std::fs::remove_file(&path);
  set_file_dialogs(None);
  TestPrinter::uninstall();
}

#[test]
fn without_a_printer_printing_says_so_or_offers_its_own_dialog() {
  TestPrinter::uninstall();
  let mut ui = TestUi::new(ui! { App {} });
  let (printing, commands) = MADE.with_borrow(Clone::clone).unwrap();
  assert!(commands.run("file.print"));
  ui.update();
  match printing.question() {
    // Where lp has printers, Dovetail's own dialog lists them.
    Some(dovetail_print::PrintQuestion::Print { printers, .. }) => {
      assert!(!printers.is_empty());
      assert!(ui.has(role(Role::Dialog).label("Print")));
    },
    Some(dovetail_print::PrintQuestion::Failed(error)) => {
      assert_eq!(error, dovetail_print::PrintError::NoPrinter);
      assert!(error.to_string().contains("Save as PDF"), "{error}");
      assert!(ui.has(role(Role::Dialog).label("Could not print")));
    },
    other => panic!("{other:?}"),
  }
  printing.set_question(None);
  // Page Setup with no system dialog shows Dovetail's own.
  assert!(commands.run("file.page_setup"));
  ui.update();
  assert!(ui.has(role(Role::Dialog).label("Page Setup")));
  ui.click(role(Role::RadioButton).label("Landscape"));
  ui.click(role(Role::Button).label("OK"));
  assert_eq!(printing.setup().orientation, Orientation::Landscape);
  assert!(!ui.has(role(Role::Dialog).label("Page Setup")));
}

#[test]
fn printing_speaks_the_locale_and_explains_its_errors() {
  TestPrinter::uninstall();
  let german = dovetail::Locale::parse("de-DE").unwrap();
  let mut ui = TestUi::with_options(
    ui! { App {} },
    dovetail_testing::Options::default().in_locale(german),
  );
  let (printing, _) = MADE.with_borrow(Clone::clone).unwrap();
  let count = printing.pages().count(&printing.setup());
  assert!(ui.has(role(Role::Toolbar).label("Druckvorschau")));
  assert!(ui.has(role(Role::Image).label(format!("Seite 1 von {count}"))));
  ui.click(role(Role::Button).label("Nächste Seite"));
  assert!(ui.has(role(Role::Image).label(format!("Seite 2 von {count}"))));

  // An error shows a message for its kind in German, and its own English
  // text below it.
  printing.set_question(Some(dovetail_print::PrintQuestion::Failed(
    dovetail_print::PrintError::System("The printer is out of paper.".into()),
  )));
  ui.update();
  assert!(ui.has(role(Role::Dialog).label("Drucken nicht möglich")));
  assert!(ui.has(dovetail_testing::text("Das System konnte nicht drucken.")));
  assert!(ui.has(dovetail_testing::text("The printer is out of paper.")));
  ui.click(role(Role::Button).label("OK"));
  assert!(printing.question().is_none());
}

/// A page with no text, so it draws the same on every system.
fn shapes_page() -> dovetail_print::Page {
  let mut c = PageCanvas::new((120.0, 80.0).into());
  c.fill(
    rect_path(Rect::new(10.0, 10.0, 40.0, 30.0)),
    ink(220, 40, 40),
  );
  c.stroke(circle_path((80.0, 40.0), 25.0), 3.0, ink(30, 60, 200));
  c.save();
  c.clip_rect(Rect::new(0.0, 50.0, 60.0, 30.0));
  c.fill(circle_path((30.0, 60.0), 20.0), ink(20, 160, 60));
  c.restore();
  c.rounded_rect(
    Rect::new(70.0, 55.0, 40.0, 20.0),
    6.0,
    ink(250, 220, 120),
    Some((1.0, ink(0, 0, 0))),
  );
  c.icon(
    &dovetail_image::icons::warning(),
    Rect::new(55.0, 5.0, 16.0, 16.0),
    ink(0, 0, 0),
  );
  c.finish()
}

#[test]
fn the_preview_draws_a_page_as_its_saved_picture() {
  let picture = draw_page(&shapes_page(), 2.0);
  let png = dovetail_image::encode_png(&picture);
  let saved =
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/pictures/shapes.png");
  if std::env::var_os("DOVETAIL_UPDATE_PICTURES").is_some_and(|v| v != "0") {
    std::fs::create_dir_all(saved.parent().unwrap()).unwrap();
    std::fs::write(&saved, png).unwrap();
    return;
  }
  let want = dovetail_image::decode_rgba(
    &std::fs::read(&saved).expect("a saved picture"),
  )
  .unwrap();
  assert_eq!(
    (want.width(), want.height()),
    (picture.width(), picture.height())
  );
  let differ = want
    .pixels()
    .iter()
    .zip(picture.pixels())
    .filter(|(a, b)| a.abs_diff(**b) > 2)
    .count();
  if differ > 0 {
    let out = std::env::temp_dir().join("dovetail-print-shapes.png");
    std::fs::write(&out, dovetail_image::encode_png(&picture)).unwrap();
    panic!(
      "{differ} channels differ; the picture drawn is {}",
      out.display()
    );
  }
}

thread_local! {
  static DIALOG: std::cell::Cell<Option<dovetail::ComponentId>> = const { std::cell::Cell::new(None) };
}

/// Stands for Dovetail's own print dialog, which closes as soon as its
/// button starts the print.
#[component]
fn StandInDialog() -> View {
  DIALOG.set(dovetail::owner());
  View::Empty
}

/// M36: a print started from a dialog that then closes still runs to its
/// end. Its task belongs to the component that made the printing.
#[test]
fn a_save_started_from_a_dialog_that_closes_still_ends() {
  let mut ui = TestUi::new(ui! { App {} });
  let (printing, _) = MADE.with_borrow(Clone::clone).unwrap();
  let dialog = TestUi::new(ui! { StandInDialog {} });
  let path = std::env::temp_dir()
    .join(format!("dovetail-print-closes-{}.pdf", std::process::id()));
  // As the dialog's button would, running as the dialog.
  let task = dovetail::with_owner(DIALOG.get(), || printing.save_pdf_to(&path));
  drop(dialog);
  assert!(task.is_running(), "the task did not end with the dialog");
  ui.run_tasks();
  assert!(matches!(printing.outcome(), Some(PrintOutcome::Printed(_))));
  assert!(path.exists());
  let _ = std::fs::remove_file(&path);
}

/// A4, then A3 on its side, then A5, each with a border near its edges and
/// a link.
fn drawings() -> DrawnPages<
  impl Fn(&PageSetup) -> usize,
  impl Fn(usize, &PageSetup, &mut PageCanvas),
> {
  let size = |page: usize, setup: &PageSetup| match page {
    1 => a3_on_its_side().size(),
    2 => Paper::A5.size(),
    _ => setup.size(),
  };
  DrawnPages::new(
    |_: &PageSetup| 3,
    move |i: usize, setup: &PageSetup, c: &mut PageCanvas| {
      let s = size(i, setup);
      let border = Rect::new(20.0, 20.0, s.width - 40.0, s.height - 40.0);
      c.stroke(rect_path(border), 4.0, ink(0, 0, 0));
      c.link(border, "https://example.com/drawing");
    },
  )
  .sizes(size)
}

fn a3_on_its_side() -> PageSetup {
  PageSetup::new(Paper::A3).orientation(Orientation::Landscape)
}

#[test]
fn a_pdf_keeps_the_size_of_each_page() {
  let doc = render(&drawings(), &PageSetup::new(Paper::A4), "Drawings");
  let pdf = write_pdf(&doc);
  let reader = PdfReader::new(&pdf).expect("the PDF reads back");
  let sizes = [
    Paper::A4.size(),
    a3_on_its_side().size(),
    Paper::A5.size(),
  ];
  assert_eq!(reader.page_count(), sizes.len());
  for (i, size) in sizes.iter().enumerate() {
    let (w, h) = reader.page_size(i).unwrap();
    assert!(
      (w - size.width).abs() < 0.01 && (h - size.height).abs() < 0.01,
      "page {i} is {w} × {h}"
    );
  }
}

#[test]
fn larger_pages_are_made_smaller_to_fit_the_paper() {
  let a4 = PageSetup::new(Paper::A4);
  let doc = render(&drawings(), &a4, "Drawings");
  let (fitted, reduced) = doc.clone().fitted_to(a4.size());
  assert_eq!(reduced, [1], "only the A3 page is made smaller");
  assert_eq!(fitted.pages[0], doc.pages[0], "a page that fits is kept");
  let sideways = a4.orientation(Orientation::Landscape).size();
  assert_eq!(fitted.pages[1].size, sideways, "it stays on its side");
  assert_eq!(fitted.pages[2].size, a4.size());

  // Where the border's ink is, in points, from the picture at 1 dot each.
  let ink_of = |page: &dovetail_print::Page| {
    let picture = draw_page(page, 1.0);
    let (w, h) = (picture.width(), picture.height());
    let mut found = (w, h, 0, 0);
    for y in 0..h {
      for x in 0..w {
        if picture.pixels()[((y * w + x) * 4) as usize] < 128 {
          found = (
            found.0.min(x),
            found.1.min(y),
            found.2.max(x),
            found.3.max(y),
          );
        }
      }
    }
    found
  };
  let near = |a: u32, b: f32| (a as f32 - b).abs() <= 2.0;
  // A3 to A4 is 1 to √2, so the whole border is there, nearer the edge.
  let (x0, y0, x1, y1) = ink_of(&fitted.pages[1]);
  let edge = 18.0 / 2f32.sqrt();
  assert!(
    near(x0, edge)
      && near(y0, edge)
      && near(x1, sideways.width - edge)
      && near(y1, sideways.height - edge),
    "{x0} {y0} {x1} {y1}"
  );
  // A5 is printed at its own size, in the middle.
  let a5 = Paper::A5.size();
  let (x0, _, x1, _) = ink_of(&fitted.pages[2]);
  assert!(near(x1 - x0, a5.width - 36.0), "{x0} {x1}");
  assert!(near(x0 + x1, a4.size().width), "{x0} {x1}");

  // The link moves with what it covers.
  let link = |page: &dovetail_print::Page| {
    page.commands.iter().find_map(|c| match c {
      dovetail_print::Command::Link { rect, .. } => Some(*rect),
      _ => None,
    })
  };
  let moved = link(&fitted.pages[1]).unwrap();
  assert!((moved.x - 20.0 / 2f32.sqrt()).abs() < 1.0, "{moved:?}");
}

thread_local! {
  static DRAWINGS: RefCell<Option<Printing>> = const { RefCell::new(None) };
}

#[component]
fn DrawingsApp() -> View {
  let printing = use_state(|| Printing::new("Drawings", drawings())).get();
  DRAWINGS.set(Some(printing));
  ui! { PrintPreview { printing: printing } }
}

#[test]
fn the_application_learns_which_pages_were_made_smaller() {
  let printer = TestPrinter::install();
  let mut ui = TestUi::new(ui! { DrawingsApp {} });
  let printing = DRAWINGS.with_borrow(|p| p.expect("the application ran"));

  // The printer has every paper.
  printing.print();
  ui.update();
  assert_eq!(printing.outcome(), Some(PrintOutcome::Printed(3)));
  assert_eq!(printer.printed()[0].pages[1].size, a3_on_its_side().size());

  printer.has_one_paper();
  printing.print();
  ui.update();
  assert_eq!(
    printing.outcome(),
    Some(PrintOutcome::Reduced { pages: 3, reduced: vec![1] })
  );
  TestPrinter::uninstall();
}

#[test]
fn the_preview_shows_each_page_at_its_own_size() {
  let mut ui = TestUi::new(ui! { DrawingsApp {} });
  ui.update();
  let shape = |ui: &mut TestUi, page: usize| {
    let r = ui
      .find(role(Role::Image).label(format!("Page {page} of 3")))
      .rect();
    r.width / r.height
  };
  assert!((shape(&mut ui, 1) - 1.0 / 2f32.sqrt()).abs() < 0.01);
  ui.click(role(Role::Button).label("Next"));
  assert!((shape(&mut ui, 2) - 2f32.sqrt()).abs() < 0.01);
}

/// What the drawing of [`Sheets`] saw, for the test to check.
#[derive(Default)]
struct Seen {
  threads: Vec<std::thread::ThreadId>,
  languages: Vec<dovetail_text::Language>,
}

/// Pages that a task's thread can draw. Each page drawn there is announced
/// on `started`, then waits for `go`. The preview draws them at once.
#[derive(Clone)]
struct Sheets {
  names: Vec<String>,
  /// This is the copy made for a task.
  copy: bool,
  seen: Arc<Mutex<Seen>>,
  started: mpsc::Sender<usize>,
  go: Arc<Mutex<mpsc::Receiver<()>>>,
}

impl Pages for Sheets {
  fn count(
    &self,
    _: &PageSetup,
  ) -> usize {
    if self.copy {
      self
        .seen()
        .threads
        .push(std::thread::current().id());
    }
    self.names.len()
  }

  fn draw(
    &self,
    index: usize,
    _: &PageSetup,
    canvas: &mut PageCanvas,
  ) {
    if self.copy {
      let mut seen = self.seen();
      seen.threads.push(std::thread::current().id());
      seen
        .languages
        .push(dovetail_text::Fonts::system().language());
      drop(seen);
      self.started.send(index).unwrap();
      self.go.lock().unwrap().recv().unwrap();
    }
    canvas.link(Rect::new(10.0, 10.0, 50.0, 20.0), &*self.names[index]);
  }

  fn for_task(&self) -> Option<Box<dyn Pages + Send>> {
    Some(Box::new(Sheets { copy: true, ..self.clone() }))
  }
}

impl Sheets {
  fn seen(&self) -> std::sync::MutexGuard<'_, Seen> {
    self.seen.lock().unwrap()
  }
}

/// Two sheets, what hears that each has started, and what lets it go on.
fn sheets() -> (Sheets, mpsc::Receiver<usize>, mpsc::Sender<()>) {
  let (started, starts) = mpsc::channel();
  let (go, waits) = mpsc::channel();
  let sheets = Sheets {
    names: vec![
      "https://example.com/1".into(),
      "https://example.com/2".into(),
    ],
    copy: false,
    seen: Arc::default(),
    started,
    go: Arc::new(Mutex::new(waits)),
  };
  (sheets, starts, go)
}

fn pdf_path(name: &str) -> PathBuf {
  std::env::temp_dir()
    .join(format!("dovetail-print-{name}-{}.pdf", std::process::id()))
}

#[test]
fn pages_that_can_be_copied_are_drawn_on_the_tasks_thread() {
  let mut ui = TestUi::new(ui! { App {} });
  let (printing, _) = MADE.with_borrow(Clone::clone).unwrap();
  let fonts = dovetail_text::Fonts::system();
  fonts.set_language(dovetail_text::Language::Japanese);
  let (sheets, starts, go) = sheets();
  let path = pdf_path("on-task");
  printing.set_pages(sheets.clone());
  printing.set_author(Some("Ada Lovelace".into()));
  printing.save_pdf_to(&path);
  // Saving came back with the first page not yet drawn. What changes now
  // is not in the PDF.
  assert_eq!(starts.recv().unwrap(), 0);
  printing.set_author(None);
  go.send(()).unwrap();
  assert_eq!(starts.recv().unwrap(), 1);
  // Half the drawing is done, which is a quarter of the pages' work.
  dovetail::host::run_task_messages();
  let (_, progress) = printing.busy().expect("it is saving");
  let fraction = progress.unwrap().fraction.unwrap();
  assert!((fraction - 0.225).abs() < 0.001, "{fraction}");
  go.send(()).unwrap();
  ui.run_tasks();
  fonts.set_language(dovetail_text::Language::Other);

  assert_eq!(printing.outcome(), Some(PrintOutcome::Printed(2)));
  let seen = sheets.seen();
  let here = std::thread::current().id();
  assert_eq!(seen.threads.len(), 3, "counted once, and two pages drawn");
  assert!(seen.threads.iter().all(|t| *t != here));
  // The task's own fonts are chosen for the same language.
  assert_eq!(seen.languages, [dovetail_text::Language::Japanese; 2]);
  let reader = PdfReader::new(&std::fs::read(&path).unwrap()).unwrap();
  assert_eq!(reader.author().as_deref(), Some("Ada Lovelace"));
  assert_eq!(reader.page_links(1), ["https://example.com/2"]);
  let _ = std::fs::remove_file(&path);
}

#[test]
fn cancelling_while_pages_are_drawn_leaves_the_old_file() {
  let mut ui = TestUi::new(ui! { App {} });
  let (printing, _) = MADE.with_borrow(Clone::clone).unwrap();
  let (sheets, starts, go) = sheets();
  let path = pdf_path("cancelled");
  std::fs::write(&path, "the old file").unwrap();
  printing.set_pages(sheets);
  printing.save_pdf_to(&path);
  assert_eq!(starts.recv().unwrap(), 0);
  printing.cancel();
  go.send(()).unwrap();
  ui.run_tasks();
  assert_eq!(printing.outcome(), Some(PrintOutcome::Cancelled));
  assert!(starts.try_recv().is_err(), "the second page is not drawn");
  assert_eq!(std::fs::read(&path).unwrap(), b"the old file");
  let _ = std::fs::remove_file(&path);
}

/// The new PDF is written beside the old one, then takes its place, so a
/// save that fails part way never leaves half a file.
#[test]
fn a_save_that_fails_leaves_the_old_file() {
  let mut ui = TestUi::new(ui! { App {} });
  let (printing, _) = MADE.with_borrow(Clone::clone).unwrap();
  let path = pdf_path("fails");
  std::fs::write(&path, "the old file").unwrap();
  // A folder where the new file would first be written stops the save.
  let mut fresh = path.clone().into_os_string();
  fresh.push(".saving");
  std::fs::create_dir_all(&fresh).unwrap();
  printing.save_pdf_to(&path);
  ui.run_tasks();
  match printing.outcome() {
    Some(PrintOutcome::Failed(dovetail_print::PrintError::Save {
      path: failed,
      ..
    })) => assert_eq!(failed, path),
    other => panic!("{other:?}"),
  }
  assert_eq!(std::fs::read(&path).unwrap(), b"the old file");
  std::fs::remove_dir(&fresh).unwrap();
  printing.save_pdf_to(&path);
  ui.run_tasks();
  let pdf = std::fs::read(&path).unwrap();
  assert_eq!(PdfReader::new(&pdf).unwrap().author(), None);
  let _ = std::fs::remove_file(&path);
}
