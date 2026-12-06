//! M32 step 5: a test finds an element by role and label, and checks the
//! pointer's shape over it, with no window.

use dovetail::{Element, ElementKind, Length, Style, View};
use dovetail_core::{
  Callback, CursorHandler, CursorIcon, DragData, DragEnd, Modifiers,
  PointerButton, PointerHandler, PointerKind, Role, start_drag,
};
use dovetail_testing::{TestUi, label, role};

/// A box 100 by 40 with this role and label.
fn named(
  role: Role,
  label: &str,
) -> Element {
  Element::new(ElementKind::Box)
    .style(Style {
      width: Length::Fixed(100.0),
      height: Length::Fixed(40.0),
      ..Style::default()
    })
    .role(role)
    .label(label)
}

fn column(children: impl IntoIterator<Item = Element>) -> View {
  Element::new(ElementKind::Column)
    .children(children.into_iter().map(View::from))
    .into()
}

#[test]
fn a_test_finds_the_cursor_each_element_asks_for() {
  let mut ui = TestUi::new(column([
    named(Role::Link, "Help").cursor(CursorIcon::Pointer),
    named(Role::TextInput, "Name").cursor(CursorIcon::Text),
    named(Role::Button, "OK"),
    named(Role::Link, "Gone")
      .cursor(CursorIcon::Pointer)
      .disabled(true),
  ]));
  assert_eq!(ui.cursor_icon(), None, "the pointer is not in yet");
  assert_eq!(
    ui.cursor_over(role(Role::Link).label("Help")),
    CursorIcon::Pointer
  );
  assert_eq!(ui.cursor_over(label("Name")), CursorIcon::Text);
  assert_eq!(ui.cursor_over(label("OK")), CursorIcon::Default);
  assert_eq!(
    ui.cursor_over(label("Gone")),
    CursorIcon::Default,
    "disabled"
  );
  ui.leave();
  assert_eq!(ui.cursor_icon(), None);
}

#[test]
fn holding_a_key_changes_a_cursor_that_follows_it() {
  let link =
    CursorHandler::new(|q| q.modifiers.control.then_some(CursorIcon::Pointer));
  let mut ui = TestUi::new(column([named(Role::MultilineTextInput, "Notes")
    .cursor(CursorIcon::Text)
    .cursor_at(link)]));
  assert_eq!(ui.cursor_over(label("Notes")), CursorIcon::Text);
  ui.hold(Modifiers { control: true, ..Modifiers::default() });
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Pointer));
  ui.hold(Modifiers::default());
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Text));
}

/// A card that starts a drag of `data` when pressed.
fn card(data: impl Fn() -> DragData + 'static) -> Element {
  named(Role::Group, "Card")
    .cursor(CursorIcon::Grab)
    .on_pointer(PointerHandler::new(move |e| {
      if e.kind == PointerKind::Down {
        start_drag(data(), Callback::new(|_: DragEnd| {}));
      }
    }))
}

#[test]
fn a_drag_shows_its_cursor_until_it_ends() {
  let mut ui = TestUi::new(column([
    card(|| DragData::new("card")),
    named(Role::Group, "Bin"),
  ]));
  let from = ui.find(label("Card")).centre();
  let to = ui.find(label("Bin")).centre();
  assert_eq!(ui.cursor_over(label("Card")), CursorIcon::Grab);
  ui.pointer_down(from, PointerButton::Primary, Modifiers::default());
  assert!(ui.dragging());
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Grabbing));
  ui.move_to(to, Modifiers::default());
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Grabbing), "over the bin");
  ui.pointer_up(PointerButton::Primary, Modifiers::default());
  assert!(!ui.dragging());
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Default), "the bin's");
}

#[test]
fn a_drag_can_show_another_cursor() {
  let mut ui = TestUi::new(column([card(|| {
    DragData::new("card").with_cursor(CursorIcon::Copy)
  })]));
  let from = ui.find(label("Card")).centre();
  ui.pointer_down(from, PointerButton::Primary, Modifiers::default());
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Copy));
  ui.key(dovetail_core::NamedKey::Escape);
  assert!(!ui.dragging(), "given up");
  assert_eq!(ui.cursor_icon(), Some(CursorIcon::Grab), "the card's again");
}
