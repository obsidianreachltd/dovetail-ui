//! A list of rows that makes only those in sight (M16).

use dovetail::{Callback, ItemPlace, Length, Role, View};
use dovetail_macros::component;

use crate::body::{
  BodyProps, KeyFn, RowFn, RowSpec, RowState, RowsDropped, TextFn, body,
  use_body,
};
use crate::heights::RowHeight;
use crate::selection::Selection;

/// A list of `count` rows, of which only those in sight are made.
///
/// `row` builds the contents of a row from its index. `key` says which row
/// is which when the data changes, so the selection stays with its rows;
/// without it, a row's key is its index. `text` gives a row's text, so
/// typing its first letters moves to it.
///
/// Rows are chosen with the pointer and the keyboard, as each system does
/// (see [`Selection`]). Enter or a double click calls `on_activate`. With
/// `draggable`, rows can be dragged out, and with `on_drop`, rows dragged
/// from this view or another are dropped in.
///
/// A list of fruit, with keys of their own, where a double click opens
/// one:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{View, ViewKey, use_state};
/// use dovetail_controls::{Column, Text};
/// use dovetail_data::{DataList, RowState, Selection, SelectionMode};
/// use dovetail_macros::{component, ui};
/// use dovetail_testing::{TestUi, text};
///
/// const FRUIT: [&str; 3] = ["Apple", "Pear", "Plum"];
///
/// #[component]
/// fn Fruit() -> View {
///   let selection = use_state(|| Selection::new(SelectionMode::Single)).get();
///   let opened = use_state(|| "nothing");
///   ui! {
///     Column {
///       Text { value: format!("opened {}", opened.get()) }
///       DataList {
///         count: FRUIT.len(),
///         row: |i: usize, _: &RowState| View::text(FRUIT[i]),
///         key: |i: usize| ViewKey::from(FRUIT[i]),
///         text: |i: usize| FRUIT[i].to_string(),
///         selection: selection,
///         on_activate: move |i: usize| opened.set(FRUIT[i]),
///         label: "Fruit",
///       }
///     }
///   }
/// }
///
/// let mut ui = TestUi::new(ui! { Fruit {} });
/// ui.double_click(text("Pear"));
/// assert!(ui.has(text("opened Pear")));
/// ```
#[component]
pub fn DataList(
  count: usize,
  #[prop(into)] row: RowFn,
  selection: Selection,
  #[prop(into, default)] key: KeyFn,
  #[prop(into, default)] text: TextFn,
  #[prop(default)] row_height: RowHeight,
  #[prop(into, default = "")] label: String,
  #[prop(into, default = "")] id: String,
  #[prop(default = Callback::new(|_: usize| {}))] on_activate: Callback<usize>,
  #[prop(default)] draggable: bool,
  #[prop(default)] on_drop: Option<Callback<RowsDropped>>,
  #[prop(into, default = Length::Fill)] width: Length,
  #[prop(into, default = Length::Fill)] height: Length,
) -> View {
  let state = use_body();
  let build = |index: usize, s: &RowState| RowSpec {
    role: Role::ListBoxOption,
    place: ItemPlace { index, count, level: None },
    content: vec![row.call(index, s)],
    expanded: None,
    label: None,
  };
  body(BodyProps {
    state,
    count,
    key_of: key.function(),
    text_of: text.function(),
    row: &build,
    row_height,
    selection,
    role: Role::ListBox,
    id: if id.is_empty() {
      label.clone()
    } else {
      id.clone()
    },
    label: label.clone(),
    on_activate: on_activate.clone(),
    extra_keys: None,
    draggable,
    on_drop: on_drop.clone(),
    row_width: None,
    width,
    height,
    on_scrolled: None,
    table_size: None,
    tight: false,
  })
  .into()
}
