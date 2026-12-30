//! Open menus and their submenus (D0060): how they are drawn, and how the
//! pointer and the keys move through them. A menu bar's menus and context
//! menus share this.

use std::time::Duration;

use dovetail::{
  Align, Callback, Color, Edges, Element, ElementKind, KeyCode, KeyEvent,
  KeyHandler, Layer, Length, NamedKey, Role, Signal, Style, Task, View,
  use_state,
};
use dovetail_theme::{Elevation, theme};

use crate::commands::{CommandInfo, Commands};
use crate::views::{
  Menu, MenuItem, bar_colour, expand, has_marks, item_row, menu_background,
  quiet, raised,
};

/// How long the pointer rests on an item before its submenu opens, or
/// another item's closes. The pointer can so cross other items on its way
/// into an open submenu.
pub(crate) const SUBMENU_DELAY: Duration = Duration::from_millis(250);

/// Where the user is in an open menu.
#[derive(Clone, Debug, Default, PartialEq)]
struct Place {
  /// The open submenus, outermost first: each one's position among the
  /// items of the menu that holds it.
  open: Vec<usize>,
  /// The menu the keys move in: 0 for the menu itself, 1 for the first
  /// open submenu, and so on.
  level: usize,
  /// The highlighted item of that menu.
  lit: Option<usize>,
}

impl Place {
  /// The highlighted item of the menu at `level`: the one the keys are on,
  /// or the one whose submenu they are in.
  fn lit_at(
    &self,
    level: usize,
  ) -> Option<usize> {
    if level == self.level {
      self.lit
    } else if level < self.level {
      self.open.get(level).copied()
    } else {
      None
    }
  }
}

/// The state of one open menu and its submenus.
#[derive(Clone, Copy)]
pub(crate) struct OpenMenu {
  place: Signal<Place>,
  /// What the pointer resting on an item will do, and the level it is at.
  resting: Signal<Option<(Task, usize)>>,
}

/// What an open menu is drawn from, the same for each of its submenus.
#[derive(Clone)]
pub(crate) struct Drawn {
  pub(crate) commands: Commands,
  pub(crate) state: OpenMenu,
  /// Closes the whole menu.
  pub(crate) close: Callback<()>,
}

/// The positions of the items that can be chosen now, or opened.
fn choosable(
  commands: Commands,
  items: &[MenuItem],
) -> Vec<usize> {
  items
    .iter()
    .enumerate()
    .filter(|(_, item)| item.can_choose(commands))
    .map(|(i, _)| i)
    .collect()
}

/// The items of the submenu reached from `items` by `path`, with their
/// lists made, or `None` when there is no such submenu any more.
fn items_at(
  items: &[MenuItem],
  path: &[usize],
) -> Option<Vec<MenuItem>> {
  let mut items = expand(items);
  for &i in path {
    match items.get(i) {
      Some(MenuItem::Submenu(menu)) => items = expand(&menu.items),
      _ => return None,
    }
  }
  Some(items)
}

impl OpenMenu {
  /// The state of a menu, made while its component builds.
  pub(crate) fn new() -> OpenMenu {
    OpenMenu {
      place: use_state(Place::default),
      resting: use_state(|| None),
    }
  }

  /// Starts again as the menu opens, with no submenu open: nothing is
  /// highlighted, or the first item that can be chosen.
  pub(crate) fn start(
    self,
    commands: Commands,
    first_of: Option<&Menu>,
  ) {
    self.stop_resting();
    let lit = first_of.and_then(|menu| {
      choosable(commands, &expand(&menu.items))
        .first()
        .copied()
    });
    self.place.set(Place { lit, ..Place::default() });
  }

  fn stop_resting(self) {
    if let Some((task, _)) = self.resting.get() {
      task.cancel();
      self.resting.set(None);
    }
  }

  /// The pointer came onto item `i` of the menu at `level`, which `lights`
  /// when it can be chosen. It is highlighted at once. If it rests there,
  /// its submenu opens and any other at that level closes.
  fn point_at(
    self,
    level: usize,
    i: usize,
    lights: bool,
    submenu: bool,
  ) {
    self.stop_resting();
    let lit = lights.then_some(i);
    let open = self.place.map(|p| p.open.get(level).copied());
    self.place.update(|p| {
      p.level = level;
      p.lit = lit;
    });
    // Its own submenu is open already, or there is nothing to change.
    if open == Some(i) || (open.is_none() && !submenu) {
      return;
    }
    let task = Task::after(
      SUBMENU_DELAY,
      Callback::new(move |()| {
        self.resting.set(None);
        self.place.update(|p| {
          p.open.truncate(level);
          if submenu {
            p.open.push(i);
          }
        });
      }),
    );
    self.resting.set(Some((task, level)));
  }

  /// The pointer came into the open submenu at `level`: what it passed
  /// over on the way there no longer closes it.
  fn point_inside(
    self,
    level: usize,
  ) {
    if self
      .resting
      .map(|r| r.as_ref().is_some_and(|(_, at)| *at < level))
    {
      self.stop_resting();
    }
  }

  /// Opens the submenu at `i` of the menu at `level`, with its first item
  /// that can be chosen highlighted.
  fn enter(
    self,
    commands: Commands,
    level: usize,
    i: usize,
    submenu: &Menu,
  ) {
    self.stop_resting();
    let first = choosable(commands, &expand(&submenu.items))
      .first()
      .copied();
    self.place.update(|p| {
      p.open.truncate(level);
      p.open.push(i);
      p.level = level + 1;
      p.lit = first;
    });
  }
}

impl Drawn {
  /// The keys in an open menu of `items`: Up, Down, Home and End move, the
  /// arrow after a submenu's name opens it and the other closes it, Enter
  /// or Space chooses, Escape closes the innermost menu, and Tab all of
  /// them. False for a key it does not use, such as an arrow with no
  /// submenu to open or close. `event` is mirrored already, so Right
  /// always opens.
  pub(crate) fn key(
    &self,
    items: &[MenuItem],
    event: &KeyEvent,
  ) -> bool {
    let KeyCode::Named(key) = &event.key else {
      return false;
    };
    let (commands, state) = (self.commands, self.state);
    let mut place = state.place.get();
    let path = &place.open[..place.level.min(place.open.len())];
    // The items may have changed since the submenu opened.
    let Some(items) = items_at(items, path) else {
      state.start(commands, None);
      return true;
    };
    let can = choosable(commands, &items);
    let at = place
      .lit
      .and_then(|l| can.iter().position(|&i| i == l));
    let lit = at.map(|p| (can[p], &items[can[p]]));
    let count = can.len();
    let moved = match key {
      NamedKey::ArrowDown => at.map_or(0, |p| (p + 1) % count),
      NamedKey::ArrowUp => {
        at.map_or(count.saturating_sub(1), |p| (p + count - 1) % count)
      },
      NamedKey::Home => 0,
      NamedKey::End => count.saturating_sub(1),
      NamedKey::ArrowRight => {
        let Some((i, MenuItem::Submenu(menu))) = lit else {
          return false;
        };
        state.enter(commands, place.level, i, menu);
        return true;
      },
      NamedKey::ArrowLeft if place.level == 0 => return false,
      NamedKey::ArrowLeft | NamedKey::Escape => {
        // Left goes out of the menu the keys are in; Escape closes the
        // innermost one, which the pointer may have opened further in.
        if *key == NamedKey::ArrowLeft {
          place.open.truncate(place.level);
        }
        let Some(from) = place.open.pop() else {
          self.close.call(());
          return true;
        };
        // The keys go back to the item the submenu belongs to, unless they
        // were outside it already.
        if place.level > place.open.len() {
          place.level = place.open.len();
          place.lit = Some(from);
        }
        state.stop_resting();
        state.place.set(place);
        return true;
      },
      NamedKey::Tab => {
        self.close.call(());
        return true;
      },
      NamedKey::Enter | NamedKey::Space => {
        match lit {
          Some((i, MenuItem::Submenu(menu))) => {
            state.enter(commands, place.level, i, menu);
          },
          Some((_, item)) => {
            self.close.call(());
            item.choose(commands);
          },
          None => {},
        }
        return true;
      },
      _ => return false,
    };
    state.stop_resting();
    place.open.truncate(place.level);
    place.lit = can.get(moved).copied();
    state.place.set(place);
    true
  }

  /// The open menu, as a layer placed by `layer`, with its open submenus
  /// beside their items. `keys` gets the keys pressed in all of them.
  pub(crate) fn panel(
    &self,
    items: &[MenuItem],
    label: &str,
    layer: Layer,
    keys: KeyHandler,
  ) -> Element {
    self.level(items, label, layer, 0).on_key(keys)
  }

  /// The menu at `level`, and the submenu open in it.
  fn level(
    &self,
    items: &[MenuItem],
    label: &str,
    layer: Layer,
    level: usize,
  ) -> Element {
    let items = expand(items);
    let marks = has_marks(self.commands, &items);
    let state = self.state;
    let rows: Vec<View> = items
      .iter()
      .enumerate()
      .map(|(i, item)| self.row(item, level, i, marks))
      .collect();
    Element::new(ElementKind::Column)
      .style(Style {
        layer: Some(layer),
        min_width: 200.0,
        padding: Edges::all(4.0),
        gap: 2.0,
        align: Align::Stretch,
        background: menu_background(),
        border: raised(Elevation::Floating).border,
        shadow: raised(Elevation::Floating).shadow,
        radius: theme().shapes.medium.into(),
        text_color: Some(theme().colors.on_surface),
        ..Style::default()
      })
      .role(Role::Menu)
      .label(label.to_owned())
      .focusable(true)
      .autofocus(true)
      // Tab closes the menu rather than moving focus behind it.
      .takes_tab(true)
      .on_hover(Callback::new(move |over| {
        if over {
          state.point_inside(level);
        }
      }))
      // Clicks on the menu's own space do nothing, rather than reaching
      // what is behind it.
      .on_press(Callback::new(|()| {}))
      .children(rows)
  }

  /// One row of the menu at `level`. One that can be chosen closes the
  /// whole menu before it runs, and is highlighted under the pointer.
  fn row(
    &self,
    item: &MenuItem,
    level: usize,
    i: usize,
    marks: bool,
  ) -> View {
    let (commands, state) = (self.commands, self.state);
    let (lit, open) = state
      .place
      .map(|p| (p.lit_at(level) == Some(i), p.open.get(level) == Some(&i)));
    let mut row = match item {
      MenuItem::Separator => {
        return Element::new(ElementKind::Box)
          .style(Style {
            height: Length::Fixed(1.0),
            background: bar_colour(),
            ..Style::default()
          })
          .role(Role::Separator)
          .into();
      },
      MenuItem::List(_) => return View::Empty,
      MenuItem::Command(id) => {
        let info = commands
          .info(id)
          .unwrap_or_else(|| CommandInfo::missing(id));
        item_row(&info, lit, marks, None)
      },
      MenuItem::Action(a) => {
        let mut info = CommandInfo::missing("");
        info.name.clone_from(&a.text);
        info.enabled = a.enabled;
        let mut row = item_row(&info, lit, marks, None);
        if let Some(label) = &a.label {
          row.label = Some(label.clone());
        }
        row
      },
      MenuItem::Submenu(menu) => {
        let mut info = CommandInfo::missing("");
        info.name.clone_from(&menu.title);
        info.enabled = item.can_choose(commands);
        item_row(&info, lit, marks, Some(arrow(info.enabled))).expanded(open)
      },
    };
    let can_choose = item.can_choose(commands);
    let submenu = matches!(item, MenuItem::Submenu(_)) && can_choose;
    row = row.on_hover(Callback::new(move |over| {
      if over {
        state.point_at(level, i, can_choose, submenu);
      }
    }));
    if can_choose {
      let (item, close) = (item.clone(), self.close.clone());
      row = row.on_press(Callback::new(move |()| match &item {
        MenuItem::Submenu(menu) => state.enter(commands, level, i, menu),
        item => {
          close.call(());
          item.choose(commands);
        },
      }));
    }
    let MenuItem::Submenu(menu) = item else {
      return row.into();
    };
    // The submenu belongs to a box round the row, not to the row, so that
    // the pointer inside the submenu is not on the row too.
    let mut inside: Vec<View> = vec![row.into()];
    if open && submenu {
      inside.push(
        self
          .level(&menu.items, &menu.title, Layer::Beside, level + 1)
          .into(),
      );
    }
    Element::new(ElementKind::Column)
      .style(Style {
        align: Align::Stretch,
        ..Style::default()
      })
      .children(inside)
      .into()
  }
}

/// The arrow at the end of a submenu's row. It points the other way right
/// to left.
fn arrow(enabled: bool) -> View {
  let colour: Option<Color> = enabled.then(quiet);
  Element::new(ElementKind::Box)
    .style(Style { text_color: colour, ..Style::default() })
    .children([View::from(
      dovetail_image::icons::chevron_right()
        .picture()
        .size(theme().sizes().mark),
    )])
    .into()
}
