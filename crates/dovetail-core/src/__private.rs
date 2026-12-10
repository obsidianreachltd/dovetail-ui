//! Support for code that `#[component]` and `ui!` generate. Not for direct
//! use: it may change in any release.
//!
//! A component's generated properties builder tracks which required
//! properties are set in its type parameters, with [`Unset`] and [`Set`].
//! Leaving one out makes `build` unavailable, and the compiler reports the
//! missing property by name.

/// A required property that has not been given yet.
#[derive(Debug)]
pub struct Unset;

/// A required property that has been given.
#[derive(Debug)]
pub struct Set;

pub use crate::view::View;

/// Turns anything that can be shown into a view, for `"text"` and `{expr}`
/// nodes in `ui!`.
pub fn into_view(value: impl Into<View>) -> View {
  value.into()
}

/// A value for a `Callback<T>` property: a `Callback<T>` that is passed on,
/// or a function or closure that takes a `T` (D0047). A closure written in
/// `ui!` goes to a setter that takes `impl Fn(T)` instead, so its argument
/// types are inferred.
#[diagnostic::on_unimplemented(
  message = "`{Self}` cannot be given to a property that takes a `Callback<{T}>`",
  label = "not a `Callback<{T}>`, or a function that takes a `{T}`"
)]
pub trait IntoCallback<T> {
  /// The callback.
  fn into_callback(self) -> crate::view::Callback<T>;
}

impl<T> IntoCallback<T> for crate::view::Callback<T> {
  fn into_callback(self) -> crate::view::Callback<T> {
    self
  }
}

#[diagnostic::do_not_recommend]
impl<T, F: Fn(T) + 'static> IntoCallback<T> for F {
  fn into_callback(self) -> crate::view::Callback<T> {
    crate::view::Callback::new(self)
  }
}
