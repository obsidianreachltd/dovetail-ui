//! Procedural macros for Dovetail UI: `#[component]` and `ui!`, and the
//! build-time half of `dovetail_locale`'s `messages!` and `tr!`.
//!
//! The macros generate code that calls `dovetail-core` through the path
//! `::dovetail`, which the `dovetail-ui` facade provides. A crate that uses
//! `dovetail-core` directly adds `extern crate dovetail_core as dovetail;`.
//!
//! Nothing is parsed at run time: both macros expand to plain M02 calls.
//! See docs/architecture/syntax.md for the grammar and the expansion.
//!
//! A component, built in a tree with no window:
//!
//! ```
//! # extern crate dovetail_core as dovetail;
//! use dovetail::{Tree, View};
//! use dovetail_macros::{component, ui};
//!
//! #[component]
//! fn Greeting(name: &'static str) -> View {
//!   ui! { { format!("Hello, {name}") } }
//! }
//!
//! let mut tree = Tree::new();
//! tree.mount(ui! { Greeting { name: "Ada" } });
//! let root = tree.root().unwrap();
//! assert_eq!(tree.output(root), Some(&View::text("Hello, Ada")));
//! ```

mod component;
mod messages;
mod ui;

use proc_macro::TokenStream;

/// Turns a function into a component.
///
/// A greeting with a required name and a choice that defaults to off:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Tree, View};
/// use dovetail_macros::{component, ui};
///
/// #[component]
/// pub fn Greeting(
///   #[prop(into)] name: String,
///   #[prop(default)] excited: bool,
/// ) -> View {
///   ui! { { format!("Hello, {name}{}", if excited { "!" } else { "" }) } }
/// }
///
/// let mut tree = Tree::new();
/// tree.mount(ui! { Greeting { name: "Ada", excited: true } });
/// let root = tree.root().unwrap();
/// assert_eq!(tree.output(root), Some(&View::text("Hello, Ada!")));
/// // The properties are a struct with one field for each.
/// let props = tree.props::<Greeting>(root).unwrap();
/// assert_eq!(props.name, "Ada");
/// ```
///
/// - The function's parameters are the component's properties. A property
///   is required unless it has `#[prop(default)]` or
///   `#[prop(default = expr)]`. A property named `children` of type
///   `Children` defaults to no children.
/// - A property takes a value of its exact type. With `#[prop(into)]` it
///   takes anything that converts into it, such as `"text"` for `String`.
/// - A property of type `Callback<T>` takes a closure.
/// - The body is the component's build. It may call `use_state`.
/// - It generates a component type with the function's name, and a
///   `<Name>Props` struct with one public field per property.
#[proc_macro_attribute]
pub fn component(
  attr: TokenStream,
  item: TokenStream,
) -> TokenStream {
  component::expand(attr.into(), item.into())
    .unwrap_or_else(syn::Error::into_compile_error)
    .into()
}

/// Declares a view.
///
/// A component with children, text, a list made with `for` and a part
/// shown with `if`:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Children, Tree, View};
/// use dovetail_macros::{component, ui};
///
/// #[component]
/// fn Group(children: Children) -> View {
///   View::fragment(children)
/// }
///
/// #[component]
/// fn Item(name: &'static str) -> View {
///   View::text(name)
/// }
///
/// #[component]
/// fn Shopping(items: Vec<&'static str>) -> View {
///   ui! {
///     Group {
///       "To buy"
///       for item in items.clone(), key = item { Item { name: item } }
///       if items.is_empty() { "Nothing" }
///     }
///   }
/// }
///
/// let mut tree = Tree::new();
/// tree.mount(ui! { Shopping { items: vec!["Bread", "Milk"] } });
/// // Shopping, Group and two of Item.
/// assert_eq!(tree.len(), 4);
/// ```
#[proc_macro]
pub fn ui(input: TokenStream) -> TokenStream {
  ui::expand(input.into())
    .unwrap_or_else(syn::Error::into_compile_error)
    .into()
}

/// The package's message files, `messages/<tag>.ftl`, as a list of tags
/// and texts. `dovetail_locale::messages!` uses it; call that instead.
#[doc(hidden)]
#[proc_macro]
pub fn embed_messages(input: TokenStream) -> TokenStream {
  messages::embed(input.into())
    .unwrap_or_else(syn::Error::into_compile_error)
    .into()
}

/// Checks that `messages/en.ftl` has a message and that its placeholders
/// are the names given. `dovetail_locale::tr!` uses it; call that instead.
#[doc(hidden)]
#[proc_macro]
pub fn check_message(input: TokenStream) -> TokenStream {
  messages::check(input.into())
    .unwrap_or_else(syn::Error::into_compile_error)
    .into()
}
