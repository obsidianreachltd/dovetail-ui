//! Values a control can read and set, whether they are kept in a signal or
//! a setting (M37, D0049).

use std::any::Any;
use std::fmt;
use std::rc::Rc;
use std::str::FromStr;

use crate::{Setting, Signal};

/// A value that can be read and set: a [`Signal`] or a [`Setting`]. A
/// control's `bind` property takes any of them, as a [`Binding`].
pub trait Bind<T>: Copy + PartialEq + 'static {
  /// The value now. Read while a component builds, it builds the component
  /// again when the value changes.
  fn get(self) -> T;

  /// Sets the value.
  fn set(
    self,
    value: T,
  );
}

impl<T: Clone + 'static> Bind<T> for Signal<T> {
  fn get(self) -> T {
    Signal::get(self)
  }

  fn set(
    self,
    value: T,
  ) {
    Signal::set(self, value);
  }
}

impl<T: FromStr + fmt::Display + 'static> Bind<T> for Setting<T> {
  fn get(self) -> T {
    Setting::get(self)
  }

  fn set(
    self,
    value: T,
  ) {
    Setting::set(self, value);
  }
}

/// What a binding reads and sets.
trait Source<T> {
  fn get(&self) -> T;
  fn set(
    &self,
    value: T,
  );
  /// True when `other` reads and sets the same value, the same way.
  fn same(
    &self,
    other: &dyn Any,
  ) -> bool;
  fn as_any(&self) -> &dyn Any;
}

/// A signal or setting, held as itself.
struct Held<B>(B);

impl<T, B: Bind<T>> Source<T> for Held<B> {
  fn get(&self) -> T {
    self.0.get()
  }

  fn set(
    &self,
    value: T,
  ) {
    self.0.set(value);
  }

  fn same(
    &self,
    other: &dyn Any,
  ) -> bool {
    other
      .downcast_ref::<Held<B>>()
      .is_some_and(|other| other.0 == self.0)
  }

  fn as_any(&self) -> &dyn Any {
    self
  }
}

/// A value's place in a list of values (`Binding::index_in`).
struct Place<T> {
  value: Binding<T>,
  values: Vec<T>,
}

impl<T: PartialEq + Clone + 'static> Source<Option<usize>> for Place<T> {
  fn get(&self) -> Option<usize> {
    let now = self.value.get()?;
    self.values.iter().position(|v| *v == now)
  }

  fn set(
    &self,
    place: Option<usize>,
  ) {
    if let Some(value) = place.and_then(|i| self.values.get(i)) {
      self.value.set(value.clone());
    }
  }

  fn same(
    &self,
    other: &dyn Any,
  ) -> bool {
    other
      .downcast_ref::<Place<T>>()
      .is_some_and(|o| o.value == self.value && o.values == self.values)
  }

  fn as_any(&self) -> &dyn Any {
    self
  }
}

/// A value a control shows and sets: a [`Signal`] or [`Setting`], or
/// nothing. Made with `From`, so a `bind` property takes a signal or a
/// setting as it is. The default binds nothing, and the control uses its
/// `value` and `on_change` instead.
///
/// Two bindings are equal when they read and set the same value the same
/// way, so a parent that makes one on each build does not build its
/// control again.
pub struct Binding<T>(Option<Rc<dyn Source<T>>>);

impl<T> Binding<T> {
  /// True when this binds a value.
  pub fn is_bound(&self) -> bool {
    self.0.is_some()
  }

  /// The value bound, or `None` when this binds nothing.
  pub fn get(&self) -> Option<T> {
    self.0.as_ref().map(|s| s.get())
  }

  /// Sets the value bound. Does nothing when this binds nothing.
  pub fn set(
    &self,
    value: T,
  ) {
    if let Some(source) = &self.0 {
      source.set(value);
    }
  }
}

impl<T: PartialEq + Clone + 'static> Binding<T> {
  /// The place of `value` in `values`, for a `Select` whose options are
  /// `values` in that order: it shows the option of the value now, and
  /// choosing an option sets its value. A value not in `values` shows
  /// nothing chosen.
  pub fn index_in(
    value: impl Into<Binding<T>>,
    values: impl Into<Vec<T>>,
  ) -> Binding<Option<usize>> {
    Binding(Some(Rc::new(Place {
      value: value.into(),
      values: values.into(),
    })))
  }
}

impl<T, B: Bind<T>> From<B> for Binding<T> {
  fn from(value: B) -> Self {
    Binding(Some(Rc::new(Held(value))))
  }
}

impl<T> Default for Binding<T> {
  fn default() -> Self {
    Binding(None)
  }
}

impl<T> Clone for Binding<T> {
  fn clone(&self) -> Self {
    Binding(self.0.clone())
  }
}

impl<T> PartialEq for Binding<T> {
  fn eq(
    &self,
    other: &Self,
  ) -> bool {
    match (&self.0, &other.0) {
      (None, None) => true,
      (Some(a), Some(b)) => a.same(b.as_any()),
      _ => false,
    }
  }
}

impl<T> fmt::Debug for Binding<T> {
  fn fmt(
    &self,
    f: &mut fmt::Formatter<'_>,
  ) -> fmt::Result {
    f.write_str(if self.is_bound() {
      "Binding(bound)"
    } else {
      "Binding(none)"
    })
  }
}
