//! M35 step 11: docked panels are flat by default, meeting at faint
//! lines, or islands, rounded and apart on a darker background, when the
//! theme turns them on; tabs
//! that are not chosen are quiet; only the focused panel's chosen tab has
//! the accent line; and splitters show only under the pointer.

extern crate dovetail_core as dovetail;

use std::time::Duration;

use dovetail::{Color, Corners, Role, Style, View, use_state};
use dovetail_docking::{
  Axis, Dock, DockArea, DockLayout, Node, PanelInfo, TabStack,
};
use dovetail_layout::Content;
use dovetail_macros::{component, ui};
use dovetail_testing::{Find, TestUi, role};
use dovetail_theme::{Theme, ThemeData};

fn data(islands: bool) -> ThemeData {
  let mut data = ThemeData::light();
  data.dock.islands = islands;
  data
}

/// Board beside Inspector, with Console behind Inspector.
#[component]
fn App(islands: bool) -> View {
  let dock = use_state(|| {
    Dock::new(
      vec![
        PanelInfo::new("board", "Board"),
        PanelInfo::new("inspector", "Inspector"),
        PanelInfo::new("console", "Console"),
      ],
      DockLayout::new(Node::split(
        Axis::Horizontal,
        vec![
          (0.5, Node::Tabs(TabStack::one("board"))),
          (0.5, Node::Tabs(TabStack::of(&["inspector", "console"]))),
        ],
      )),
      |id| View::text(id.to_string()),
    )
  })
  .get();
  ui! {
    Theme {
      data: data(islands),
      DockArea { dock: dock }
    }
  }
}

fn style(
  ui: &TestUi,
  search: Find,
) -> Style {
  let key = ui
    .find(search)
    .node()
    .key
    .clone()
    .expect("an element");
  ui.layout()
    .element(&key)
    .expect("laid out")
    .style
    .clone()
}

/// The radius of every tab bar.
fn bar_corners(ui: &TestUi) -> Vec<Corners> {
  let fill = ThemeData::light().tab_look().bar;
  ui.find_all(role(Role::TabList))
    .iter()
    .map(|tabs| {
      let key = tabs.node().key.clone().expect("an element");
      // The bar is round the tabs, and has the fill.
      ui.layout()
        .elements_round(&key)
        .iter()
        .filter_map(|k| ui.layout().element(k))
        .find(|e| e.style.background == fill)
        .expect("a bar round the tabs")
        .style
        .radius
    })
    .collect()
}

fn splitter() -> Find {
  role(Role::Splitter).label("Resize Board and Inspector")
}

fn tab(name: &str) -> Find {
  role(Role::Tab).label(name)
}

/// The accent lines drawn inside the tab `search` finds.
fn accent_lines(
  ui: &TestUi,
  search: Find,
) -> usize {
  let primary = ThemeData::light().colors.primary;
  let rect = ui.find(search).rect();
  ui.layout()
    .boxes()
    .iter()
    .filter(|b| {
      matches!(&b.content, Content::Element(e) if e.style.background == primary)
        && b.rect.height <= 2.0
        && b.rect.x >= rect.x - 0.01
        && b.rect.x + b.rect.width <= rect.x + rect.width + 0.01
        && b.rect.y >= rect.y - 0.01
        && b.rect.y + b.rect.height <= rect.y + rect.height + 0.01
    })
    .count()
}

#[test]
fn a_theme_can_make_panels_islands() {
  let theme = data(true);
  let look = theme.dock_look();
  assert!(look.islands);
  assert_ne!(look.background, look.panel, "islands stand on a background");
  let ui = TestUi::new(ui! { App { islands: true } });
  // Each tab bar is the rounded top of its island.
  assert_eq!(bar_corners(&ui), vec![Corners::top(theme.shapes.medium); 2]);
  // The islands are a gap apart, and the splitter is the gap.
  let split = ui.find(splitter()).rect();
  assert!((split.width - look.gap).abs() < 0.01, "{split:?}");
  assert_eq!(style(&ui, splitter()).background.a, 0.0, "hidden");
}

#[test]
fn the_dock_is_flat_by_default() {
  let theme = ThemeData::light();
  assert_eq!(theme, data(false), "flat unless asked");
  let look = theme.dock_look();
  assert!(!look.islands);
  assert_eq!(look.radius, 0.0);
  assert_eq!(look.background, look.panel);
  let ui = TestUi::new(ui! { App { islands: false } });
  assert_eq!(bar_corners(&ui), vec![Corners::ZERO; 2]);
  // The splitter draws a faint line down its middle.
  let split = ui.find(splitter()).rect();
  let line = ui
    .layout()
    .boxes()
    .iter()
    .find(|b| {
      matches!(&b.content, Content::Element(e) if e.style.background == look.line)
        && b.rect.width <= 1.0
        && b.rect.x >= split.x
        && b.rect.x <= split.x + split.width
    })
    .expect("a line in the splitter");
  assert!((line.rect.height - split.height).abs() < 0.01);
}

#[test]
fn tabs_are_quiet_and_only_the_focused_panel_has_the_accent_line() {
  let theme = ThemeData::light();
  let mut ui = TestUi::new(ui! { App { islands: false } });
  // The chosen tab is on the panel's fill; the others have none.
  let chosen = style(&ui, tab("Inspector"));
  assert_eq!(chosen.background, theme.dock_look().panel);
  assert_eq!(chosen.text_color, Some(theme.colors.on_surface));
  let other = style(&ui, tab("Console"));
  assert_eq!(other.background, Color::TRANSPARENT);
  assert_eq!(other.text_color, Some(theme.colors.on_surface_variant));
  // As tall as other controls.
  let height = ui.find(tab("Inspector")).rect().height;
  assert!((height - theme.sizes().control).abs() < 0.01, "{height}");
  // Nothing has focus: no accent line.
  assert_eq!(accent_lines(&ui, tab("Inspector")), 0);
  assert_eq!(accent_lines(&ui, tab("Board")), 0);
  ui.click(tab("Inspector"));
  assert_eq!(accent_lines(&ui, tab("Inspector")), 1);
  assert_eq!(accent_lines(&ui, tab("Board")), 0, "not focused");
  ui.click(tab("Board"));
  assert_eq!(accent_lines(&ui, tab("Board")), 1);
  assert_eq!(accent_lines(&ui, tab("Inspector")), 0);
}

#[test]
fn a_splitter_shows_under_the_pointer() {
  let mut ui = TestUi::new(ui! { App { islands: false } });
  ui.hover(splitter());
  ui.advance(Duration::from_secs(1));
  let lit = style(&ui, splitter()).background;
  assert_eq!(lit, ThemeData::light().colors.primary);
  ui.leave();
  ui.advance(Duration::from_secs(1));
  assert_eq!(style(&ui, splitter()).background.a, 0.0);
}
