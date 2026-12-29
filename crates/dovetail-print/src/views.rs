//! The views: printing's questions and Dovetail's own dialogs, and the
//! print preview.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use dovetail::{
  Align, Border, Callback, Edges, Element, ElementKind, Justify, KeyCode,
  KeyHandler, Length, NamedKey, Role, Size, Style, View, monitors, use_state,
};
use dovetail_controls::{
  Button, Dialog, DialogButton, NumberField, ProgressBar, RadioGroup, Select,
};
use dovetail_image::Bitmap;
use dovetail_locale::tr;
use dovetail_macros::{component, ui};
use dovetail_theme::theme;

use crate::canvas::PageCanvas;
use crate::error::PrintError;
use crate::preview::draw_page;
use crate::printing::{PrintQuestion, Printing};
use crate::setup::{Margins, Orientation, PageSetup, Paper};

/// Logical pixels in a point at 100%: 96 to an inch, against 72.
const PIXELS_PER_POINT: f32 = 96.0 / 72.0;

/// The zoom steps, as shares of the page's real size.
const ZOOMS: [f32; 9] = [
  0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0,
];

fn paper_choice(setup: PageSetup) -> (Vec<String>, usize) {
  let mut names: Vec<String> = Paper::NAMED.iter().map(|p| p.name()).collect();
  let chosen = match Paper::NAMED
    .iter()
    .position(|p| *p == setup.paper)
  {
    Some(i) => i,
    None => {
      names.push(setup.paper.name());
      names.len() - 1
    },
  };
  (names, chosen)
}

fn orientation_index(o: Orientation) -> usize {
  match o {
    Orientation::Portrait => 0,
    Orientation::Landscape => 1,
  }
}

/// The fields for the paper and its orientation, changing `setup` through
/// `set`.
fn setup_fields(
  setup: PageSetup,
  set: Rc<dyn Fn(PageSetup)>,
) -> Vec<View> {
  let (papers, paper) = paper_choice(setup);
  let set_paper = Rc::clone(&set);
  let set_turn = Rc::clone(&set);
  vec![
    ui! {
      Select {
        options: papers,
        selected: Some(paper),
        label: tr!("paper"),
        on_change: move |i: usize| {
          if let Some(&p) = Paper::NAMED.get(i) {
            set_paper(PageSetup { paper: p, ..setup });
          }
        },
      }
    },
    ui! {
      RadioGroup {
        options: vec![tr!("portrait"), tr!("landscape")],
        selected: Some(orientation_index(setup.orientation)),
        label: tr!("orientation"),
        across: true,
        on_change: move |i: usize| {
          let orientation = if i == 0 { Orientation::Portrait } else { Orientation::Landscape };
          set_turn(PageSetup { orientation, ..setup });
        },
      }
    },
  ]
}

/// The message for `error`'s kind in the locale, and the error's own text,
/// which is English, for below it where it says more.
fn error_text(error: &PrintError) -> (String, Option<String>) {
  let message = match error {
    PrintError::NoPrinter => return (tr!("error-no-printer"), None),
    PrintError::NoFileDialog => return (tr!("error-no-file-dialog"), None),
    PrintError::Save { path, .. } => {
      tr!("error-save", file = path.display().to_string())
    },
    PrintError::Io(_) => tr!("error-write"),
    PrintError::System(_) => tr!("error-system"),
    PrintError::Panicked(_) => tr!("error-panicked"),
  };
  (message, Some(error.to_string()))
}

fn column(children: Vec<View>) -> View {
  Element::new(ElementKind::Column)
    .style(Style {
      gap: theme().spacing.of(2.0),
      ..Style::default()
    })
    .children(children)
    .into()
}

/// Shows printing's questions, Dovetail's own print dialog and page setup
/// where the system has none, and the progress of saving or printing.
/// Put it in the window, over its content.
#[component]
pub fn PrintDialogs(printing: Printing) -> View {
  let close = move || printing.set_question(None);
  let question = match printing.question() {
    Some(PrintQuestion::Failed(error)) => {
      let (message, details) = error_text(&error);
      let details = details.map(|text| -> View {
        let t = theme();
        Element::new(ElementKind::Box)
          .style(Style {
            font_size: Some(t.text.body_small.size),
            text_color: Some(t.colors.on_surface_variant),
            wrap: Some(true),
            ..Style::default()
          })
          .children([View::text(text)])
          .into()
      });
      ui! {
        Dialog {
          title: tr!("could-not-print"),
          message: message,
          content: details,
          buttons: vec![DialogButton::new(tr!("ok"), close)],
          on_cancel: move |()| close(),
        }
      }
    },
    Some(PrintQuestion::Print { printers, chosen, copies, setup }) => {
      let ask = {
        let printers = printers.clone();
        move |chosen: usize, copies: u32, setup: PageSetup| {
          printing.set_question(Some(PrintQuestion::Print {
            printers: printers.clone(),
            chosen,
            copies,
            setup,
          }));
        }
      };
      let ask = Rc::new(ask);
      let (a, b, c) = (Rc::clone(&ask), Rc::clone(&ask), Rc::clone(&ask));
      let mut fields = vec![
        ui! {
          Select {
            options: printers.clone(),
            selected: Some(chosen),
            label: tr!("printer"),
            on_change: move |i: usize| a(i, copies, setup),
          }
        },
        ui! {
          NumberField {
            value: copies as f32,
            min: 1.0,
            max: 999.0,
            label: tr!("copies"),
            on_change: move |v: f32| b(chosen, v.round().max(1.0) as u32, setup),
          }
        },
      ];
      fields
        .extend(setup_fields(setup, Rc::new(move |s| c(chosen, copies, s))));
      let printer = printers.get(chosen).cloned().unwrap_or_default();
      ui! {
        Dialog {
          title: tr!("print-title"),
          content: Some(column(fields)),
          buttons: vec![
            DialogButton::new(tr!("print-button"), move || {
              printing.print_with_lp(printer.clone(), copies, setup);
            }),
            DialogButton::new(tr!("cancel"), close),
          ],
          on_cancel: move |()| close(),
        }
      }
    },
    Some(PrintQuestion::PageSetup(setup)) => {
      let set: Rc<dyn Fn(PageSetup)> = Rc::new(move |s| {
        printing.set_question(Some(PrintQuestion::PageSetup(s)));
      });
      let mut fields = setup_fields(setup, Rc::clone(&set));
      // Margins in inches where the locale measures paper in them.
      let field = if dovetail_locale::uses_inches(
        dovetail_locale::format_locale(),
      ) {
        let margin = setup.margins.top / crate::setup::POINTS_PER_INCH;
        ui! {
          NumberField {
            value: (margin * 20.0).round() / 20.0,
            min: 0.0,
            max: 2.0,
            step: 0.05,
            decimals: 2,
            label: tr!("margins-in"),
            on_change: move |v: f32| {
              set(setup.margins(Margins::all(v * crate::setup::POINTS_PER_INCH)));
            },
          }
        }
      } else {
        let margin = setup.margins.top * 25.4 / 72.0;
        ui! {
          NumberField {
            value: margin.round(),
            min: 0.0,
            max: 50.0,
            label: tr!("margins-mm"),
            on_change: move |v: f32| {
              set(setup.margins(Margins::all(crate::setup::mm(v))));
            },
          }
        }
      };
      fields.push(field);
      ui! {
        Dialog {
          title: tr!("page-setup-title"),
          content: Some(column(fields)),
          buttons: vec![
            DialogButton::new(tr!("ok"), move || {
              printing.set_setup(setup);
              printing.set_question(None);
            }),
            DialogButton::new(tr!("cancel"), close),
          ],
          on_cancel: move |()| close(),
        }
      }
    },
    None => View::Empty,
  };
  let busy = match printing.busy() {
    Some((what, progress)) => {
      let fraction = progress.as_ref().and_then(|p| p.fraction);
      let message = progress.map(|p| p.message).unwrap_or_default();
      let content = column(vec![
        ui! { ProgressBar { value: fraction, width: 320.0, label: what.clone() } },
        Element::new(ElementKind::Box)
          .style(Style { wrap: Some(true), ..Style::default() })
          .children([View::text(message)])
          .into(),
      ]);
      ui! {
        Dialog {
          title: what,
          content: Some(content),
          buttons: vec![DialogButton::new(tr!("cancel"), move || printing.cancel())],
          on_cancel: move |()| printing.cancel(),
        }
      }
    },
    None => View::Empty,
  };
  View::fragment([question, busy])
}

/// Pages drawn for the preview, kept while they do not change.
#[derive(Default)]
struct Drawn {
  /// The version, zoom and scale they were drawn for.
  key: (u64, u32, u32),
  pages: HashMap<usize, Bitmap>,
}

/// Shows the pages of `printing` as they will print: one page, or two side
/// by side, at a zoom, with buttons to move between pages and zoom.
///
/// Page Up and Page Down move between pages, Home and End go to the first
/// and last, and the command key with + and - zooms. Each page is an image
/// labelled with its number, for assistive tools.
#[component]
pub fn PrintPreview(
  printing: Printing,
  #[prop(default)] two_pages: bool,
) -> View {
  let t = theme();
  let page = use_state(|| 0usize);
  let two = use_state(move || two_pages);
  let zoom = use_state(|| 3usize);
  let drawn = use_state(|| Rc::new(RefCell::new(Drawn::default()))).get();

  let version = printing.version();
  let setup = printing.setup();
  let pages = printing.pages();
  let count = pages.count(&setup);
  let showing_two = two.get();
  let step = if showing_two { 2 } else { 1 };
  let first = page.get().min(count.saturating_sub(1));
  let z = ZOOMS[zoom.get().min(ZOOMS.len() - 1)];
  let density = monitors()
    .iter()
    .map(|m| m.scale)
    .fold(1.0f32, f32::max);
  let scale = z * PIXELS_PER_POINT * density;

  // Draw the pages in sight, keeping those drawn already.
  let shown: Vec<usize> = (first..(first + step).min(count)).collect();
  let mut views = Vec::new();
  {
    let mut d = drawn.borrow_mut();
    let key = (version, z.to_bits(), density.to_bits());
    if d.key != key {
      *d = Drawn { key, pages: HashMap::new() };
    }
    for &i in &shown {
      let size = pages.page_size(i, &setup);
      let bitmap = d
        .pages
        .entry(i)
        .or_insert_with(|| {
          let mut canvas = PageCanvas::new(size);
          pages.draw(i, &setup, &mut canvas);
          Bitmap::from_rgba(draw_page(&canvas.finish(), scale))
        })
        .clone();
      let Size { width: w, height: h } = size;
      let picture = bitmap
        .picture_at(density)
        .sized(w * z * PIXELS_PER_POINT, h * z * PIXELS_PER_POINT)
        .label(tr!("preview-page", page = i + 1, count = count));
      views.push(
        Element::new(ElementKind::Box)
          .style(Style {
            border: Border {
              width: 1.0,
              color: t.colors.outline_variant,
            },
            ..Style::default()
          })
          .children([View::Picture(picture)])
          .into(),
      );
    }
  }

  let go = move |to: usize| page.set(to.min(count.saturating_sub(1)));
  let back = move || go(first.saturating_sub(step));
  let on = move || {
    if first + step < count {
      go(first + step);
    }
  };
  let zoom_by = move |by: isize| {
    let next = (zoom.get() as isize + by).clamp(0, ZOOMS.len() as isize - 1);
    zoom.set(next as usize);
  };
  let keys = KeyHandler::new(move |event| {
    let command = event.modifiers.command();
    match &event.key {
      KeyCode::Named(NamedKey::PageUp) => back(),
      KeyCode::Named(NamedKey::PageDown) => on(),
      KeyCode::Named(NamedKey::Home) => go(0),
      KeyCode::Named(NamedKey::End) => go(count.saturating_sub(1)),
      KeyCode::Character(c) if command && (c == "+" || c == "=") => zoom_by(1),
      KeyCode::Character(c) if command && c == "-" => zoom_by(-1),
      _ => return false,
    }
    true
  });

  let label = if count == 0 {
    tr!("preview-no-pages")
  } else if shown.len() == 2 {
    tr!(
      "preview-two-pages",
      first = first + 1,
      second = first + 2,
      count = count
    )
  } else {
    tr!("preview-page", page = first + 1, count = count)
  };
  let bar: View = Element::new(ElementKind::Row)
    .style(Style {
      gap: t.spacing.of(2.0),
      align: Align::Center,
      width: Length::Fill,
      padding: Edges::all(t.spacing.of(2.0)),
      ..Style::default()
    })
    .role(Role::Toolbar)
    .label(tr!("preview"))
    .children([
      ui! { Button { text: tr!("previous"), enabled: first > 0, on_click: move |()| back() } },
      View::text(label),
      ui! { Button { text: tr!("next"), enabled: first + step < count, on_click: move |()| on() } },
      ui! {
        Button {
          text: if showing_two { tr!("one-page") } else { tr!("two-pages") },
          on_click: move |()| two.set(!showing_two),
        }
      },
      ui! { Button { text: tr!("zoom-out"), enabled: zoom.get() > 0, on_click: move |()| zoom_by(-1) } },
      View::text(dovetail_locale::NumberFormat::current().percent(f64::from(z), 0)),
      ui! {
        Button {
          text: tr!("zoom-in"),
          enabled: zoom.get() + 1 < ZOOMS.len(),
          on_click: move |()| zoom_by(1),
        }
      },
    ])
    .into();
  let sheet: View = Element::new(ElementKind::Row)
    .style(Style {
      gap: t.spacing.of(4.0),
      padding: Edges::all(t.spacing.of(4.0)),
      justify: Justify::Center,
      align: Align::Start,
      ..Style::default()
    })
    .children(views)
    .into();
  let area: View = Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fill,
      grow: 1.0,
      scroll: true,
      scrollbars: true,
      align: Align::Center,
      background: t.colors.surface_container,
      ..Style::default()
    })
    .children([sheet])
    .into();
  Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fill,
      height: Length::Fill,
      align: Align::Stretch,
      ..Style::default()
    })
    .role(Role::Group)
    .label(tr!("preview"))
    .focusable(true)
    .on_key(keys)
    .on_press(Callback::new(|()| {}))
    .children([bar, area])
    .into()
}
