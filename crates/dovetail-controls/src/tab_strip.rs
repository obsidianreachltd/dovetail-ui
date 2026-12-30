//! A row of tabs that lists the ones that do not fit (M35, D0060).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use dovetail::{
  Align, Callback, Color, Edges, Element, ElementKind, FocusTarget, KeyCode,
  KeyEvent, KeyHandler, Layer, Length, NamedKey, Role, ScrollRequest, Signal,
  Size, Style, View, Viewport, current_component, use_state,
};
use dovetail_locale::tr;
use dovetail_macros::{component, ui};
use dovetail_theme::{Elevation, MenuLook, PlainButtonLook, theme};

use crate::select::by_letter;
use crate::tooltip::Tooltip;

/// The tallest the list gets before it scrolls, in logical pixels.
const LIST_HEIGHT: f32 = 320.0;
/// The space between the list's rows, and inside its edge.
const ROW_GAP: f32 = 1.0;
const LIST_PADDING: f32 = 4.0;
/// How much of a tab may be out of sight before it counts as hidden, so
/// that rounding hides none.
const SLACK: f32 = 1.0;

/// Where each of `count` tabs starts and ends along the strip, from their
/// `widths` and the `gap` between them. `None` until all are measured.
fn places(
  widths: &[f32],
  count: usize,
  gap: f32,
) -> Option<Vec<(f32, f32)>> {
  let mut at = 0.0;
  (0..count)
    .map(|i| {
      let width = widths.get(i).copied().filter(|w| w.is_finite())?;
      let start = at;
      at += width + gap;
      Some((start, start + width))
    })
    .collect()
}

/// The offset nearest `from` that shows all of `start` to `end` in `room`,
/// or its start where it is larger than that.
fn into_view(
  (start, end): (f32, f32),
  from: f32,
  room: f32,
) -> f32 {
  if start < from || end - start > room {
    start
  } else if end > from + room {
    end - room
  } else {
    from
  }
}

/// A row of tabs that the application draws, which says when some do not
/// fit. It is what [`Tabs`](crate::Tabs) and the dock's tab bars are made
/// of; use it for tabs with a look or behaviour of their own.
///
/// `tabs` are the tabs, each with [`Role::Tab`], and `titles` names
/// them in the same order. One may be a fragment, such as a marker and a
/// tab. The strip fills the width it is given. While its tabs are wider
/// than that, it scrolls, and a button at its end opens a list of those
/// that are out of sight or cut off. Choosing one calls `on_pick` with its
/// position; the application shows it and moves focus to its tab.
///
/// The tab at `current` comes into view when it changes, and when the
/// strip changes size. The user may then scroll away from it.
///
/// In the list, the arrow keys, Home and End move, a letter goes to the
/// next title that starts with it, Enter or Space chooses, and Escape
/// closes.
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Element, ElementKind, Role, View, use_state};
/// use dovetail_controls::TabStrip;
/// use dovetail_macros::{component, ui};
/// use dovetail_testing::{TestUi, role};
///
/// #[component]
/// fn Sheets() -> View {
///   let current = use_state(|| 0);
///   let titles: Vec<String> = (1..=20).map(|n| format!("Sheet {n}")).collect();
///   let tabs: Vec<View> = titles
///     .iter()
///     .enumerate()
///     .map(|(i, title)| {
///       Element::new(ElementKind::Box)
///         .role(Role::Tab)
///         .toggled(i == current.get())
///         .children([View::text(title.clone())])
///         .into()
///     })
///     .collect();
///   ui! {
///     TabStrip {
///       titles: titles,
///       current: Some(current.get()),
///       on_pick: move |i| current.set(i),
///       gap: 8.0,
///       tabs: tabs,
///     }
///   }
/// }
///
/// let mut ui = TestUi::new(ui! { Sheets {} });
/// ui.click(role(Role::Button).label("Hidden tabs"));
/// ui.click(role(Role::MenuItem).label("Sheet 20"));
/// assert!(ui.has(role(Role::Tab).label("Sheet 20").toggled(true)));
/// ```
#[component]
pub fn TabStrip(
  tabs: Vec<View>,
  titles: Vec<String>,
  #[prop(default)] current: Option<usize>,
  #[prop(default = Callback::new(|_: usize| {}))] on_pick: Callback<usize>,
  // Names the row for assistive tools.
  #[prop(into, default = "")] label: String,
  // An icon before each title in the list; a tab with `None`, or past the
  // end, has none.
  #[prop(default)] icons: Vec<Option<dovetail_image::Icon>>,
  // The space between tabs.
  #[prop(default)] gap: f32,
  // The space round the tabs, inside what scrolls.
  #[prop(default)] padding: Edges,
  // Where tabs of different heights, and the button, line up.
  #[prop(default = Align::Center)] align: Align,
) -> View {
  // Each tab's width, the strip's own, and what can be seen of the tabs,
  // as they were last laid out.
  let widths = use_state(Vec::<f32>::new);
  let width = use_state(|| f32::INFINITY);
  let seen = use_state(Viewport::default);
  let open = use_state(|| false);
  // Counts choices from the list, so that choosing the current tab again
  // brings it back into view.
  let picks = use_state(|| 0u64);

  let count = tabs.len();
  let places = widths.map(|w| places(w, count, gap));
  let end = places
    .as_ref()
    .and_then(|p| p.last())
    .map_or(0.0, |p| p.1);
  // Whether they fit is worked out without the button, so that showing it
  // cannot change the answer.
  let overflows = end > width.get() - padding.left - padding.right + SLACK;
  if !overflows && open.get() {
    open.set(false);
  }

  let view = seen.get();
  // Layout carries out a request once for each serial, so this one changes
  // only when the current tab must be brought into view again.
  let request = current
    .and_then(|c| Some((c, *places.as_ref()?.get(c)?)))
    .filter(|_| view.width > 0.0)
    .map(|(c, place)| {
      let mut serial = DefaultHasher::new();
      (c, picks.get()).hash(&mut serial);
      [place.0, place.1, view.width]
        .map(f32::to_bits)
        .hash(&mut serial);
      ScrollRequest {
        serial: serial.finish(),
        x: Some(into_view(place, view.x, view.width)),
        y: None,
      }
    });

  let tabs: Vec<View> = tabs
    .into_iter()
    .enumerate()
    .map(|(i, tab)| {
      Element::new(ElementKind::Row)
        .style(Style { gap, align, ..Style::default() })
        .on_size(Callback::new(move |Size { width: w, .. }: Size| {
          if widths.map(|v| v.get(i).copied()) != Some(w) {
            widths.update(|v| {
              if v.len() <= i {
                v.resize(i + 1, f32::NAN);
              }
              v[i] = w;
            });
          }
        }))
        .children([tab])
        .into()
    })
    .collect();
  let mut list = Element::new(ElementKind::Row)
    .style(Style {
      width: Length::Fill,
      gap,
      padding,
      align,
      clip: true,
      scroll: true,
      scrollbars: false,
      ..Style::default()
    })
    .role(Role::TabList)
    .label(label)
    .on_scroll(Callback::new(move |v: Viewport| {
      if seen.get() != v {
        seen.set(v);
      }
    }))
    .children(tabs);
  if let Some(request) = request {
    list = list.scroll_to(request);
  }

  let mut parts: Vec<View> = vec![list.into()];
  if overflows {
    // The tabs not wholly in view.
    let hidden: Vec<usize> = places
      .iter()
      .flatten()
      .enumerate()
      .filter(|(_, (start, end))| {
        *start < view.x - SLACK || *end > view.x + view.width + SLACK
      })
      .map(|(i, _)| i)
      .collect();
    let on_pick = Callback::new(move |i: usize| {
      picks.update(|n| *n += 1);
      on_pick.call(i);
    });
    let button: View = ui! {
      HiddenTabs {
        tabs: hidden
          .into_iter()
          .map(|i| HiddenTab {
            index: i,
            title: titles.get(i).cloned().unwrap_or_default(),
            icon: icons.get(i).cloned().flatten(),
          })
          .collect::<Vec<_>>(),
        open: open,
        on_pick: on_pick,
      }
    };
    parts.push(
      Element::new(ElementKind::Box)
        // The space above and below that the tabs have.
        .style(Style {
          padding: Edges { left: 0.0, ..padding },
          ..Style::default()
        })
        .children([button])
        .into(),
    );
  }
  Element::new(ElementKind::Row)
    .style(Style {
      width: Length::Fill,
      align,
      ..Style::default()
    })
    .on_size(Callback::new(move |Size { width: w, .. }: Size| {
      if width.get() != w {
        width.set(w);
      }
    }))
    .children(parts)
    .into()
}

/// A tab in the list.
#[derive(Clone, PartialEq)]
struct HiddenTab {
  /// Its position among all the tabs.
  index: usize,
  title: String,
  icon: Option<dovetail_image::Icon>,
}

/// The button at a strip's end, and the list of hidden tabs it opens.
#[component]
fn HiddenTabs(
  tabs: Vec<HiddenTab>,
  open: Signal<bool>,
  on_pick: Callback<usize>,
) -> View {
  let owner = current_component();
  let target = FocusTarget::named(&format!("dovetail.hidden-tabs.{owner:?}"));
  let t = theme();
  let sizes = t.sizes();
  let PlainButtonLook { text, hover, pressed } = t.plain_button_look();
  let state = crate::press::use_button_state(true);
  let name = tr!("hidden-tabs");
  let button: View = state
    .watch(Element::new(ElementKind::Box))
    .style(Style {
      padding: Edges::all((sizes.control - sizes.icon) / 2.0),
      radius: t.shapes.small.into(),
      background: state.fill(Color::TRANSPARENT, hover, pressed),
      text_color: Some(text),
      ..Style::default()
    })
    .role(Role::Button)
    .label(name.clone())
    .expanded(open.get())
    .focusable(true)
    .focus_target(target)
    .on_press(Callback::new(move |()| open.set(!open.get())))
    .children([dovetail_image::icons::chevron_down()
      .picture()
      .size(sizes.icon)
      .into()])
    .into();
  let mut parts: Vec<View> = vec![ui! { Tooltip { text: name, {button} } }];
  if open.get() {
    // Behind the list: a click anywhere else closes it.
    parts.push(
      Element::new(ElementKind::Box)
        .style(Style {
          layer: Some(Layer::Fill),
          ..Style::default()
        })
        .on_press(Callback::new(move |()| open.set(false)))
        .into(),
    );
    parts.push(ui! {
      HiddenTabList { tabs: tabs, open: open, on_pick: on_pick, button: target }
    });
  }
  // The list goes below this, lined up with the button.
  Element::new(ElementKind::Box)
    .children(parts)
    .into()
}

/// The list of hidden tabs, while it is open. Closed from the keyboard,
/// focus goes back to `button`.
#[component]
fn HiddenTabList(
  tabs: Vec<HiddenTab>,
  open: Signal<bool>,
  on_pick: Callback<usize>,
  button: FocusTarget,
) -> View {
  let highlight = use_state(|| 0usize);
  // Counts moves from the keyboard, each of which scrolls the row it goes
  // to into view. The pointer's do not: rows would move from under it.
  let moves = use_state(|| 0u64);
  let row_height = use_state(|| 0.0f32);
  let seen = use_state(Viewport::default);
  let t = theme();
  let MenuLook { background, highlight: lit, .. } = t.menu_look();

  let count = tabs.len();
  let on = highlight.get().min(count.saturating_sub(1));
  let picks: Rc<[usize]> = tabs.iter().map(|t| t.index).collect();
  let choose = Rc::new(move |row: usize| {
    open.set(false);
    if let Some(&tab) = picks.get(row) {
      on_pick.call(tab);
    }
  });
  let rows: Vec<View> = tabs
    .iter()
    .enumerate()
    .map(|(i, tab)| {
      let choose = Rc::clone(&choose);
      Element::new(ElementKind::Box)
        .style(Style {
          padding: Edges::xy(t.spacing.of(2.5), t.spacing.of(1.25)),
          radius: t.shapes.small.into(),
          background: if i == on { lit } else { Color::TRANSPARENT },
          ..Style::default()
        })
        .role(Role::MenuItem)
        .label(tab.title.clone())
        .current(i == on)
        .on_hover(Callback::new(move |over| {
          if over {
            highlight.set(i);
          }
        }))
        .on_size(Callback::new(move |size: Size| {
          if row_height.get() < size.height {
            row_height.set(size.height);
          }
        }))
        .on_press(Callback::new(move |()| choose(i)))
        .children([crate::with_icon(
          tab.icon.clone(),
          tab.title.clone(),
          t.spacing.of(1.5),
        )])
        .into()
    })
    .collect();

  let titles: Vec<String> = tabs.into_iter().map(|t| t.title).collect();
  let keys = KeyHandler::new(move |e: &KeyEvent| {
    let last = count.saturating_sub(1);
    let to = match &e.key {
      KeyCode::Named(NamedKey::ArrowDown) => {
        if on == last {
          0
        } else {
          on + 1
        }
      },
      KeyCode::Named(NamedKey::ArrowUp) => on.checked_sub(1).unwrap_or(last),
      KeyCode::Named(NamedKey::Home) => 0,
      KeyCode::Named(NamedKey::End) => last,
      KeyCode::Named(NamedKey::Enter | NamedKey::Space) => {
        choose(on);
        return true;
      },
      KeyCode::Named(NamedKey::Escape | NamedKey::Tab) => {
        open.set(false);
        button.focus();
        return true;
      },
      KeyCode::Character(c) if !e.modifiers.command() && !e.modifiers.alt => {
        by_letter(&titles, Some(on), c).unwrap_or(on)
      },
      _ => return false,
    };
    highlight.set(to);
    moves.update(|n| *n += 1);
    true
  });

  let start = on as f32 * (row_height.get() + ROW_GAP);
  let view = seen.get();
  let floating = t.elevation_look(Elevation::Floating);
  Element::new(ElementKind::Column)
    .style(Style {
      layer: Some(Layer::Below),
      min_width: 140.0,
      max_height: LIST_HEIGHT,
      padding: Edges::all(LIST_PADDING),
      gap: ROW_GAP,
      align: Align::Stretch,
      background,
      border: floating.border,
      shadow: floating.shadow,
      radius: t.shapes.medium.into(),
      text_color: Some(t.colors.on_surface),
      font_size: Some(t.text.ui.size),
      font_weight: Some(dovetail::FontWeight::REGULAR),
      clip: true,
      scroll: true,
      ..Style::default()
    })
    .role(Role::Menu)
    .label(tr!("hidden-tabs"))
    .focusable(true)
    .autofocus(true)
    .on_key(keys)
    .on_scroll(Callback::new(move |v: Viewport| {
      if seen.get() != v {
        seen.set(v);
      }
    }))
    .scroll_to(ScrollRequest {
      serial: moves.get(),
      x: None,
      y: Some(into_view(
        (start, start + row_height.get()),
        view.y,
        view.height,
      )),
    })
    // Clicks on the list's own space do nothing.
    .on_press(Callback::new(|()| {}))
    .children(rows)
    .into()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn places_wait_until_every_tab_is_measured() {
    assert_eq!(places(&[10.0], 2, 2.0), None);
    assert_eq!(places(&[10.0, f32::NAN], 2, 2.0), None);
    assert_eq!(
      places(&[10.0, 20.0, 99.0], 2, 2.0),
      Some(vec![(0.0, 10.0), (12.0, 32.0)])
    );
  }

  #[test]
  fn into_view_moves_no_more_than_it_must() {
    assert_eq!(into_view((20.0, 40.0), 10.0, 50.0), 10.0);
    assert_eq!(into_view((0.0, 20.0), 10.0, 50.0), 0.0);
    assert_eq!(into_view((60.0, 80.0), 10.0, 50.0), 30.0);
    // Larger than the room: its start.
    assert_eq!(into_view((60.0, 160.0), 10.0, 50.0), 60.0);
  }
}
