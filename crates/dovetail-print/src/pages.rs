//! What an application prints: [`Pages`], and [`ViewPages`], which lays
//! out a view made with `ui!` on pages.

use std::cell::RefCell;
use std::rc::Rc;

use dovetail_core::{
  BuildContext, Color, Component, ComponentId, Size, Tree, View,
};
use dovetail_layout::{Content as Box, Layout, LayoutBox, Rect};

use crate::canvas::PageCanvas;
use crate::measure::PageMeasure;
use crate::page::{Page, PrintDocument};
use crate::setup::PageSetup;

/// What an application prints: how many pages there are for a page setup,
/// and the drawing of each.
///
/// The page count may change with the setup, as text flows onto more
/// pages.
///
/// A list of lines, as many to a page as fit inside its margins:
///
/// ```
/// use dovetail_layout::TextStyle;
/// use dovetail_print::{PageCanvas, PageSetup, Pages, Paper, render};
/// use dovetail_theme::ThemeData;
///
/// /// Lines of text, 20 points apart.
/// struct Lines(Vec<String>);
///
/// fn per_page(setup: &PageSetup) -> usize {
///   (setup.content().height / 20.0) as usize
/// }
///
/// impl Pages for Lines {
///   fn count(&self, setup: &PageSetup) -> usize {
///     self.0.len().div_ceil(per_page(setup))
///   }
///
///   fn draw(&self, index: usize, setup: &PageSetup, canvas: &mut PageCanvas) {
///     let (area, n) = (setup.content(), per_page(setup));
///     let ink = ThemeData::light().colors.on_surface;
///     for (i, line) in self.0.iter().skip(index * n).take(n).enumerate() {
///       let baseline = area.y + 20.0 * (i + 1) as f32;
///       canvas.text(line, (area.x, baseline), TextStyle::from(12.0), ink);
///     }
///   }
/// }
///
/// let lines = Lines((1..=100).map(|n| format!("Line {n}")).collect());
/// // A4 holds 38 lines inside its margins.
/// let a4 = PageSetup::new(Paper::A4);
/// assert_eq!(lines.count(&a4), 3);
/// assert_eq!(render(&lines, &a4, "Lines").pages.len(), 3);
/// ```
pub trait Pages {
  /// How many pages there are for `setup`.
  fn count(
    &self,
    setup: &PageSetup,
  ) -> usize;

  /// The width and height in points of page `index`, from 0, for `setup`:
  /// the setup's own size, unless the pages have sizes of their own, as
  /// drawings on A4 and A3 do.
  ///
  /// A PDF keeps each page's size. A printer uses the paper each page
  /// needs where it can, and otherwise makes the page smaller to fit,
  /// which [`PrintOutcome::Reduced`](crate::PrintOutcome::Reduced) tells.
  fn page_size(
    &self,
    index: usize,
    setup: &PageSetup,
  ) -> Size {
    let _ = index;
    setup.size()
  }

  /// Draws page `index`, from 0, for `setup` on `canvas`, which is the
  /// page's size. The margins are the application's to keep.
  fn draw(
    &self,
    index: usize,
    setup: &PageSetup,
    canvas: &mut PageCanvas,
  );

  /// What the pages show has changed: anything kept from drawing them
  /// before is dropped. Does nothing unless the pages keep something.
  fn changed(&self) {}

  /// A copy of the pages as they are now, for another thread to count and
  /// draw. Saving as PDF, and printing with `lp`, then draw them on their
  /// task's thread, so the window goes on working while they do, shows how
  /// far they have got, and can cancel (D0064).
  ///
  /// `None`, the default, has them drawn on the UI thread before the task
  /// starts. That suits pages that are quick to draw, and those that
  /// cannot leave the UI thread, such as [`ViewPages`].
  ///
  /// The copy holds what the pages show, not the signals it came from: it
  /// is taken on the UI thread, so read them here. Translate text here
  /// too, since the locale is not known on another thread.
  ///
  /// ```
  /// use dovetail_print::{PageCanvas, PageSetup, Pages};
  ///
  /// #[derive(Clone)]
  /// struct Drawing {
  ///   sheets: Vec<String>,
  /// }
  ///
  /// impl Pages for Drawing {
  ///   fn count(&self, _: &PageSetup) -> usize {
  ///     self.sheets.len()
  ///   }
  ///
  ///   fn draw(&self, index: usize, _: &PageSetup, canvas: &mut PageCanvas) {
  ///     // Draws `self.sheets[index]`, however long it takes.
  ///   }
  ///
  ///   fn for_task(&self) -> Option<Box<dyn Pages + Send>> {
  ///     Some(Box::new(self.clone()))
  ///   }
  /// }
  /// ```
  fn for_task(&self) -> Option<std::boxed::Box<dyn Pages + Send>> {
    None
  }
}

/// Every page of `pages` for `setup`, drawn, as a document titled `title`,
/// with no author.
pub fn render(
  pages: &dyn Pages,
  setup: &PageSetup,
  title: &str,
) -> PrintDocument {
  let pages = draw_pages(pages, setup, &mut |_, _| true).unwrap_or_default();
  PrintDocument {
    title: title.to_owned(),
    author: None,
    pages,
  }
}

/// Every page of `pages` for `setup`, drawn. `progress` is told how many
/// are drawn, from 0, and how many there are, and stops the drawing when it
/// returns false: `None` is then given.
pub(crate) fn draw_pages(
  pages: &dyn Pages,
  setup: &PageSetup,
  progress: &mut dyn FnMut(usize, usize) -> bool,
) -> Option<Vec<Page>> {
  let measure = PageMeasure::default();
  let count = pages.count(setup);
  let mut drawn = Vec::new();
  for i in 0..count {
    if !progress(i, count) {
      return None;
    }
    let size = pages.page_size(i, setup);
    let mut canvas = PageCanvas::with_measure(size, measure.clone());
    pages.draw(i, setup, &mut canvas);
    drawn.push(canvas.finish());
  }
  progress(count, count).then_some(drawn)
}

/// Pages from two functions: one that counts them, and one that draws
/// each.
///
/// A drawing on A4, then one on A3 on its side:
///
/// ```
/// use dovetail_print::{
///   DrawnPages, Orientation, PageCanvas, PageSetup, Paper, render,
/// };
///
/// let a3 = PageSetup::new(Paper::A3).orientation(Orientation::Landscape);
/// let pages = DrawnPages::new(
///   |_: &PageSetup| 2,
///   |_: usize, _: &PageSetup, _: &mut PageCanvas| {},
/// )
/// .sizes(move |page, setup| if page == 1 { a3.size() } else { setup.size() });
///
/// let a4 = PageSetup::new(Paper::A4);
/// let doc = render(&pages, &a4, "Drawings");
/// assert_eq!(doc.pages[0].size, a4.size());
/// assert_eq!(doc.pages[1].size, a3.size());
/// ```
pub struct DrawnPages<C, D> {
  count: C,
  draw: D,
  sizes: Option<std::boxed::Box<PageSizes>>,
}

/// Gives the size of each page, in points, for a page setup.
type PageSizes = dyn Fn(usize, &PageSetup) -> Size;

impl<C, D> std::fmt::Debug for DrawnPages<C, D> {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("DrawnPages")
      .finish_non_exhaustive()
  }
}

impl<C, D> DrawnPages<C, D>
where
  C: Fn(&PageSetup) -> usize,
  D: Fn(usize, &PageSetup, &mut PageCanvas),
{
  /// Pages that `count` counts and `draw` draws.
  pub fn new(
    count: C,
    draw: D,
  ) -> DrawnPages<C, D> {
    DrawnPages { count, draw, sizes: None }
  }

  /// The same, where `sizes` gives each page's width and height in points
  /// (see [`Pages::page_size`]).
  pub fn sizes(
    mut self,
    sizes: impl Fn(usize, &PageSetup) -> Size + 'static,
  ) -> DrawnPages<C, D> {
    self.sizes = Some(std::boxed::Box::new(sizes));
    self
  }
}

impl<C, D> Pages for DrawnPages<C, D>
where
  C: Fn(&PageSetup) -> usize,
  D: Fn(usize, &PageSetup, &mut PageCanvas),
{
  fn count(
    &self,
    setup: &PageSetup,
  ) -> usize {
    (self.count)(setup)
  }

  fn page_size(
    &self,
    index: usize,
    setup: &PageSetup,
  ) -> Size {
    match &self.sizes {
      Some(sizes) => sizes(index, setup),
      None => setup.size(),
    }
  }

  fn draw(
    &self,
    index: usize,
    setup: &PageSetup,
    canvas: &mut PageCanvas,
  ) {
    (self.draw)(index, setup, canvas);
  }
}

/// The height a view is first laid out in, to find how tall it is.
const TALL: f32 = 1.0e6;

/// Holds the function that makes the view, so the tree can build it.
#[derive(Clone)]
struct Maker(Rc<dyn Fn() -> View>);

impl PartialEq for Maker {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    Rc::ptr_eq(&self.0, &other.0)
  }
}

/// The component at the root of a printed view.
struct PrintedView;

impl Component for PrintedView {
  type Props = Maker;

  fn build(
    props: &Maker,
    _: &mut BuildContext<'_>,
  ) -> View {
    (props.0)()
  }
}

/// A view laid out for one page setup.
struct Laid {
  setup: PageSetup,
  boxes: Vec<LayoutBox>,
  /// Where each page starts, from the top of the view.
  tops: Vec<f32>,
  /// How tall the view is.
  height: f32,
}

/// What [`ViewPages`] draws after each page: the canvas, the page's
/// number from 0, how many pages there are, and the setup.
pub type Decoration = dyn Fn(&mut PageCanvas, usize, usize, &PageSetup);

/// A view made with `ui!`, laid out at the width inside the page's
/// margins and drawn on as many pages as it needs, as it shows on the
/// screen: backgrounds, borders, rounded corners, styled text with its
/// underlines and links, and pictures.
///
/// A tall view is split between lines of text and above pictures, so
/// neither is cut in two. A GPU canvas inside it is left blank: draw such
/// pages with a [`PageCanvas`] instead.
///
/// The view is built in a tree of its own, with the light theme unless it
/// brings a theme of its own, or [`ViewPages::within`] names a component
/// whose context it sees.
///
/// A report too long for one page, with a page number under each:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Element, ElementKind, View};
/// use dovetail_layout::TextStyle;
/// use dovetail_macros::{component, ui};
/// use dovetail_print::{PageSetup, Pages, Paper, ViewPages};
/// use dovetail_theme::ThemeData;
///
/// #[component]
/// fn Report(rows: usize) -> View {
///   let rows = (1..=rows).map(|i| View::text(format!("Row {i}")));
///   Element::new(ElementKind::Column).children(rows).into()
/// }
///
/// let pages = ViewPages::new(|| ui! { Report { rows: 200 } }).decorate(
///   |canvas, page, count, setup| {
///     let ink = ThemeData::light().colors.on_surface_variant;
///     let at = (setup.margins.left, setup.size().height - 18.0);
///     let text = format!("Page {} of {count}", page + 1);
///     canvas.text(&text, at, TextStyle::from(9.0), ink);
///   },
/// );
/// assert!(pages.count(&PageSetup::new(Paper::A4)) > 1);
/// ```
pub struct ViewPages {
  make: Maker,
  outer: Option<ComponentId>,
  decorate: Option<Rc<Decoration>>,
  measure: PageMeasure,
  laid: RefCell<Option<Rc<Laid>>>,
}

impl std::fmt::Debug for ViewPages {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("ViewPages")
      .field("outer", &self.outer)
      .finish_non_exhaustive()
  }
}

impl ViewPages {
  /// Pages showing the view that `make` makes. It is called again for
  /// each page setup.
  pub fn new(make: impl Fn() -> View + 'static) -> ViewPages {
    ViewPages {
      make: Maker(Rc::new(make)),
      outer: None,
      decorate: None,
      measure: PageMeasure::default(),
      laid: RefCell::new(None),
    }
  }

  /// Builds the view as if it were inside `outer`, so it sees the values
  /// `outer` provides, such as a theme.
  pub fn within(
    mut self,
    outer: Option<ComponentId>,
  ) -> ViewPages {
    self.outer = outer;
    self
  }

  /// Draws more on each page after the view, such as a page number in the
  /// margin.
  pub fn decorate(
    mut self,
    decorate: impl Fn(&mut PageCanvas, usize, usize, &PageSetup) + 'static,
  ) -> ViewPages {
    self.decorate = Some(Rc::new(decorate));
    self
  }

  fn laid(
    &self,
    setup: &PageSetup,
  ) -> Rc<Laid> {
    if let Some(laid) = &*self.laid.borrow()
      && laid.setup == *setup
    {
      return Rc::clone(laid);
    }
    let laid = Rc::new(self.lay_out(setup));
    *self.laid.borrow_mut() = Some(Rc::clone(&laid));
    laid
  }

  fn lay_out(
    &self,
    setup: &PageSetup,
  ) -> Laid {
    let content = setup.content();
    let mut tree = Tree::new();
    tree.mount_within(
      View::component::<PrintedView>(self.make.clone()),
      self.outer,
    );
    let mut layout = Layout::new();
    layout.update(&tree, content.width, TALL, &self.measure);
    // As tall as what is inside it: boxes that only fill the space offered
    // do not count.
    let height = layout
      .boxes()
      .iter()
      .skip(1)
      .filter(|b| b.rect.height < TALL / 2.0)
      .map(|b| b.rect.y + b.rect.height)
      .fold(0.0f32, f32::max)
      .max(1.0);
    layout.update(&tree, content.width, height, &self.measure);
    let boxes = layout.boxes().to_vec();
    let tops = page_tops(&boxes, height, content.height);
    Laid { setup: *setup, boxes, tops, height }
  }
}

/// Where each page starts, from the top of a view `height` tall, for pages
/// `page` tall. A page ends above any line of text, picture or box with
/// nothing in it that would be cut, unless it is taller than a page.
fn page_tops(
  boxes: &[LayoutBox],
  height: f32,
  page: f32,
) -> Vec<f32> {
  let mut whole: Vec<(f32, f32)> = Vec::new();
  for b in boxes {
    match &b.content {
      Box::Text { .. } => {
        if let Some(lines) = &b.lines {
          for l in &lines.lines {
            let top = b.rect.y + l.y;
            whole.push((top, top + l.height));
          }
        }
      },
      Box::Picture { .. } => whole.push((b.rect.y, b.rect.y + b.rect.height)),
      Box::Element(_) if b.children.is_empty() => {
        whole.push((b.rect.y, b.rect.y + b.rect.height));
      },
      Box::Element(_) => {},
    }
  }
  whole.retain(|(a, b)| b - a <= page);
  let mut tops = vec![0.0];
  let mut top = 0.0;
  while top + page < height - 0.5 {
    let mut cut = top + page;
    loop {
      let moved = whole
        .iter()
        .filter(|&&(a, b)| a < cut - 0.01 && b > cut + 0.01 && a > top + 0.01)
        .map(|&(a, _)| a)
        .fold(cut, f32::min);
      if moved >= cut {
        break;
      }
      cut = moved;
    }
    tops.push(cut);
    top = cut;
  }
  tops
}

impl Pages for ViewPages {
  /// Lays the view out again on the next count or drawing.
  fn changed(&self) {
    self.laid.borrow_mut().take();
  }

  fn count(
    &self,
    setup: &PageSetup,
  ) -> usize {
    self.laid(setup).tops.len()
  }

  fn draw(
    &self,
    index: usize,
    setup: &PageSetup,
    canvas: &mut PageCanvas,
  ) {
    let laid = self.laid(setup);
    let Some(&top) = laid.tops.get(index) else {
      return;
    };
    let bottom = laid
      .tops
      .get(index + 1)
      .copied()
      .unwrap_or(laid.height);
    let content = setup.content();
    canvas.save();
    canvas.clip_rect(Rect::new(
      content.x,
      content.y,
      content.width,
      bottom - top,
    ));
    canvas.translate(content.x, content.y - top);
    let shown = Rect::new(f32::MIN / 4.0, top, f32::MAX / 2.0, bottom - top);
    let all = Rect::new(0.0, 0.0, content.width, laid.height);
    for b in &laid.boxes {
      if !overlaps(b.rect, shown) && !matches!(b.content, Box::Text { .. }) {
        continue;
      }
      let clipped = !contains(b.clip, b.rect) && !contains(b.clip, all);
      if clipped {
        canvas.save();
        canvas.clip_rect(b.clip);
      }
      draw_box(canvas, b, shown);
      if clipped {
        canvas.restore();
      }
    }
    canvas.restore();
    if let Some(decorate) = &self.decorate {
      decorate(canvas, index, laid.tops.len(), setup);
    }
  }
}

fn overlaps(
  a: Rect,
  b: Rect,
) -> bool {
  a.x < b.x + b.width
    && b.x < a.x + a.width
    && a.y < b.y + b.height
    && b.y < a.y + a.height
}

fn contains(
  outer: Rect,
  inner: Rect,
) -> bool {
  outer.x <= inner.x + 0.01
    && outer.y <= inner.y + 0.01
    && outer.x + outer.width >= inner.x + inner.width - 0.01
    && outer.y + outer.height >= inner.y + inner.height - 0.01
}

fn faded(
  c: Color,
  opacity: f32,
) -> Color {
  let mut c = c;
  c.a *= opacity;
  c
}

thread_local! {
  /// A warning about GPU canvases has been given.
  static WARNED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Draws one box, as the painter draws it on the screen, in points.
fn draw_box(
  canvas: &mut PageCanvas,
  b: &LayoutBox,
  shown: Rect,
) {
  if b.opacity <= 0.0 {
    return;
  }
  match &b.content {
    Box::Element(e) => {
      let s = &e.style;
      let border = (s.border.width > 0.0 && s.border.color.a > 0.0)
        .then(|| (s.border.width, faded(s.border.color, b.opacity)));
      if s.background.a > 0.0 || border.is_some() {
        // Corners as shown, mirrored right to left. Shadows are left
        // out: paper has no layers (D0042).
        let radius = if b.direction.is_right_to_left() {
          s.radius.mirrored()
        } else {
          s.radius
        };
        canvas.rounded_rect(
          b.rect,
          radius,
          faded(s.background, b.opacity),
          border,
        );
      }
      if e.canvas.is_some() && cfg!(debug_assertions) && !WARNED.replace(true) {
        dovetail::warning!(
          "print",
          "a GPU canvas cannot be printed and is left blank; \
           draw its pages with a PageCanvas instead"
        );
      }
    },
    Box::Picture { picture, color, .. } => {
      canvas.picture(picture, b.rect, *color, b.opacity);
    },
    Box::Text { text, color, .. } => {
      let Some(lines) = &b.lines else {
        return;
      };
      let measure = canvas.measure().clone();
      for line in &lines.lines {
        let top = b.rect.y + line.y;
        if top + line.height <= shown.y || top >= shown.y + shown.height {
          continue;
        }
        let baseline = top + line.ascent;
        if let Some(m) = &line.marker {
          let fonts = measure.fonts_for(m.style);
          canvas.shaped(
            &fonts,
            &m.text,
            m.style.size,
            (b.rect.x + m.x, baseline),
            faded(m.color.unwrap_or(*color), b.opacity),
          );
        }
        for piece in &line.pieces {
          let ink = faded(piece.look.color.unwrap_or(*color), b.opacity);
          let left = b.rect.x + piece.x;
          if let Some(bg) = piece.look.background {
            canvas.fill_rect(
              Rect::new(left, top, piece.width, line.height),
              faded(bg, b.opacity),
            );
          }
          let Some(run) = text.get(piece.range.clone()) else {
            continue;
          };
          let fonts = measure.fonts_for(piece.style);
          canvas.shaped(&fonts, run, piece.style.size, (left, baseline), ink);
          let size = piece.style.size;
          let thickness = (size / 14.0).max(0.5);
          if piece.look.underline {
            canvas.fill_rect(
              Rect::new(left, baseline + size * 0.1, piece.width, thickness),
              ink,
            );
          }
          if piece.look.strikethrough {
            canvas.fill_rect(
              Rect::new(left, baseline - size * 0.3, piece.width, thickness),
              ink,
            );
          }
          if let Some(url) = &piece.look.link {
            canvas.link(
              Rect::new(left, top, piece.width, line.height),
              url.to_string(),
            );
          }
        }
      }
    },
  }
}
