//! Printing (M24): a short report with styled text, a link, a table, an
//! image and a chart, shown in a print preview, printed through the
//! system's dialog, and saved as PDF.
//!
//! - `cargo run -p example-printing` opens the preview. File > Print
//!   (Mod+P), Page Setup and Save as PDF work as in any application.
//! - `cargo run -p example-printing -- --self-test` drives the window by
//!   itself, with a test printer and test file dialogs, and reads back the
//!   PDF it saves.
//! - `cargo run --release -p example-printing -- --measure` writes a
//!   100-page report and says how long it took and how large it is.
//! - `cargo run -p example-printing -- --pictures DIR` writes the report
//!   as a PDF, and each page as a picture of the preview, in `DIR`.
//! - On Windows, `cargo run -p example-printing -- --print-to "Microsoft
//!   Print to PDF" --output report.pdf` prints without the dialog, for
//!   checks by hand. On macOS the system saves the job in the file named
//!   by `--output` instead, whatever the printer. Add `--drawings` to print
//!   pages on A4, A3 and A5 instead of the report.

mod self_test;

use std::cell::Cell;
use std::process::ExitCode;

use dovetail::commands::{CommandScope, Commands, Menu, MenuBar};
use dovetail::image::{Bitmap, Rgba, icons};
use dovetail::layout::{Rect, TextStyle};
use dovetail::prelude::*;
use dovetail::print::{
  DrawnPages, Orientation, PageCanvas, PageSetup, Pages, Paper, PrintDialogs,
  PrintDocument, PrintPreview, Printing, ViewPages, line_path, rect_path,
};
use dovetail::theme::{ThemeData, theme};
use dovetail::{
  Edges, Element, ElementKind, FontWeight, Length, Role, Style, TextSpan,
};

/// What the self-test reads.
#[derive(Clone, Copy)]
pub(crate) struct State {
  pub(crate) printing: Printing,
  pub(crate) commands: Commands,
}

thread_local! {
  pub(crate) static STATE: Cell<Option<State>> = const { Cell::new(None) };
}

/// Each month's figures: its name, parts made and parts failed.
pub(crate) const MONTHS: [(&str, u32, u32); 12] = [
  ("January", 1840, 12),
  ("February", 1925, 9),
  ("March", 2210, 15),
  ("April", 2050, 7),
  ("May", 2480, 11),
  ("June", 2630, 8),
  ("July", 2390, 14),
  ("August", 2120, 6),
  ("September", 2710, 10),
  ("October", 2890, 13),
  ("November", 3015, 9),
  ("December", 2600, 5),
];

/// A small picture of a circuit board, drawn in code: green with copper
/// tracks, fading at its edges.
fn board_picture() -> Bitmap {
  let (w, h) = (96u32, 64u32);
  let mut pixels = Vec::with_capacity((w * h * 4) as usize);
  for y in 0..h {
    for x in 0..w {
      let track = (y % 16 == 8) || (x % 24 == 12 && y > 8);
      let pad = (x % 24 == 12) && (y % 16 == 8);
      let (r, g, b) = if pad {
        (230, 190, 90)
      } else if track {
        (200, 140, 60)
      } else {
        (30, 110, 60)
      };
      let edge = x.min(w - 1 - x).min(y.min(h - 1 - y));
      let a = (edge * 64).min(255) as u8;
      pixels.extend([r, g, b, a]);
    }
  }
  Bitmap::from_rgba(Rgba::new(w, h, pixels).expect("four bytes for each pixel"))
}

/// One line of text in a box of its own.
fn line(text: impl Into<String>) -> View {
  View::text(text.into())
}

/// A paragraph with a bold part and a link.
fn intro() -> View {
  let text = "This report gives the parts made each month, and how many \
              failed their checks. The figures come from the line's own \
              records; see the method for how they are counted.";
  let bold = text
    .find("each month")
    .map(|s| (s, s + "each month".len()));
  let link = text
    .find("the method")
    .map(|s| (s, s + "the method".len()));
  let mut spans = Vec::new();
  if let Some((start, end)) = bold {
    spans.push(TextSpan {
      start,
      end,
      style: dovetail::SpanStyle {
        weight: Some(FontWeight::BOLD),
        ..Default::default()
      },
    });
  }
  if let Some((start, end)) = link {
    spans.push(TextSpan {
      start,
      end,
      style: dovetail::SpanStyle {
        underline: true,
        color: Some(theme().colors.primary),
        link: Some("https://example.com/method".into()),
        ..Default::default()
      },
    });
  }
  Element::new(ElementKind::Box)
    .style(Style {
      wrap: Some(true),
      width: Length::Fill,
      ..Style::default()
    })
    .rich_text(dovetail::RichText { spans, paragraphs: Vec::new() })
    .children([View::text(text)])
    .into()
}

/// The table of figures.
fn table(repeat: usize) -> View {
  let t = theme();
  let cell = |text: String, width: f32, bold: bool| -> View {
    Element::new(ElementKind::Box)
      .style(Style {
        width: Length::Fixed(width),
        font_weight: bold.then_some(FontWeight::BOLD),
        ..Style::default()
      })
      .children([View::text(text)])
      .into()
  };
  let row = |cells: Vec<View>, shaded: bool| -> View {
    Element::new(ElementKind::Row)
      .style(Style {
        padding: Edges::xy(6.0, 3.0),
        width: Length::Fill,
        background: if shaded {
          t.colors.surface_container
        } else {
          dovetail::Color::TRANSPARENT
        },
        ..Style::default()
      })
      .children(cells)
      .into()
  };
  let mut rows = vec![row(
    vec![
      cell("Month".into(), 140.0, true),
      cell("Made".into(), 90.0, true),
      cell("Failed".into(), 90.0, true),
      cell("Rate".into(), 90.0, true),
    ],
    true,
  )];
  for r in 0..repeat {
    for (i, (month, made, failed)) in MONTHS.iter().enumerate() {
      let name = if repeat > 1 {
        format!("{month} {}", 2025 + r)
      } else {
        (*month).to_owned()
      };
      rows.push(row(
        vec![
          cell(name, 140.0, false),
          cell(made.to_string(), 90.0, false),
          cell(failed.to_string(), 90.0, false),
          cell(
            format!("{:.2}%", f64::from(*failed) * 100.0 / f64::from(*made)),
            90.0,
            false,
          ),
        ],
        i % 2 == 1,
      ));
    }
  }
  Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fill,
      border: dovetail::Border {
        width: 1.0,
        color: t.colors.outline_variant,
      },
      ..Style::default()
    })
    .role(Role::Table)
    .children(rows)
    .into()
}

/// The report, as a view: `repeat` years of figures.
#[component]
pub(crate) fn Report(#[prop(default = 1)] repeat: usize) -> View {
  let t = theme();
  let heading: View = Element::new(ElementKind::Box)
    .style(Style {
      font_size: Some(24.0),
      font_weight: Some(FontWeight::BOLD),
      ..Style::default()
    })
    .role(Role::Heading)
    .children([View::text("Quarterly report")])
    .into();
  let picture: View = Element::new(ElementKind::Row)
    .style(Style {
      gap: 12.0,
      align: dovetail::Align::Center,
      ..Style::default()
    })
    .children([
      View::Picture(
        board_picture()
          .picture()
          .sized(144.0, 96.0)
          .label("The board"),
      ),
      View::Picture(
        icons::warning()
          .picture()
          .sized(20.0, 20.0)
          .color(t.colors.error)
          .label("Warning"),
      ),
      line("Failures were highest in March and July. نتائج الفحص جيدة."),
    ])
    .into();
  Element::new(ElementKind::Column)
    .style(Style {
      gap: 10.0,
      width: Length::Fill,
      text_color: Some(t.colors.on_surface),
      font_size: Some(11.0),
      ..Style::default()
    })
    .children([heading, intro(), picture, table(repeat)])
    .into()
}

/// The report's pages: the view, then a chart drawn on a page of its own,
/// and each page's number in its bottom margin.
pub(crate) struct ReportPages {
  view: ViewPages,
}

impl ReportPages {
  pub(crate) fn new(repeat: usize) -> ReportPages {
    // The page numbers take the light theme's colour: paper is light.
    let t = ThemeData::light();
    let ink = t.colors.on_surface_variant;
    ReportPages {
      view: ViewPages::new(move || ui! { Report { repeat: repeat } }).decorate(
        move |canvas, i, count, setup| {
          let (w, h): (f32, f32) = (setup.size()).into();
          let text = format!("Page {} of {}", i + 1, count + 1);
          let style = TextStyle::from(9.0);
          let width = canvas.measure_text(&text, style).width;
          canvas.text(&text, ((w - width) / 2.0, h - 18.0), style, ink);
        },
      ),
    }
  }
}

/// Draws a bar chart of the parts made each month.
fn draw_chart(
  canvas: &mut PageCanvas,
  setup: &PageSetup,
  page: usize,
  count: usize,
) {
  let t = ThemeData::light();
  let c = &t.colors;
  let area = setup.content();
  let title = TextStyle::from(18.0);
  canvas.text(
    "Parts made each month",
    (area.x, area.y + 18.0),
    title,
    c.on_surface,
  );
  let chart = Rect::new(area.x + 40.0, area.y + 50.0, area.width - 50.0, 260.0);
  let most = MONTHS.iter().map(|m| m.1).max().unwrap_or(1) as f32;
  let step = chart.width / MONTHS.len() as f32;
  let small = TextStyle::from(8.0);
  for (i, (month, made, _)) in MONTHS.iter().enumerate() {
    let h = *made as f32 / most * (chart.height - 20.0);
    let x = chart.x + i as f32 * step + step * 0.15;
    let bar = Rect::new(x, chart.y + chart.height - h, step * 0.7, h);
    canvas.rounded_rect(bar, 2.0, c.primary, None);
    canvas.text(
      &month[..3],
      (x, chart.y + chart.height + 12.0),
      small,
      c.on_surface_variant,
    );
  }
  canvas.stroke(
    line_path((chart.x, chart.y), (chart.x, chart.y + chart.height)),
    0.75,
    c.outline,
  );
  canvas.stroke(
    line_path(
      (chart.x, chart.y + chart.height),
      (chart.x + chart.width, chart.y + chart.height),
    ),
    0.75,
    c.outline,
  );
  canvas.stroke(rect_path(chart), 0.25, c.outline_variant);
  let (w, h): (f32, f32) = (setup.size()).into();
  let text = format!("Page {} of {count}", page + 1);
  let style = TextStyle::from(9.0);
  let width = canvas.measure_text(&text, style).width;
  canvas.text(
    &text,
    ((w - width) / 2.0, h - 18.0),
    style,
    c.on_surface_variant,
  );
}

impl Pages for ReportPages {
  fn count(
    &self,
    setup: &PageSetup,
  ) -> usize {
    self.view.count(setup) + 1
  }

  fn draw(
    &self,
    index: usize,
    setup: &PageSetup,
    canvas: &mut PageCanvas,
  ) {
    let view = self.view.count(setup);
    if index < view {
      self.view.draw(index, setup, canvas);
    } else {
      draw_chart(canvas, setup, index, view + 1);
    }
  }

  fn changed(&self) {
    self.view.changed();
  }
}

/// The window: a menu bar and the print preview.
#[component]
pub(crate) fn App() -> View {
  let printing =
    use_state(|| Printing::new("Quarterly report", ReportPages::new(1))).get();
  let commands = use_state(|| printing.add_commands(Commands::new())).get();
  STATE.set(Some(State { printing, commands }));
  let menus = vec![
    Menu::new("File")
      .command("file.print")
      .command("file.page_setup")
      .separator()
      .command("file.save_pdf"),
  ];
  let body: View = Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fill,
      height: Length::Fill,
      align: dovetail::Align::Stretch,
      ..Style::default()
    })
    .children([
      ui! { MenuBar { commands: commands, menus: menus } },
      ui! { PrintPreview { printing: printing } },
    ])
    .into();
  ui! {
    CommandScope {
      commands: commands,
      { body }
      PrintDialogs { printing: printing }
    }
  }
}

/// Writes a 100-page report, and says how long it took and how large it
/// is.
fn measure() -> ExitCode {
  use std::time::Instant;
  // 300 years of figures fill about a hundred A4 pages.
  let pages = ReportPages::new(300);
  let setup = PageSetup::default();
  let start = Instant::now();
  let doc = dovetail::print::render(&pages, &setup, "Long report");
  let drawn = start.elapsed();
  let start = Instant::now();
  let pdf = dovetail::print::write_pdf(&doc);
  let written = start.elapsed();
  let start = Instant::now();
  let first = dovetail::print::draw_page(&doc.pages[1], 96.0 / 72.0);
  let previewed = start.elapsed();
  println!(
    "printing: {} pages laid out and drawn in {drawn:.2?}; PDF written in {written:.2?}, {} bytes; one page previewed at 96 dpi ({}×{}) in {previewed:.2?}",
    doc.pages.len(),
    pdf.len(),
    first.width(),
    first.height(),
  );
  ExitCode::SUCCESS
}

/// Writes the report as a PDF and each page as a PNG of the preview, in
/// `dir`, for checks by hand.
fn pictures(dir: &std::path::Path) -> ExitCode {
  let pages = ReportPages::new(1);
  let doc =
    dovetail::print::render(&pages, &PageSetup::default(), "Quarterly report");
  let written = std::fs::create_dir_all(dir).and_then(|()| {
    std::fs::write(dir.join("report.pdf"), dovetail::print::write_pdf(&doc))?;
    for (i, page) in doc.pages.iter().enumerate() {
      let picture = dovetail::print::draw_page(page, 96.0 / 72.0);
      std::fs::write(
        dir.join(format!("page-{}.png", i + 1)),
        dovetail::image::encode_png(&picture),
      )?;
    }
    Ok(())
  });
  match written {
    Ok(()) => {
      println!(
        "printing: {} pages written to {}",
        doc.pages.len(),
        dir.display()
      );
      ExitCode::SUCCESS
    },
    Err(e) => {
      eprintln!("printing: {e}");
      ExitCode::FAILURE
    },
  }
}

/// A drawing on A4, on A3 on its side and on A5, each with a border half
/// an inch in from its edges and its paper's name.
fn drawings() -> PrintDocument {
  const PAPERS: [(Paper, Orientation); 3] = [
    (Paper::A4, Orientation::Portrait),
    (Paper::A3, Orientation::Landscape),
    (Paper::A5, Orientation::Portrait),
  ];
  let size = |page: usize| {
    let (paper, way) = PAPERS[page];
    PageSetup::new(paper).orientation(way).size()
  };
  let pages = DrawnPages::new(
    |_: &PageSetup| PAPERS.len(),
    move |page: usize, _: &PageSetup, canvas: &mut PageCanvas| {
      let ink = ThemeData::light().colors.on_surface;
      let (w, h) = size(page).into();
      let border = Rect::new(36.0, 36.0, w - 72.0, h - 72.0);
      canvas.stroke(rect_path(border), 2.0, ink);
      let name = PAPERS[page].0.name();
      canvas.text(&name, (54.0, 72.0), TextStyle::from(24.0), ink);
    },
  )
  .sizes(move |page, _| size(page));
  dovetail::print::render(&pages, &PageSetup::default(), "Drawings")
}

/// Prints without the dialog, on Windows and, to a file, on macOS.
fn print_to(args: &[String]) -> ExitCode {
  let arg = |name: &str| {
    args
      .iter()
      .position(|a| a == name)
      .and_then(|i| args.get(i + 1))
      .cloned()
  };
  let Some(printer) = arg("--print-to") else {
    return ExitCode::FAILURE;
  };
  let output = arg("--output").map(std::path::PathBuf::from);
  let setup = PageSetup::default();
  let doc = if args.iter().any(|a| a == "--drawings") {
    drawings()
  } else {
    dovetail::print::render(&ReportPages::new(1), &setup, "Quarterly report")
  };
  match dovetail::desktop::print_without_dialog(
    &printer,
    output.as_deref(),
    &doc,
  ) {
    Ok(outcome) => {
      println!("printing: sent to {printer}: {outcome:?}");
      ExitCode::SUCCESS
    },
    Err(e) => {
      eprintln!("printing: {e}");
      ExitCode::FAILURE
    },
  }
}

fn main() -> ExitCode {
  let args: Vec<String> = std::env::args().collect();
  if args.iter().any(|a| a == "--self-test") {
    return self_test::run();
  }
  if args.iter().any(|a| a == "--measure") {
    return measure();
  }
  if let Some(i) = args.iter().position(|a| a == "--pictures") {
    let dir = args
      .get(i + 1)
      .map_or("print-pictures", String::as_str);
    return pictures(std::path::Path::new(dir));
  }
  if args.iter().any(|a| a == "--print-to") {
    return print_to(&args);
  }
  match dovetail::run("Printing", ui! { App {} }) {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("printing: {e}");
      ExitCode::FAILURE
    },
  }
}
