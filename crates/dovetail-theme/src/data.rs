//! `ThemeData`: everything a theme holds (M14, D0019), as Flutter's
//! `ThemeData`.

use std::any::{Any, TypeId};
use std::rc::Rc;
use std::time::Duration;

use dovetail::{Animate, Color, Curve, Edges, FontWeight, Transition};

use crate::color::with_alpha;
use crate::scheme::{Brightness, ColorScheme, DOVETAIL_SLATE};

/// How much of a control's text colour shows over it while the pointer is
/// over it (M32).
const HOVER_LAYER: f32 = 0.08;
/// How much shows while it is pressed (M32).
const PRESSED_LAYER: f32 = 0.16;

/// The size and weight of one kind of text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
  /// Size in logical pixels.
  pub size: f32,
  /// Weight, from 100 to 900.
  pub weight: FontWeight,
}

impl TextStyle {
  /// Text of this size and weight.
  pub const fn new(
    size: f32,
    weight: FontWeight,
  ) -> TextStyle {
    TextStyle { size, weight }
  }
}

/// The kinds of text, by role.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextTheme {
  /// Large headings.
  pub headline: TextStyle,
  /// Titles, such as a dialog's.
  pub title: TextStyle,
  /// Most text. The outermost theme gives it to everything inside.
  pub body: TextStyle,
  /// Smaller text, such as hints and status lines.
  pub body_small: TextStyle,
  /// Text on buttons, tabs and menus.
  pub label: TextStyle,
}

impl TextTheme {
  /// Every style with its size multiplied by `scale`, as the system's text
  /// size asks (M18). The outermost [`Theme`](crate::Theme) does this with
  /// [`text_scale`](dovetail::text_scale).
  pub fn scaled(
    self,
    scale: f32,
  ) -> TextTheme {
    let s = |t: TextStyle| TextStyle { size: t.size * scale, ..t };
    TextTheme {
      headline: s(self.headline),
      title: s(self.title),
      body: s(self.body),
      body_small: s(self.body_small),
      label: s(self.label),
    }
  }
}

impl Default for TextTheme {
  fn default() -> Self {
    TextTheme {
      headline: TextStyle::new(22.0, FontWeight::SEMIBOLD),
      title: TextStyle::new(15.0, FontWeight::SEMIBOLD),
      body: TextStyle::new(14.0, FontWeight::REGULAR),
      body_small: TextStyle::new(12.0, FontWeight::REGULAR),
      // Bold, so buttons stand out.
      label: TextStyle::new(14.0, FontWeight::BOLD),
    }
  }
}

/// Corner radii.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shapes {
  /// Small things: text fields, tabs, menu items.
  pub small: f32,
  /// Buttons and menus.
  pub medium: f32,
  /// Dialogs and cards.
  pub large: f32,
}

impl Default for Shapes {
  fn default() -> Self {
    Shapes { small: 4.0, medium: 6.0, large: 8.0 }
  }
}

/// How long controls take to move (M18), as Material's and Fluent's
/// durations. With less motion set on the system, nothing moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
  /// Small changes: a switch's knob, a check box's tick, a colour.
  pub short: Duration,
  /// Larger changes: a section opening, the theme changing.
  pub medium: Duration,
  /// The curve both use.
  pub curve: Curve,
}

impl Default for Motion {
  fn default() -> Self {
    Motion {
      short: Duration::from_millis(120),
      medium: Duration::from_millis(250),
      curve: Curve::EaseOut,
    }
  }
}

impl Motion {
  /// A transition for small changes.
  pub fn short(&self) -> Transition {
    Transition::new(self.short, self.curve)
  }

  /// A transition for larger changes.
  pub fn medium(&self) -> Transition {
    Transition::new(self.medium, self.curve)
  }

  /// No motion: everything jumps, as with [`Transition::NONE`].
  pub fn none() -> Motion {
    Motion {
      short: Duration::ZERO,
      medium: Duration::ZERO,
      curve: Curve::Linear,
    }
  }
}

/// Space between and inside things, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
  /// The step every other size is a multiple of.
  pub unit: f32,
  /// Room around text inside controls, as a share of the usual: below 1
  /// is more compact, above 1 roomier.
  pub density: f32,
}

impl Default for Spacing {
  fn default() -> Self {
    Spacing { unit: 4.0, density: 1.0 }
  }
}

impl Spacing {
  /// `steps` units, scaled by the density.
  pub fn of(
    &self,
    steps: f32,
  ) -> f32 {
    (steps * self.unit * self.density).round()
  }
}

/// How buttons look, where the theme overrides the colour scheme.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ButtonTheme {
  /// The fill.
  pub background: Option<Color>,
  /// The text.
  pub foreground: Option<Color>,
  /// The corner radius.
  pub radius: Option<f32>,
  /// Room around the text.
  pub padding: Option<Edges>,
  /// The fill while the pointer is over it (M32). By default, the fill
  /// with 8% of the text's colour mixed in.
  pub hover: Option<Color>,
  /// The fill while it is pressed (M32). By default, the fill with 16% of
  /// the text's colour mixed in.
  pub pressed: Option<Color>,
}

/// How buttons with no fill look (M32), such as icon buttons, toolbar
/// buttons and dialogs' outlined buttons, where the theme overrides the
/// colour scheme.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlainButtonTheme {
  /// The text and icons.
  pub text: Option<Color>,
  /// The fill while the pointer is over it, laid over what is behind. By
  /// default, the text's colour at 8%.
  pub hover: Option<Color>,
  /// The fill while it is pressed. By default, the text's colour at 16%.
  pub pressed: Option<Color>,
}

/// How switches look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ToggleTheme {
  /// The track while on.
  pub on: Option<Color>,
  /// The track while off.
  pub off: Option<Color>,
  /// The knob.
  pub knob: Option<Color>,
}

/// How text fields look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextFieldTheme {
  /// The fill.
  pub background: Option<Color>,
  /// The border while the field does not have focus.
  pub border: Option<Color>,
  /// The border while it has focus.
  pub focused_border: Option<Color>,
  /// The corner radius.
  pub radius: Option<f32>,
}

/// How menus and the menu bar look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MenuTheme {
  /// The menu bar.
  pub bar: Option<Color>,
  /// Open menus.
  pub background: Option<Color>,
  /// The highlighted item.
  pub highlight: Option<Color>,
}

/// How tabs and docking panels look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TabTheme {
  /// The tab bar.
  pub bar: Option<Color>,
  /// Tabs that are not chosen. The chosen tab has the surface colour.
  pub tab: Option<Color>,
  /// Lines between panels.
  pub line: Option<Color>,
}

/// How dialogs look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DialogTheme {
  /// The box.
  pub background: Option<Color>,
  /// What darkens the window behind it.
  pub scrim: Option<Color>,
  /// The corner radius.
  pub radius: Option<f32>,
}

/// How check boxes and radio buttons look (M15).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CheckTheme {
  /// The fill of a check box that is on or mixed, and a radio button's dot.
  pub on: Option<Color>,
  /// The mark on that fill.
  pub mark: Option<Color>,
  /// The border while off.
  pub border: Option<Color>,
}

/// How sliders look (M15).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SliderTheme {
  /// The track up to the thumb.
  pub active: Option<Color>,
  /// The rest of the track.
  pub track: Option<Color>,
  /// The thumb.
  pub thumb: Option<Color>,
}

/// How tooltips look (M15).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TooltipTheme {
  /// The box.
  pub background: Option<Color>,
  /// The text.
  pub foreground: Option<Color>,
}

/// How rows in lists, trees and tables look (M16).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RowTheme {
  /// A selected row while its view has focus.
  pub selected: Option<Color>,
  /// The text of a selected row while its view has focus.
  pub selected_text: Option<Color>,
  /// A selected row while its view does not have focus.
  pub selected_idle: Option<Color>,
  /// A row under the pointer.
  pub hover: Option<Color>,
  /// The line around the row the keyboard is on.
  pub current: Option<Color>,
  /// Table headers.
  pub header: Option<Color>,
  /// Lines between headers, and where dragged rows will go.
  pub line: Option<Color>,
  /// How tall a row is, in logical pixels.
  pub height: Option<f32>,
}

/// The colours and height of rows, as [`ThemeData::row_look`] gives them
/// (M16).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowLook {
  /// A selected row while its view has focus.
  pub selected: Color,
  /// The text of a selected row while its view has focus.
  pub selected_text: Color,
  /// A selected row while its view does not have focus.
  pub selected_idle: Color,
  /// A row under the pointer.
  pub hover: Color,
  /// The line around the row the keyboard is on.
  pub current: Color,
  /// Table headers.
  pub header: Color,
  /// Lines between headers, and where dragged rows will go.
  pub line: Color,
  /// How tall a row is.
  pub height: f32,
}

/// Values an application adds to a theme for its own widgets, by type,
/// as Flutter's `ThemeExtension`.
#[derive(Clone, Default)]
pub struct Extensions(Rc<Vec<(TypeId, Rc<dyn Any>)>>);

impl std::fmt::Debug for Extensions {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    write!(f, "Extensions({})", self.0.len())
  }
}

impl PartialEq for Extensions {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    Rc::ptr_eq(&self.0, &other.0)
      || (self.0.len() == other.0.len()
        && self
          .0
          .iter()
          .zip(other.0.iter())
          .all(|(a, b)| a.0 == b.0 && Rc::ptr_eq(&a.1, &b.1)))
  }
}

impl Extensions {
  /// The extension of type `T`, if the theme has one.
  pub fn get<T: 'static>(&self) -> Option<&T> {
    self
      .0
      .iter()
      .find(|(t, _)| *t == TypeId::of::<T>())
      .and_then(|(_, v)| v.downcast_ref())
  }

  /// These extensions with `value` added, or put in place of one of the
  /// same type.
  pub fn with<T: 'static>(
    &self,
    value: T,
  ) -> Extensions {
    let mut list: Vec<(TypeId, Rc<dyn Any>)> = self
      .0
      .iter()
      .filter(|(t, _)| *t != TypeId::of::<T>())
      .cloned()
      .collect();
    list.push((TypeId::of::<T>(), Rc::new(value)));
    Extensions(Rc::new(list))
  }
}

/// How toggle buttons, button groups and tool palettes look (M25).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroupTheme {
  /// Behind a group's buttons.
  pub background: Option<Color>,
  /// A button that is pressed: on, or chosen.
  pub pressed: Option<Color>,
  /// Text and icons on a pressed button.
  pub pressed_text: Option<Color>,
  /// The line round a group.
  pub border: Option<Color>,
}

/// How a calendar looks (M25).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CalendarTheme {
  /// The ring round today.
  pub today: Option<Color>,
  /// The chosen day.
  pub chosen: Option<Color>,
  /// Text on the chosen day.
  pub chosen_text: Option<Color>,
  /// Days of the months before and after.
  pub outside: Option<Color>,
}

/// How a colour picker looks (M25).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColourPickerTheme {
  /// The ring that marks the chosen point and the slider handles.
  pub ring: Option<Color>,
  /// The light squares behind a colour that is not solid.
  pub check_light: Option<Color>,
  /// The dark squares behind it.
  pub check_dark: Option<Color>,
}

/// A filled button, as [`ThemeData::button_look`] gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonLook {
  /// The fill.
  pub background: Color,
  /// The text and icons on it.
  pub text: Color,
  /// Corner radius.
  pub radius: f32,
  /// Room round the content.
  pub padding: Edges,
  /// The fill while the pointer is over it (M32).
  pub hover: Color,
  /// The fill while it is pressed (M32).
  pub pressed: Color,
}

/// A button with no fill, such as an icon button or a toolbar button, as
/// [`ThemeData::plain_button_look`] gives it (M32).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlainButtonLook {
  /// The text and icons on it.
  pub text: Color,
  /// The fill while the pointer is over it.
  pub hover: Color,
  /// The fill while it is pressed.
  pub pressed: Color,
}

/// A control that cannot be used now, as [`ThemeData::disabled_look`] gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisabledLook {
  /// The fill.
  pub background: Color,
  /// The text and marks on it.
  pub text: Color,
}

/// A switch, as [`ThemeData::toggle_look`] gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToggleLook {
  /// The track when on.
  pub on: Color,
  /// The track when off.
  pub off: Color,
  /// The knob.
  pub knob: Color,
}

/// A text field, as [`ThemeData::text_field_look`] gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextFieldLook {
  /// The fill.
  pub background: Color,
  /// The border.
  pub border: Color,
  /// The border while it has focus.
  pub focused_border: Color,
  /// Corner radius.
  pub radius: f32,
}

/// Menus, as [`ThemeData::menu_look`] gives them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuLook {
  /// The menu bar.
  pub bar: Color,
  /// An open menu.
  pub background: Color,
  /// A highlighted item.
  pub highlight: Color,
}

/// Tabs, as [`ThemeData::tab_look`] gives them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabLook {
  /// A tab bar.
  pub bar: Color,
  /// Tabs that are not chosen.
  pub tab: Color,
  /// Lines between panels.
  pub line: Color,
}

/// A check box or radio button, as [`ThemeData::check_look`] gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CheckLook {
  /// The fill when on.
  pub on: Color,
  /// The mark on it.
  pub mark: Color,
  /// The border when off.
  pub border: Color,
}

/// A slider, as [`ThemeData::slider_look`] gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderLook {
  /// The track up to the thumb.
  pub active: Color,
  /// The rest of the track.
  pub track: Color,
  /// The thumb.
  pub thumb: Color,
}

/// A tooltip, as [`ThemeData::tooltip_look`] gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooltipLook {
  /// The box.
  pub background: Color,
  /// The text.
  pub text: Color,
  /// Corner radius.
  pub radius: f32,
}

/// A colour picker, as [`ThemeData::colour_picker_look`] gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColourPickerLook {
  /// The ring round the chosen point and the handles.
  pub ring: Color,
  /// The light squares behind colours that are not solid.
  pub check_light: Color,
  /// The dark squares behind colours that are not solid.
  pub check_dark: Color,
}

/// A dialog, as [`ThemeData::dialog_look`] gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialogLook {
  /// The box.
  pub background: Color,
  /// The scrim behind it.
  pub scrim: Color,
  /// Corner radius.
  pub radius: f32,
}

/// Resolved colours for toggle buttons, groups and palettes (M25).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupLook {
  /// Behind a group's buttons.
  pub background: Color,
  /// A pressed button.
  pub pressed: Color,
  /// Text on a pressed button.
  pub pressed_text: Color,
  /// Text on a button that is not pressed.
  pub text: Color,
  /// The line round a group.
  pub border: Color,
  /// Corner radius.
  pub radius: f32,
}

/// Resolved colours for a calendar (M25).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalendarLook {
  /// The ring round today.
  pub today: Color,
  /// The chosen day.
  pub chosen: Color,
  /// Text on the chosen day.
  pub chosen_text: Color,
  /// Days of the months before and after.
  pub outside: Color,
  /// Other days.
  pub text: Color,
  /// The day the keyboard or pointer is on.
  pub hover: Color,
}

/// How rich text looks (M26), where the theme overrides the usual.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RichTextTheme {
  /// Links' colour.
  pub link: Option<Color>,
  /// The size of each heading level, from 1.
  pub headings: Option<[f32; 6]>,
  /// Space after each paragraph.
  pub paragraph_space: Option<f32>,
}

/// Resolved sizes and colours for rich text (M26).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RichTextLook {
  /// Body text's size.
  pub size: f32,
  /// The size of each heading level, from 1.
  pub headings: [f32; 6],
  /// Links' colour.
  pub link: Color,
  /// How far each level of a list is indented.
  pub indent: f32,
  /// Space after each paragraph.
  pub paragraph_space: f32,
}

/// Everything a theme holds: colours, text, shapes, spacing, the look of
/// each kind of control, and the application's own extensions.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeData {
  /// The colours, by role.
  pub colors: ColorScheme,
  /// The kinds of text.
  pub text: TextTheme,
  /// Corner radii.
  pub shapes: Shapes,
  /// Space between and inside things.
  pub spacing: Spacing,
  /// How long controls take to move (M18).
  pub motion: Motion,
  /// Buttons.
  pub button: ButtonTheme,
  /// Buttons with no fill (M32).
  pub plain_button: PlainButtonTheme,
  /// Switches.
  pub toggle: ToggleTheme,
  /// Text fields.
  pub text_field: TextFieldTheme,
  /// Menus and the menu bar.
  pub menu: MenuTheme,
  /// Tabs and docking panels.
  pub tabs: TabTheme,
  /// Dialogs.
  pub dialog: DialogTheme,
  /// Check boxes and radio buttons (M15).
  pub check: CheckTheme,
  /// Sliders (M15).
  pub slider: SliderTheme,
  /// Tooltips (M15).
  pub tooltip: TooltipTheme,
  /// Rows in lists, trees and tables (M16).
  pub rows: RowTheme,
  /// Toggle buttons, button groups and tool palettes (M25).
  pub group: GroupTheme,
  /// Calendars (M25).
  pub calendar: CalendarTheme,
  /// Colour pickers (M25).
  pub colour_picker: ColourPickerTheme,
  /// Rich text (M26).
  pub rich_text: RichTextTheme,
  /// The application's own values.
  pub extensions: Extensions,
}

impl Default for ThemeData {
  fn default() -> Self {
    ThemeData::light()
  }
}

impl ThemeData {
  /// A theme from a seed colour (see [`ColorScheme::from_seed`]), with the
  /// usual text, shapes and spacing.
  pub fn from_seed(
    seed: Color,
    brightness: Brightness,
  ) -> ThemeData {
    ThemeData::from_scheme(ColorScheme::from_seed(seed, brightness))
  }

  /// A theme with these colours, and the usual text, shapes and spacing.
  pub fn from_scheme(colors: ColorScheme) -> ThemeData {
    ThemeData {
      colors,
      text: TextTheme::default(),
      shapes: Shapes::default(),
      spacing: Spacing::default(),
      motion: Motion::default(),
      button: ButtonTheme::default(),
      plain_button: PlainButtonTheme::default(),
      toggle: ToggleTheme::default(),
      text_field: TextFieldTheme::default(),
      menu: MenuTheme::default(),
      tabs: TabTheme::default(),
      dialog: DialogTheme::default(),
      check: CheckTheme::default(),
      slider: SliderTheme::default(),
      tooltip: TooltipTheme::default(),
      rows: RowTheme::default(),
      group: GroupTheme::default(),
      calendar: CalendarTheme::default(),
      colour_picker: ColourPickerTheme::default(),
      rich_text: RichTextTheme::default(),
      extensions: Extensions::default(),
    }
  }

  /// Dovetail's light theme, from its own deep slate blue, which it keeps
  /// as the primary colour. Made once per thread.
  pub fn light() -> ThemeData {
    thread_local! {
      static LIGHT: ThemeData = ThemeData::from_scheme(ColorScheme::from_seed_fidelity(
        DOVETAIL_SLATE,
        Brightness::Light,
      ));
    }
    LIGHT.with(Clone::clone)
  }

  /// Dovetail's dark theme, from its own deep slate blue.
  pub fn dark() -> ThemeData {
    thread_local! {
      static DARK: ThemeData = ThemeData::from_seed(DOVETAIL_SLATE, Brightness::Dark);
    }
    DARK.with(Clone::clone)
  }

  /// This theme with as much contrast as it can have (see
  /// [`ColorScheme::high_contrast`]).
  pub fn high_contrast(mut self) -> ThemeData {
    self.colors = self.colors.high_contrast();
    self
  }

  /// This theme with an extension added (see [`Extensions::with`]).
  pub fn with_extension<T: 'static>(
    mut self,
    value: T,
  ) -> ThemeData {
    self.extensions = self.extensions.with(value);
    self
  }

  /// True for a dark theme.
  pub fn is_dark(&self) -> bool {
    self.colors.brightness == Brightness::Dark
  }

  // --- Resolved looks, for controls --------------------------------------

  /// A filled button's fill, text, radius and padding.
  pub fn button_look(&self) -> ButtonLook {
    let c = &self.colors;
    let background = self.button.background.unwrap_or(c.primary);
    let text = self.button.foreground.unwrap_or(c.on_primary);
    ButtonLook {
      background,
      text,
      radius: self.button.radius.unwrap_or(self.shapes.medium),
      padding: self
        .button
        .padding
        .unwrap_or(Edges::xy(self.spacing.of(3.5), self.spacing.of(1.75))),
      // The text mixed into the fill, as a layer over it would be.
      hover: self
        .button
        .hover
        .unwrap_or_else(|| background.animate(&text, HOVER_LAYER)),
      pressed: self
        .button
        .pressed
        .unwrap_or_else(|| background.animate(&text, PRESSED_LAYER)),
    }
  }

  /// A button with no fill: its text, and its fill under the pointer and
  /// while pressed, a layer of the text's colour (M32).
  pub fn plain_button_look(&self) -> PlainButtonLook {
    let plain = &self.plain_button;
    let text = plain.text.unwrap_or(self.colors.on_surface);
    PlainButtonLook {
      text,
      hover: plain
        .hover
        .unwrap_or_else(|| with_alpha(text, HOVER_LAYER)),
      pressed: plain
        .pressed
        .unwrap_or_else(|| with_alpha(text, PRESSED_LAYER)),
    }
  }

  /// A control that cannot be used now: its fill and text.
  pub fn disabled_look(&self) -> DisabledLook {
    let c = &self.colors;
    DisabledLook {
      background: with_alpha(c.on_surface, 0.12),
      text: with_alpha(c.on_surface, 0.38),
    }
  }

  /// A switch's track on, track off, and knob.
  pub fn toggle_look(&self) -> ToggleLook {
    let c = &self.colors;
    ToggleLook {
      on: self.toggle.on.unwrap_or(c.primary),
      off: self.toggle.off.unwrap_or(c.outline),
      knob: self.toggle.knob.unwrap_or(c.surface),
    }
  }

  /// A text field's fill, border, border with focus, and radius.
  pub fn text_field_look(&self) -> TextFieldLook {
    let c = &self.colors;
    TextFieldLook {
      background: self.text_field.background.unwrap_or(c.surface),
      border: self.text_field.border.unwrap_or(c.outline),
      focused_border: self
        .text_field
        .focused_border
        .unwrap_or(c.primary),
      radius: self
        .text_field
        .radius
        .unwrap_or(self.shapes.small),
    }
  }

  /// The menu bar, an open menu, and a highlighted item.
  pub fn menu_look(&self) -> MenuLook {
    let c = &self.colors;
    MenuLook {
      bar: self.menu.bar.unwrap_or(c.surface_container),
      background: self
        .menu
        .background
        .unwrap_or(c.surface_container_low),
      highlight: self.menu.highlight.unwrap_or(c.primary_container),
    }
  }

  /// A tab bar, tabs that are not chosen, and lines between panels.
  pub fn tab_look(&self) -> TabLook {
    let c = &self.colors;
    TabLook {
      bar: self.tabs.bar.unwrap_or(c.surface_container),
      tab: self
        .tabs
        .tab
        .unwrap_or(c.surface_container_highest),
      line: self.tabs.line.unwrap_or(c.outline_variant),
    }
  }

  /// A check box or radio button: the fill when on, the mark on it, and
  /// the border when off.
  pub fn check_look(&self) -> CheckLook {
    let c = &self.colors;
    CheckLook {
      on: self.check.on.unwrap_or(c.primary),
      mark: self.check.mark.unwrap_or(c.on_primary),
      border: self.check.border.unwrap_or(c.on_surface_variant),
    }
  }

  /// A slider: the track up to the thumb, the rest, and the thumb.
  pub fn slider_look(&self) -> SliderLook {
    let c = &self.colors;
    SliderLook {
      active: self.slider.active.unwrap_or(c.primary),
      track: self
        .slider
        .track
        .unwrap_or(c.surface_container_highest),
      thumb: self.slider.thumb.unwrap_or(c.primary),
    }
  }

  /// A tooltip's box, text and corner radius: dark on a light theme and
  /// light on a dark one, so it stands out from what it is over.
  pub fn tooltip_look(&self) -> TooltipLook {
    let c = &self.colors;
    TooltipLook {
      background: self.tooltip.background.unwrap_or(c.on_surface),
      text: self.tooltip.foreground.unwrap_or(c.surface),
      radius: self.shapes.small,
    }
  }

  /// Rows in lists, trees and tables (M16): a selected row is filled with
  /// the primary container while its view has focus, and more quietly
  /// when it does not.
  pub fn row_look(&self) -> RowLook {
    let c = &self.colors;
    let r = &self.rows;
    RowLook {
      selected: r.selected.unwrap_or(c.primary_container),
      selected_text: r.selected_text.unwrap_or(c.on_primary_container),
      selected_idle: r
        .selected_idle
        .unwrap_or(c.surface_container_highest),
      hover: r.hover.unwrap_or(c.surface_container),
      current: r.current.unwrap_or(c.primary),
      header: r.header.unwrap_or(c.surface_container_low),
      line: r.line.unwrap_or(c.outline_variant),
      height: r.height.unwrap_or(self.spacing.of(6.5)),
    }
  }

  /// Toggle buttons, button groups and tool palettes (M25): what is behind
  /// a group, a pressed button, the text on it, the text on one that is
  /// not pressed, the line round a group, and the corner radius.
  pub fn group_look(&self) -> GroupLook {
    let c = &self.colors;
    let g = &self.group;
    GroupLook {
      background: g.background.unwrap_or(c.surface_container),
      pressed: g.pressed.unwrap_or(c.secondary_container),
      pressed_text: g.pressed_text.unwrap_or(c.on_secondary_container),
      text: c.on_surface,
      border: g.border.unwrap_or(c.outline_variant),
      radius: self.shapes.small,
    }
  }

  /// A calendar (M25).
  pub fn calendar_look(&self) -> CalendarLook {
    let c = &self.colors;
    let k = &self.calendar;
    CalendarLook {
      today: k.today.unwrap_or(c.primary),
      chosen: k.chosen.unwrap_or(c.primary),
      chosen_text: k.chosen_text.unwrap_or(c.on_primary),
      outside: k.outside.unwrap_or(c.on_surface_variant),
      text: c.on_surface,
      hover: c.surface_container_highest,
    }
  }

  /// A colour picker (M25): the ring round the chosen point and handles,
  /// and the two colours of the squares behind colours that are not solid.
  pub fn colour_picker_look(&self) -> ColourPickerLook {
    let c = &self.colors;
    let p = &self.colour_picker;
    ColourPickerLook {
      ring: p.ring.unwrap_or(c.on_surface),
      check_light: p.check_light.unwrap_or(c.surface),
      check_dark: p
        .check_dark
        .unwrap_or(c.surface_container_highest),
    }
  }

  /// Rich text (M26): body text at the body size, headings from the
  /// headline size down to it, links in the primary colour.
  pub fn rich_text_look(&self) -> RichTextLook {
    let body = self.text.body.size;
    let top = self.text.headline.size.max(body * 1.6);
    let step = (top - body) / 5.0;
    let r = &self.rich_text;
    RichTextLook {
      size: body,
      headings: r.headings.unwrap_or_else(|| {
        std::array::from_fn(|i| (top - step * i as f32).max(body))
      }),
      link: r.link.unwrap_or(self.colors.primary),
      indent: body * 1.8,
      paragraph_space: r.paragraph_space.unwrap_or((body * 0.5).round()),
    }
  }

  /// A dialog's box, the scrim behind it, and its corner radius.
  pub fn dialog_look(&self) -> DialogLook {
    let c = &self.colors;
    DialogLook {
      background: self
        .dialog
        .background
        .unwrap_or(c.surface_container_high),
      scrim: self.dialog.scrim.unwrap_or(c.scrim),
      radius: self.dialog.radius.unwrap_or(self.shapes.large),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  const RED: Color = Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };
  const GREEN: Color = Color { r: 0.0, g: 1.0, b: 0.0, a: 1.0 };

  #[test]
  fn hover_and_pressed_are_made_from_the_fill_and_text_unless_set() {
    let mut theme = ThemeData::light();
    let look = theme.button_look();
    assert_eq!(look.hover, look.background.animate(&look.text, HOVER_LAYER));
    assert_eq!(
      look.pressed,
      look.background.animate(&look.text, PRESSED_LAYER)
    );
    // A theme that sets only the fill gets layers made from it.
    theme.button.background = Some(RED);
    let look = theme.button_look();
    assert_eq!(look.hover, RED.animate(&look.text, HOVER_LAYER));
    theme.button.hover = Some(GREEN);
    theme.button.pressed = Some(RED);
    let look = theme.button_look();
    assert_eq!((look.hover, look.pressed), (GREEN, RED));
  }

  #[test]
  fn a_plain_button_s_layers_follow_its_text_unless_set() {
    let mut theme = ThemeData::dark();
    let look = theme.plain_button_look();
    assert_eq!(look.text, theme.colors.on_surface);
    assert_eq!(look.hover, with_alpha(look.text, HOVER_LAYER));
    theme.plain_button.text = Some(RED);
    let look = theme.plain_button_look();
    assert_eq!(look.pressed, with_alpha(RED, PRESSED_LAYER));
    theme.plain_button.hover = Some(GREEN);
    theme.plain_button.pressed = Some(GREEN);
    let look = theme.plain_button_look();
    assert_eq!((look.text, look.hover, look.pressed), (RED, GREEN, GREEN));
  }
}
