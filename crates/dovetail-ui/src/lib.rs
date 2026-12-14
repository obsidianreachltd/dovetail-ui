//! Dovetail UI: a Rust framework for desktop applications on Windows, Linux
//! and macOS.
//!
//! This facade crate re-exports the common parts, so an application needs
//! only one import:
//!
//! ```
//! use dovetail::prelude::*;
//!
//! #[component]
//! fn Greeting(#[prop(into)] name: String) -> View {
//!   ui! { { format!("Hello, {name}") } }
//! }
//!
//! let mut tree = Tree::new();
//! tree.mount(ui! { Greeting { name: "Ada" } });
//! assert_eq!(tree.output(tree.root().unwrap()), Some(&View::text("Hello, Ada")));
//! ```
//!
//! To show it in a window, call [`run`]:
//!
//! ```no_run
//! # use dovetail::prelude::*;
//! # #[component]
//! # fn Greeting(#[prop(into)] name: String) -> View { ui! { { name } } }
//! dovetail::run("Greeting", ui! { Greeting { name: "Ada" } }).expect("window");
//! ```
//!
//! # A whole application
//!
//! A component keeps its state with [`use_state`]. Its view reads the
//! state, so it is built again when the state changes. The `main` of a
//! small counter is one call:
//!
//! ```no_run
//! use dovetail::prelude::*;
//!
//! #[component]
//! fn Counter() -> View {
//!   let count = use_state(|| 0);
//!   ui! {
//!     Column {
//!       Text { value: count.map(|n| format!("Count: {n}")) }
//!       Button { text: "Add one", on_click: move |_| count.update(|n| *n += 1) }
//!     }
//!   }
//! }
//!
//! fn main() -> Result<(), dovetail::desktop::Error> {
//!   dovetail::run("Counter", ui! { Counter {} })
//! }
//! ```
//!
//! The same component runs with no window in a test, through
//! `dovetail-testing`. The test finds the button as a screen reader would,
//! clicks it, and checks the text:
//!
//! ```
//! use dovetail::Role;
//! use dovetail::prelude::*;
//! use dovetail_testing::{TestUi, role, text};
//!
//! # #[component]
//! # fn Counter() -> View {
//! #   let count = use_state(|| 0);
//! #   ui! {
//! #     Column {
//! #       Text { value: count.map(|n| format!("Count: {n}")) }
//! #       Button { text: "Add one", on_click: move |_| count.update(|n| *n += 1) }
//! #     }
//! #   }
//! # }
//! let mut ui = TestUi::new(ui! { Counter {} });
//! ui.find(text("Count: 0"));
//! ui.click(role(Role::Button).label("Add one"));
//! ui.click(role(Role::Button).label("Add one"));
//! ui.find(text("Count: 2"));
//! ```
//!
//! The code that `#[component]` and `ui!` generate refers to this crate as
//! `::dovetail`. The core API is re-exported at the root for that reason.

pub use dovetail_commands as commands;
pub use dovetail_controls as controls;
pub use dovetail_core as core;
pub use dovetail_core::*;
pub use dovetail_data as data;
pub use dovetail_desktop as desktop;
pub use dovetail_docking as docking;
pub use dovetail_documents as documents;
pub use dovetail_image as image;
pub use dovetail_layout as layout;
pub use dovetail_locale as locale;
pub use dovetail_macros::{component, ui};
pub use dovetail_package as package;
pub use dovetail_print as print;
pub use dovetail_render as render;
pub use dovetail_richtext as richtext;
pub use dovetail_text as text;
pub use dovetail_theme as theme;

/// The items most applications need, brought in with
/// `use dovetail::prelude::*`. It includes the basic controls.
pub mod prelude {
  pub use dovetail_controls::{
    Button, ButtonKind, Column, Field, Heading, Panel, Row, Spacer, Stack,
    Text, TextField, Toggle,
  };
  pub use dovetail_core::{
    BuildContext, Callback, CheckState, Children, Color, Component,
    ComponentId, Curve, Point, Rect, Signal, Size, Transition, Tree, View,
    ViewKey, Window, use_animated, use_state,
  };
  pub use dovetail_macros::{component, ui};
}

pub use desktop::{ExitPolicy, Instance, run_windows, single_instance};

/// Opens one window titled `title` that shows `root`, and runs until it is
/// closed. `root` must be a component view, such as `ui! { App {} }`.
///
/// # Errors
///
/// [`desktop::Error`] when the event loop cannot start, or stops with an error.
pub fn run(
  title: impl Into<String>,
  root: View,
) -> Result<(), desktop::Error> {
  struct Single {
    options: desktop::WindowOptions,
    root: Option<View>,
  }

  impl desktop::Application for Single {
    fn started(
      &mut self,
      cx: &mut desktop::Context<'_>,
    ) {
      let root = self.root.take().expect("started once");
      if let Err(e) = cx.open_ui_window(self.options.clone(), root) {
        dovetail_core::error!("window", "{e}");
      }
    }

    fn draw(
      &mut self,
      _: &mut desktop::Context<'_>,
      _: desktop::WindowId,
      _: &mut desktop::Frame,
    ) {
    }
  }

  desktop::run(Single {
    options: desktop::WindowOptions::new(title),
    root: Some(root),
  })
}
