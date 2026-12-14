//! The locale in the tree (M22): the system's, or one an application
//! chooses, given to everything inside a [`Localised`] as a theme is.

use std::cell::Cell;
use std::rc::Rc;

use dovetail_core::{
  Children, KeyCode, KeyEvent, LayoutDirection, Locale, NamedKey, Signal, View,
  provide_context, system_format_locale, system_locale, use_context, use_state,
};

use dovetail_macros::component;

use crate::cldr;

/// The locales a [`Localised`] gives: one for messages, one for formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Locales {
  messages: Locale,
  formats: Locale,
}

/// What a [`Localised`] provides: its locales as a signal, so that the
/// components that read them are built again when they change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Given(Signal<Locales>);

/// Gives a locale to everything inside it, for messages, formats and the
/// direction of the layout.
///
/// - With no `locale`, it follows the system's: the language the user
///   reads the system in for messages, and the locale of their region
///   settings for numbers and dates. When the user changes them, the
///   components that read them are built again.
/// - With a `locale`, it uses that one for both, as an application does
///   that lets its users choose a language. Changing it builds again the
///   components that read it.
/// - Inside another `Localised`, it overrides the locale for its
///   children, and adds nothing to the layout.
///
/// A price written in German, whatever the system's locale:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Locale, Tree, View};
/// use dovetail_locale::{Localised, NumberFormat};
/// use dovetail_macros::{component, ui};
///
/// /// Writes a price in the locale around it.
/// #[component]
/// fn Price(amount: f64) -> View {
///   View::text(NumberFormat::current().fixed(amount, 2))
/// }
///
/// #[component]
/// fn App() -> View {
///   let german = Locale::parse("de").unwrap();
///   ui! { Localised { locale: Some(german), Price { amount: 1234.5 } } }
/// }
///
/// let mut tree = Tree::new();
/// tree.mount(ui! { App {} });
/// let localised = tree.children(tree.root().unwrap())[0];
/// let price = tree.children(localised)[0];
/// assert_eq!(tree.output(price), Some(&View::text("1.234,50")));
/// ```
#[component]
pub fn Localised(
  #[prop(default)] locale: Option<Locale>,
  children: Children,
) -> View {
  let chosen = match locale {
    Some(l) => Locales { messages: l, formats: l },
    None => Locales {
      messages: system_locale(),
      formats: system_format_locale(),
    },
  };
  let signal = use_state(|| chosen);
  // The locales last given, kept apart from the signal so that this
  // component does not read it.
  let given = use_state(|| Rc::new(Cell::new(chosen))).get();
  if given.get() != chosen {
    given.set(chosen);
    signal.set(chosen);
  }
  provide_context(Given(signal));
  // Layout reads the direction this provides (M22).
  provide_context(direction_of(chosen.messages));
  View::fragment(children)
}

/// The locales of the nearest [`Localised`], or the system's when there
/// is none.
fn locales() -> Locales {
  match use_context::<Given>() {
    Some(Given(signal)) => signal.get(),
    None => Locales {
      messages: system_locale(),
      formats: system_format_locale(),
    },
  }
}

/// The locale for messages of the component that is building: the
/// nearest [`Localised`]'s, or the system's language when there is none.
/// The component is built again when it changes.
pub fn locale() -> Locale {
  locales().messages
}

/// The locale for numbers and dates of the component that is building:
/// the nearest [`Localised`]'s, or the system's region settings when there
/// is none. The component is built again when it changes.
pub fn format_locale() -> Locale {
  locales().formats
}

/// The direction the layout of the component that is building runs: right
/// to left for a locale such as Arabic or Hebrew. The component is built
/// again when it changes.
pub fn layout_direction() -> LayoutDirection {
  direction_of(locale())
}

/// `event` as a control written for left to right reads it (M22). In a
/// right-to-left layout, Left and Right are swapped: a control that goes
/// to its next item with Right then goes there with Left, which is the
/// side the next item is on. Every other key is unchanged.
///
/// Read the direction while the control builds, with
/// [`layout_direction`], and swap each key in its handler:
/// `let event = &mirror_key(event, direction);`.
///
/// In Arabic, which runs right to left, Left is read as Right:
///
/// ```
/// use dovetail_core::{KeyCode, KeyEvent, NamedKey};
/// use dovetail_locale::{Locale, direction_of, mirror_key};
///
/// let arabic = direction_of(Locale::parse("ar").unwrap());
/// assert!(arabic.is_right_to_left());
/// let left = KeyEvent::named(NamedKey::ArrowLeft);
/// let read = mirror_key(&left, arabic);
/// assert_eq!(read.key, KeyCode::Named(NamedKey::ArrowRight));
/// ```
pub fn mirror_key(
  event: &KeyEvent,
  direction: LayoutDirection,
) -> KeyEvent {
  let mut event = event.clone();
  if direction.is_right_to_left() {
    event.key = match event.key {
      KeyCode::Named(NamedKey::ArrowLeft) => {
        KeyCode::Named(NamedKey::ArrowRight)
      },
      KeyCode::Named(NamedKey::ArrowRight) => {
        KeyCode::Named(NamedKey::ArrowLeft)
      },
      other => other,
    };
  }
  event
}

/// The direction a layout in `locale` runs, from the CLDR's data. A
/// locale the data does not have runs as its language does, or left to
/// right.
pub fn direction_of(locale: Locale) -> LayoutDirection {
  if cldr::find(&locale.to_string()).rtl {
    LayoutDirection::RightToLeft
  } else {
    LayoutDirection::LeftToRight
  }
}
