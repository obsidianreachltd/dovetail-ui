//! Docking for Dovetail UI (M10): panels in tab stacks, split views that
//! resize, and floating windows, with layouts saved between runs.
//!
//! - [`DockLayout`] is the layout as plain data: splits of tab stacks in
//!   the main window, and floating stacks. It moves panels about, and is
//!   saved as text ([`DockLayout::to_text`], [`DockLayout::from_text`]).
//! - [`Dock`] holds the layout and the panels while the program runs.
//!   [`Dock::keep_in_file`] saves the layout whenever it changes.
//!   [`Dock::add_panel`] and [`Dock::remove_panel`] change its panels.
//!   [`Dock::on_close_panel`] is told when the user wants to close one.
//! - [`DockArea`] shows the main window's panels. Floating stacks open in
//!   windows of their own.
//!
//! Using it:
//!
//! - drag a tab onto another stack's tabs to join it, onto the middle of a
//!   panel to join its stack, near a panel's side to dock beside it, or
//!   onto the thin edge round the dock to dock along that side;
//! - drag a tab out of every window, or press Float, to float it, and drag
//!   it back or press Dock to dock it again;
//! - drag the lines between panels to resize them;
//! - close a [`closable`](PanelInfo::closable) panel with the button on its
//!   tab, a middle click, or Close in its menu;
//! - F6 and Shift+F6 move between panels, Ctrl+Page Down and Ctrl+Page Up
//!   between tabs, and Left and Right along a tab bar.
//!
//! A board beside two panels that share a stack. Pressing a tab shows its
//! panel:
//!
//! ```
//! # extern crate dovetail_core as dovetail;
//! use dovetail::{Role, View, use_state};
//! use dovetail_docking::{
//!   Axis, Dock, DockArea, DockLayout, Node, PanelInfo, TabStack,
//! };
//! use dovetail_macros::{component, ui};
//! use dovetail_testing::{TestUi, role, text};
//!
//! #[component]
//! fn Editor() -> View {
//!   let dock = use_state(|| {
//!     let panels = vec![
//!       PanelInfo::new("board", "Board"),
//!       PanelInfo::new("inspector", "Inspector"),
//!       PanelInfo::new("console", "Console"),
//!     ];
//!     let layout = DockLayout::new(Node::split(Axis::Horizontal, vec![
//!       (0.7, Node::Tabs(TabStack::one("board"))),
//!       (0.3, Node::Tabs(TabStack::of(&["inspector", "console"]))),
//!     ]));
//!     Dock::new(panels, layout, |id| View::text(format!("{id} content")))
//!   })
//!   .get();
//!   ui! { DockArea { dock: dock } }
//! }
//!
//! let mut ui = TestUi::new(ui! { Editor {} });
//! assert!(ui.has(text("inspector content")));
//! ui.click(role(Role::Tab).label("Console"));
//! assert!(ui.has(text("console content")));
//! assert!(!ui.has(text("inspector content")), "behind the console");
//! ```

// The macros refer to the core as `::dovetail`.
extern crate dovetail_core as dovetail;

dovetail_locale::messages!(complete);

mod model;
mod text;
mod views;

pub use model::{
  Axis, DockLayout, Floating, FloatingId, Node, Place, Side, Split, StackAt,
  TabStack,
};
pub use text::{LayoutReadError, PanelId, PanelIdError};
pub use views::{
  Dock, DockArea, DraggedPanel, FloatingStack, PanelInfo, placeholder,
};
