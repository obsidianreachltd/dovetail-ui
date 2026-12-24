//! A status line that follows the pointer over a canvas, with no button
//! held (D0054).

use dovetail_core::{
  BuildContext, Callback, Component, Element, ElementKind, Length, Modifiers,
  PointerButton, PointerHandler, Role, Style, View, use_state,
};
use dovetail_testing::{TestUi, label, text};

struct Editor;

impl Component for Editor {
  type Props = ();

  fn build(
    _: &(),
    _: &mut BuildContext<'_>,
  ) -> View {
    let at = use_state(|| None::<(f32, f32)>);
    let canvas = Element::new(ElementKind::Box)
      .style(Style {
        width: Length::Fixed(200.0),
        height: Length::Fixed(100.0),
        ..Style::default()
      })
      .role(Role::Canvas)
      .label("Board")
      .on_pointer_move(PointerHandler::new(move |e| at.set(Some((e.x, e.y)))))
      .on_hover(Callback::new(move |over: bool| {
        if !over {
          at.set(None);
        }
      }));
    let status = match at.get() {
      Some((x, y)) => format!("{x}, {y}"),
      None => "off the board".to_string(),
    };
    Element::new(ElementKind::Column)
      .children([canvas.into(), View::text(status)])
      .into()
  }
}

#[test]
fn a_status_line_follows_the_pointer() {
  let none = Modifiers::default();
  let mut ui = TestUi::new(View::component::<Editor>(()));
  assert!(ui.has(text("off the board")));
  ui.hover(label("Board"));
  assert!(ui.has(text("100, 50")), "{}", ui.describe());
  let corner = ui.find(label("Board")).rect();
  ui.move_to((corner.x + 30.0, corner.y + 20.0), none);
  assert!(ui.has(text("30, 20")), "{}", ui.describe());

  // It waits while a button is held, then catches up.
  let start = (corner.x + 30.0, corner.y + 20.0);
  ui.pointer_down(start, PointerButton::Middle, none);
  ui.move_to((corner.x + 50.0, corner.y + 40.0), none);
  assert!(ui.has(text("30, 20")), "{}", ui.describe());
  ui.pointer_up(PointerButton::Middle, none);
  assert!(ui.has(text("50, 40")), "{}", ui.describe());

  ui.leave();
  assert!(ui.has(text("off the board")), "{}", ui.describe());
}
