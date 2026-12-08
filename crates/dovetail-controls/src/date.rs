//! Date and time pickers (M25, D0030): a calendar, a date field that opens
//! one, and a time field. They write dates and times in the locale's way
//! (M22): its order, names, digits, clock and first day of the week.

use dovetail::{
  Align, Border, Callback, Color, Date, Edges, Element, ElementKind,
  FocusTarget, Justify, KeyCode, KeyEvent, KeyHandler, Layer, Length, NamedKey,
  Role, Style, Time, View, Weekday, current_component, today, use_state,
};
use dovetail_locale::{DateFormat, DateStyle, NumberFormat, tr};
use dovetail_macros::{component, ui};
use dovetail_theme::theme;
use dovetail_theme::{DialogLook, DisabledLook, TextFieldLook};

use crate::{IconButton, TextField};

/// The size of a day in a calendar.
const DAY: f32 = 32.0;

/// `date` kept between `first` and `last`, where they are given.
fn clamp(
  date: Date,
  first: Option<Date>,
  last: Option<Date>,
) -> Date {
  let date = first.map_or(date, |f| date.max(f));
  last.map_or(date, |l| date.min(l))
}

/// True when `date` is between `first` and `last`, where they are given.
fn allowed(
  date: Date,
  first: Option<Date>,
  last: Option<Date>,
) -> bool {
  first.is_none_or(|f| date >= f) && last.is_none_or(|l| date <= l)
}

/// A date's name, as assistive tools read a day: its full form in the
/// locale of the component that is building, such as "Friday, November
/// 27, 2026" in English.
pub fn date_name(date: Date) -> String {
  DateFormat::current().date(date, DateStyle::Full)
}

/// How many days `date` is after the start of its week, when weeks start
/// on `first_day`.
fn into_week(
  date: Date,
  first_day: Weekday,
) -> i64 {
  let day = i64::from(date.weekday().days_from_monday());
  (day - i64::from(first_day.days_from_monday())).rem_euclid(7)
}

/// The date a key moves the calendar's cursor to, or `None` for a key it
/// does not use.
fn date_after_key(
  at: Date,
  event: &KeyEvent,
  first_day: Weekday,
) -> Option<Date> {
  let shift = event.modifiers.shift;
  let from_first = into_week(at, first_day);
  match &event.key {
    KeyCode::Named(NamedKey::ArrowLeft) => at.add_days(-1),
    KeyCode::Named(NamedKey::ArrowRight) => at.add_days(1),
    KeyCode::Named(NamedKey::ArrowUp) => at.add_days(-7),
    KeyCode::Named(NamedKey::ArrowDown) => at.add_days(7),
    KeyCode::Named(NamedKey::PageUp) => {
      at.add_months(if shift { -12 } else { -1 })
    },
    KeyCode::Named(NamedKey::PageDown) => {
      at.add_months(if shift { 12 } else { 1 })
    },
    KeyCode::Named(NamedKey::Home) => at.add_days(-from_first),
    KeyCode::Named(NamedKey::End) => at.add_days(6 - from_first),
    _ => None,
  }
}

/// A month of days to choose from, a week on each line from the locale's
/// first day, such as Sunday in the United States and Monday in Germany,
/// with today marked (M25).
///
/// Clicking a day, or Enter or Space on the day the keyboard is on, calls
/// `on_change` with it; the component that owns the date updates `value`.
/// The arrow keys move by a day and a week, Page Up and Page Down by a
/// month (with Shift, a year), and Home and End to the ends of the week.
/// Days before `first` or after `last` cannot be chosen. Escape calls
/// `on_close`, as when the calendar is open under a [`DateField`].
#[component]
pub fn Calendar(
  #[prop(default)] value: Option<Date>,
  #[prop(default = Callback::new(|_: Date| {}))] on_change: Callback<Date>,
  #[prop(default)] first: Option<Date>,
  #[prop(default)] last: Option<Date>,
  #[prop(into, default = tr!("calendar"))] label: String,
  #[prop(default)] autofocus: bool,
  #[prop(default = Callback::new(|_: ()| {}))] on_close: Callback<()>,
) -> View {
  let t = theme();
  let look = t.calendar_look();
  let dates = DateFormat::current();
  let numbers = NumberFormat::current();
  let first_day = dates.first_day();
  let now = today();
  // The day the keyboard is on; the month shown is its month.
  let cursor = use_state(move || clamp(value.unwrap_or(now), first, last));
  let at = cursor.get();
  let month = at.first_of_month();
  let owner = current_component();
  let grid_target = FocusTarget::named(&format!("dovetail.calendar.{owner:?}"));
  let show_month = move |months: i32| {
    if let Some(d) = cursor.get().add_months(months) {
      cursor.set(clamp(d, first, last));
    }
  };

  let title: View = Element::new(ElementKind::Box)
    .style(Style {
      grow: 1.0,
      font_size: Some(t.text.title.size),
      font_weight: Some(t.text.title.weight),
      ..Style::default()
    })
    .role(Role::Heading)
    .children([View::text(dates.month_year(month))])
    .into();
  let can_back = first.is_none_or(|f| month > f.first_of_month());
  let can_on = last.is_none_or(|l| month < l.first_of_month());
  let header: View = Element::new(ElementKind::Row)
    .style(Style {
      width: Length::Fixed(7.0 * DAY),
      align: Align::Center,
      gap: t.spacing.of(1.0),
      ..Style::default()
    })
    .children([
      ui! {
        IconButton {
          icon: dovetail_image::icons::chevron_left(),
          label: tr!("previous-month"),
          enabled: can_back,
          on_click: move |_| show_month(-1),
        }
      },
      title,
      ui! {
        IconButton {
          icon: dovetail_image::icons::chevron_right(),
          label: tr!("next-month"),
          enabled: can_on,
          on_click: move |_| show_month(1),
        }
      },
    ])
    .into();

  let cell = |content: View, colour: Color| -> View {
    Element::new(ElementKind::Row)
      .style(Style {
        width: Length::Fixed(DAY),
        height: Length::Fixed(DAY),
        align: Align::Center,
        justify: Justify::Center,
        text_color: Some(colour),
        ..Style::default()
      })
      .children([content])
      .into()
  };
  let names: View = Element::new(ElementKind::Row)
    .style(Style {
      font_size: Some(t.text.body_small.size),
      ..Style::default()
    })
    .children(
      (0..7)
        .map(|i| Weekday::ALL[(first_day.days_from_monday() as usize + i) % 7])
        .map(|d| cell(View::text(dates.weekday_short(d)), look.outside)),
    )
    .into();

  // Six weeks from the start of the week the month starts in.
  let start = month
    .add_days(-into_week(month, first_day))
    .unwrap_or(month);
  let weeks: Vec<View> = (0..6)
    .map(|week| {
      let days: Vec<View> = (0..7)
        .filter_map(|d| start.add_days(week * 7 + d))
        .map(|date| {
          let in_month = date.month() == month.month();
          let ok = allowed(date, first, last);
          let chosen = value == Some(date);
          let is_today = date == now;
          let is_cursor = date == at;
          let ink = if chosen {
            look.chosen_text
          } else if !ok {
            t.disabled_look().text
          } else if in_month {
            look.text
          } else {
            look.outside
          };
          let mut day = Element::new(ElementKind::Row)
            .style(Style {
              width: Length::Fixed(DAY),
              height: Length::Fixed(DAY),
              radius: t.shapes.full.into(),
              align: Align::Center,
              justify: Justify::Center,
              background: if chosen {
                look.chosen
              } else if is_cursor {
                look.hover
              } else {
                Color::TRANSPARENT
              },
              border: Border {
                width: if is_today { 1.5 } else { 0.0 },
                color: look.today,
              },
              text_color: Some(ink),
              ..Style::default()
            })
            .role(Role::GridCell)
            .label(date_name(date))
            .selected(chosen)
            .current(is_cursor)
            .children([View::text(
              numbers.integer(i64::from(date.day())),
            )]);
          if is_today {
            day = day.description(tr!("today"));
          }
          if ok {
            let on_change = on_change.clone();
            day = day.on_press(Callback::new(move |()| {
              cursor.set(date);
              on_change.call(date);
              grid_target.focus();
            }));
          } else {
            day = day.disabled(true);
          }
          day.into()
        })
        .collect();
      Element::new(ElementKind::Row)
        .role(Role::Row)
        .children(days)
        .into()
    })
    .collect();

  // Left and Right swap right to left (M22), as the days run from the
  // right.
  let direction = dovetail_locale::layout_direction();
  let keys = {
    let on_change = on_change.clone();
    KeyHandler::new(move |event| {
      let event = &dovetail_locale::mirror_key(event, direction);
      let at = cursor.get();
      match &event.key {
        KeyCode::Named(NamedKey::Enter | NamedKey::Space) => {
          if allowed(at, first, last) {
            on_change.call(at);
          }
          return true;
        },
        KeyCode::Named(NamedKey::Escape) => {
          on_close.call(());
          return true;
        },
        _ => {},
      }
      match date_after_key(at, event, first_day) {
        Some(next) => {
          cursor.set(clamp(next, first, last));
          true
        },
        None => false,
      }
    })
  };
  let grid: View = Element::new(ElementKind::Column)
    .style(Style {
      radius: t.shapes.small.into(),
      ..Style::default()
    })
    .role(Role::Grid)
    .label(label)
    .table_size(6, 7)
    .focusable(true)
    .autofocus(autofocus)
    .focus_target(grid_target)
    .on_key(keys)
    .children(weeks)
    .into();
  Element::new(ElementKind::Column)
    .style(Style {
      gap: t.spacing.of(1.0),
      text_color: Some(look.text),
      ..Style::default()
    })
    .children([header, names, grid])
    .into()
}

/// What a field shows below it when what was typed is refused.
fn refusal(text: &str) -> View {
  let t = theme();
  Element::new(ElementKind::Box)
    .style(Style {
      text_color: Some(t.colors.error),
      font_size: Some(t.text.body_small.size),
      ..Style::default()
    })
    .role(Role::Label)
    .children([View::text(text.to_owned())])
    .into()
}

/// A field for a date, typed in numbers in the locale's order, such as
/// `11/27/2026` in English or `27.11.2026` in German, or as `2026-11-27`,
/// with a button that opens a [`Calendar`] under it (M25).
///
/// A typed date is taken when Enter is pressed or focus leaves the field.
/// One that is not a date, or is before `first` or after `last`, is
/// refused: the field says why, and `value` stays as it was. Alt+Down
/// opens the calendar too. Choosing calls `on_change`; the component that
/// owns the date updates `value`.
#[component]
pub fn DateField(
  #[prop(default)] value: Option<Date>,
  #[prop(default = Callback::new(|_: Date| {}))] on_change: Callback<Date>,
  #[prop(default)] first: Option<Date>,
  #[prop(default)] last: Option<Date>,
  #[prop(into, default = "")] label: String,
  #[prop(default = true)] enabled: bool,
) -> View {
  let t = theme();
  let dates = DateFormat::current();
  let open = use_state(|| false);
  let draft = use_state(|| None::<String>);
  let refused = use_state(|| None::<String>);
  let written = value
    .map(|d| dates.numeric_date(d))
    .unwrap_or_default();
  let shown = draft.get().unwrap_or_else(|| written.clone());
  // The refusals, made now so they are in this component's locale.
  let out_of_range = match (
    first.map(|d| dates.numeric_date(d)),
    last.map(|d| dates.numeric_date(d)),
  ) {
    (Some(f), Some(l)) => tr!("date-from-to", first = f, last = l),
    (Some(f), None) => tr!("date-from", first = f),
    (None, Some(l)) => tr!("date-up-to", last = l),
    (None, None) => String::new(),
  };
  let not_a_date = tr!("date-example", example = dates.numeric_date(today()));
  let commit = {
    let on_change = on_change.clone();
    move || {
      let Some(text) = draft.get() else {
        return;
      };
      if text.trim().is_empty() {
        draft.set(None);
        refused.set(None);
        return;
      }
      match dates.parse_date(&text) {
        Some(d) if allowed(d, first, last) => {
          draft.set(None);
          refused.set(None);
          if Some(d) != value {
            on_change.call(d);
          }
        },
        Some(_) => refused.set(Some(out_of_range.clone())),
        None => refused.set(Some(not_a_date.clone())),
      }
    }
  };
  let field = ui! {
    TextField {
      value: shown.clone(),
      width: 130.0,
      label: label.clone(),
      on_change: move |text: String| {
        draft.set(Some(text));
        refused.set(None);
      },
    }
  };
  let mut inside = vec![
    field,
    ui! {
      IconButton {
        icon: dovetail_image::icons::calendar(),
        label: tr!("choose-a-date"),
        enabled: enabled,
        on_click: move |_| open.set(!open.get()),
      }
    },
  ];
  if open.get() && enabled {
    let on_change = on_change.clone();
    inside.push(
      Element::new(ElementKind::Box)
        .style(Style {
          layer: Some(Layer::Fill),
          ..Style::default()
        })
        .on_press(Callback::new(move |()| open.set(false)))
        .into(),
    );
    let DialogLook { background, radius, .. } = t.dialog_look();
    inside.push(
      Element::new(ElementKind::Box)
        .style(Style {
          layer: Some(Layer::Below),
          padding: Edges::all(t.spacing.of(2.0)),
          background,
          border: t.elevation_look(dovetail_theme::Elevation::Floating).border,
          shadow: t.elevation_look(dovetail_theme::Elevation::Floating).shadow,
          radius: radius.into(),
          ..Style::default()
        })
        .on_press(Callback::new(|()| {}))
        .children([ui! {
          Calendar {
            value: value,
            first: first,
            last: last,
            label: if label.is_empty() { tr!("calendar") } else { label.clone() },
            autofocus: true,
            on_change: move |d: Date| {
              open.set(false);
              draft.set(None);
              refused.set(None);
              on_change.call(d);
            },
            on_close: move |_| open.set(false),
          }
        }])
        .into(),
    );
  }
  let keys = {
    let commit = commit.clone();
    KeyHandler::new(move |event| {
      if event.is(NamedKey::Enter) {
        commit();
        return true;
      }
      if event.is(NamedKey::ArrowDown) && event.modifiers.alt {
        open.set(true);
        return true;
      }
      false
    })
  };
  let row: View = Element::new(ElementKind::Row)
    .style(Style {
      gap: t.spacing.of(1.0),
      align: Align::Center,
      ..Style::default()
    })
    .role(Role::DateInput)
    .label(label.clone())
    .text_value(written)
    .expanded(open.get())
    .disabled(!enabled)
    .on_key(keys)
    .on_focus_within(Callback::new(move |inside: bool| {
      if !inside {
        commit();
      }
    }))
    .children(inside)
    .into();
  match refused.get() {
    Some(why) => Element::new(ElementKind::Column)
      .style(Style {
        gap: t.spacing.of(0.5),
        ..Style::default()
      })
      .children([row, refusal(&why)])
      .into(),
    None => row,
  }
}

/// One part of a [`TimeField`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
  Hour,
  Minute,
  Second,
  Half,
}

/// The parts a time field has, in order. The half of the day goes first
/// where the locale writes it first, as Korean does.
fn parts(
  seconds: bool,
  twelve_hour: bool,
  half_first: bool,
) -> Vec<Part> {
  let mut p = vec![Part::Hour, Part::Minute];
  if seconds {
    p.push(Part::Second);
  }
  if twelve_hour {
    if half_first {
      p.insert(0, Part::Half);
    } else {
      p.push(Part::Half);
    }
  }
  p
}

/// `time` with `part` moved by `by`, going round.
fn step(
  time: Time,
  part: Part,
  by: i32,
) -> Time {
  let wrap = |v: u32, n: i32| (v as i32 + by).rem_euclid(n) as u32;
  let (h, m, s) = (time.hour(), time.minute(), time.second());
  match part {
    Part::Hour => Time::new(wrap(h, 24), m, s),
    Part::Minute => Time::new(h, wrap(m, 60), s),
    Part::Second => Time::new(h, m, wrap(s, 60)),
    Part::Half => Time::new((h + 12) % 24, m, s),
  }
  .unwrap_or(time)
}

/// `time` with a typed number for `part`, or `None` when it is out of
/// range there. On the 12-hour clock the hour is 1 to 12, and keeps the
/// half of the day.
fn with_number(
  time: Time,
  part: Part,
  n: u32,
  twelve_hour: bool,
) -> Option<Time> {
  let (h, m, s) = (time.hour(), time.minute(), time.second());
  match part {
    Part::Hour if twelve_hour => {
      if !(1..=12).contains(&n) {
        return None;
      }
      Time::new(n % 12 + if h >= 12 { 12 } else { 0 }, m, s)
    },
    Part::Hour => Time::new(n, m, s),
    Part::Minute => Time::new(h, n, s),
    Part::Second => Time::new(h, m, n),
    Part::Half => None,
  }
}

/// The text of a part of `time`, in `dates`' digits and names.
fn part_text(
  time: Time,
  part: Part,
  twelve_hour: bool,
  dates: DateFormat,
) -> String {
  let numbers = NumberFormat::new(dates.locale());
  let (h12, half) = time.hour12();
  match part {
    Part::Hour if twelve_hour => numbers.digits(&format!("{h12:02}")),
    Part::Hour => numbers.digits(&format!("{:02}", time.hour())),
    Part::Minute => numbers.digits(&format!("{:02}", time.minute())),
    Part::Second => numbers.digits(&format!("{:02}", time.second())),
    Part::Half => dates.meridiem(half).to_owned(),
  }
}

/// The text of a time, as a time field reads it to assistive tools.
fn time_text(
  time: Time,
  list: &[Part],
  twelve_hour: bool,
  dates: DateFormat,
) -> String {
  let mut s = String::new();
  for (i, &p) in list.iter().enumerate() {
    if i > 0 {
      s.push(if p == Part::Half || list[i - 1] == Part::Half {
        ' '
      } else {
        ':'
      });
    }
    s.push_str(&part_text(time, p, twelve_hour, dates));
  }
  s
}

/// A field for a time of day: hours, minutes and, with `seconds`, seconds,
/// on the locale's clock (M25, M22). `twelve_hour` chooses the 12-hour
/// clock, with `Some(true)`, or the 24-hour one, with `Some(false)`,
/// whatever the locale uses.
///
/// Left and Right move between the parts, and Up and Down change the one
/// the keyboard is on, going round. Typing digits sets it; a number out of
/// range is refused, and the digit starts the part again. On the 12-hour
/// clock, A and P choose the half of the day. The buttons beside it step
/// the part with the pointer. Changing calls `on_change`; the component
/// that owns the time updates `value`.
#[component]
pub fn TimeField(
  value: Time,
  #[prop(default = Callback::new(|_: Time| {}))] on_change: Callback<Time>,
  #[prop(default)] seconds: bool,
  #[prop(default)] twelve_hour: Option<bool>,
  #[prop(into, default = "")] label: String,
  #[prop(default = true)] enabled: bool,
) -> View {
  let t = theme();
  let dates = DateFormat::current();
  let twelve_hour = twelve_hour.unwrap_or_else(|| dates.twelve_hour());
  let TextFieldLook {
    background,
    border,
    focused_border,
    radius,
  } = t.text_field_look();
  let list = parts(seconds, twelve_hour, dates.meridiem_first());
  let part = use_state(|| 0usize);
  let typed = use_state(|| None::<u32>);
  let focused = use_state(|| false);
  let at = part.get().min(list.len() - 1);
  let change = {
    let on_change = on_change.clone();
    move |new: Time| {
      if new != value {
        on_change.call(new);
      }
    }
  };
  let texts: Vec<(Part, String)> = list
    .iter()
    .map(|&p| (p, part_text(value, p, twelve_hour, dates)))
    .collect();
  let lit = t.colors.selection;
  let mut pieces: Vec<View> = Vec::new();
  for (i, (p, text)) in texts.into_iter().enumerate() {
    if i > 0 {
      let spaced = p == Part::Half || list[i - 1] == Part::Half;
      pieces.push(View::text(if spaced { " " } else { ":" }));
    }
    pieces.push(
      Element::new(ElementKind::Box)
        .style(Style {
          padding: Edges::xy(1.0, 0.0),
          radius: t.shapes.extra_small.into(),
          background: if focused.get() && i == at {
            lit
          } else {
            Color::TRANSPARENT
          },
          ..Style::default()
        })
        .on_press(Callback::new(move |()| {
          part.set(i);
          typed.set(None);
        }))
        .children([View::text(text)])
        .into(),
    );
  }
  let keys = {
    let list = list.clone();
    let change = change.clone();
    KeyHandler::new(move |event| {
      if !enabled {
        return false;
      }
      let at = part.get().min(list.len() - 1);
      let p = list[at];
      match &event.key {
        KeyCode::Named(NamedKey::ArrowLeft) => {
          part.set(at.saturating_sub(1));
          typed.set(None);
        },
        KeyCode::Named(NamedKey::ArrowRight) => {
          part.set((at + 1).min(list.len() - 1));
          typed.set(None);
        },
        KeyCode::Named(NamedKey::ArrowUp) => {
          change(step(value, p, 1));
          typed.set(None);
        },
        KeyCode::Named(NamedKey::ArrowDown) => {
          change(step(value, p, -1));
          typed.set(None);
        },
        KeyCode::Named(NamedKey::Home) => part.set(0),
        KeyCode::Named(NamedKey::End) => part.set(list.len() - 1),
        KeyCode::Character(c) if !event.modifiers.command() => {
          let c = c.to_ascii_lowercase();
          if p == Part::Half {
            let want_pm = match c.as_str() {
              "a" => false,
              "p" => true,
              _ => return true,
            };
            if want_pm != (value.hour() >= 12) {
              change(step(value, p, 1));
            }
            return true;
          }
          let Some(digit) = c.parse::<u32>().ok().filter(|_| c.len() == 1)
          else {
            return true;
          };
          let joined = typed.get().map(|first| first * 10 + digit);
          match joined.and_then(|n| with_number(value, p, n, twelve_hour)) {
            Some(new) => {
              change(new);
              typed.set(None);
              // Two digits fill a part: go on to the next.
              part.set((at + 1).min(list.len() - 1));
            },
            None => {
              // Out of range, or the first digit: it starts the part.
              if let Some(new) = with_number(value, p, digit, twelve_hour) {
                change(new);
              }
              typed.set(Some(digit));
            },
          }
        },
        _ => return false,
      }
      true
    })
  };
  let stepper = |up: bool| -> View {
    let list = list.clone();
    let change = change.clone();
    ui! {
      IconButton {
        icon: if up { dovetail_image::icons::chevron_up() } else { dovetail_image::icons::chevron_down() },
        label: if up { tr!("later") } else { tr!("earlier") },
        enabled: enabled,
        on_click: move |_| {
          let p = list[part.get().min(list.len() - 1)];
          change(step(value, p, if up { 1 } else { -1 }));
        },
      }
    }
  };
  let DisabledLook { background: off_fill, text: off_ink } = t.disabled_look();
  let group_label = label.clone();
  let field = Element::new(ElementKind::Row)
    .style(Style {
      // As tall as other controls at the theme's density (M35).
      padding: Edges::xy(t.spacing.of(2.0), 0.0),
      min_height: t.sizes().control,
      align: Align::Center,
      background: if enabled { background } else { off_fill },
      border: Border {
        width: 1.0,
        color: if focused.get() {
          focused_border
        } else {
          border
        },
      },
      radius: radius.into(),
      text_color: Some(if enabled {
        t.colors.on_surface
      } else {
        off_ink
      }),
      ..Style::default()
    })
    .role(Role::TimeInput)
    .label(label.clone())
    // Times are written from the left in every language, so the hours
    // stay on the left (M22).
    .keep_left_to_right()
    .text_value(time_text(value, &list, twelve_hour, dates))
    .children(pieces);
  let field: View = if enabled {
    field
      .focusable(true)
      .on_key(keys)
      .on_focus(Callback::new(move |on: bool| {
        focused.set(on);
        typed.set(None);
      }))
      .into()
  } else {
    field.disabled(true).into()
  };
  Element::new(ElementKind::Row)
    .style(Style {
      gap: t.spacing.of(0.5),
      align: Align::Center,
      ..Style::default()
    })
    .role(Role::Group)
    .label(group_label)
    .children([field, stepper(true), stepper(false)])
    .into()
}

#[cfg(test)]
mod tests {
  use dovetail::{KeyEvent, Modifiers};

  use super::*;

  fn d(
    y: i32,
    m: u32,
    day: u32,
  ) -> Date {
    Date::new(y, m, day).unwrap()
  }

  #[test]
  fn keys_move_the_calendar_by_days_weeks_and_months() {
    let at = d(2026, 1, 15); // A Thursday.
    let key = |k| KeyEvent::named(k);
    let date_after_key =
      |at, k: &KeyEvent| super::date_after_key(at, k, Weekday::Monday);
    assert_eq!(
      date_after_key(at, &key(NamedKey::ArrowLeft)),
      Some(d(2026, 1, 14))
    );
    assert_eq!(
      date_after_key(at, &key(NamedKey::ArrowDown)),
      Some(d(2026, 1, 22))
    );
    assert_eq!(
      date_after_key(at, &key(NamedKey::PageUp)),
      Some(d(2025, 12, 15))
    );
    assert_eq!(
      date_after_key(at, &key(NamedKey::Home)),
      Some(d(2026, 1, 12))
    );
    assert_eq!(
      date_after_key(at, &key(NamedKey::End)),
      Some(d(2026, 1, 18))
    );
    let year = KeyEvent::named(NamedKey::PageDown)
      .with(Modifiers { shift: true, ..Modifiers::default() });
    assert_eq!(date_after_key(at, &year), Some(d(2027, 1, 15)));
    assert_eq!(date_after_key(at, &key(NamedKey::Tab)), None);
    assert_eq!(date_name(at), "Thursday, January 15, 2026");
    // Weeks that start on Sunday.
    let home = super::date_after_key(at, &key(NamedKey::Home), Weekday::Sunday);
    assert_eq!(home, Some(d(2026, 1, 11)));
  }

  #[test]
  fn time_parts_step_round_and_refuse_numbers_out_of_range() {
    let t = Time::new(23, 59, 0).unwrap();
    assert_eq!(step(t, Part::Minute, 1), Time::new(23, 0, 0).unwrap());
    assert_eq!(step(t, Part::Hour, 1), Time::new(0, 59, 0).unwrap());
    assert_eq!(step(t, Part::Half, 1), Time::new(11, 59, 0).unwrap());
    assert_eq!(with_number(t, Part::Minute, 60, false), None);
    assert_eq!(with_number(t, Part::Hour, 24, false), None);
    assert_eq!(with_number(t, Part::Hour, 7, true), Time::new(19, 59, 0));
    assert_eq!(with_number(t, Part::Hour, 13, true), None);
    let en = DateFormat::new(dovetail::Locale::ENGLISH);
    let twelve = parts(false, true, false);
    assert_eq!(time_text(t, &twelve, true, en), "11:59 PM");
    assert_eq!(
      time_text(t, &parts(true, false, false), false, en),
      "23:59:00"
    );
    let ko = DateFormat::new(dovetail::Locale::parse("ko").unwrap());
    let first = parts(false, true, true);
    assert_eq!(first[0], Part::Half);
    assert_eq!(time_text(t, &first, true, ko), "오후 11:59");
  }
}
