//! Rows, columns and the small pieces most layouts are made of (M37), so
//! an application needs raw `Element` and `Style` only for what these do
//! not cover.

use dovetail::{
  Align, Children, Edges, Element, ElementKind, Justify, Length, Role, Style,
  View,
};
use dovetail_macros::{component, ui};
use dovetail_theme::theme;

/// A row or column with the properties both take.
#[allow(clippy::too_many_arguments)]
fn line(
  kind: ElementKind,
  children: Children,
  gap: f32,
  padding: Edges,
  align: Align,
  justify: Justify,
  width: Length,
  height: Length,
  grow: f32,
  scroll: bool,
) -> View {
  Element::new(kind)
    .style(Style {
      gap,
      padding,
      align,
      justify,
      width,
      height,
      grow,
      clip: scroll,
      scroll,
      ..Style::default()
    })
    .children(children)
    .into()
}

/// Places its children one below the other, with `gap` logical pixels
/// between them (8 by default).
///
/// `padding` is space inside the edge, `align` places the children across
/// the column and `justify` along it. `width` and `height` size it, and
/// `grow` takes a share of what its parent's row or column leaves. With
/// `scroll`, it hides what does not fit and scrolls.
#[component]
pub fn Column(
  children: Children,
  #[prop(default = 8.0)] gap: f32,
  #[prop(into, default)] padding: Edges,
  #[prop(default)] align: Align,
  #[prop(default)] justify: Justify,
  #[prop(into, default)] width: Length,
  #[prop(into, default)] height: Length,
  #[prop(default)] grow: f32,
  #[prop(default)] scroll: bool,
) -> View {
  line(
    ElementKind::Column,
    children,
    gap,
    padding,
    align,
    justify,
    width,
    height,
    grow,
    scroll,
  )
}

/// Places its children side by side, with `gap` logical pixels between
/// them (8 by default). It takes the same properties as [`Column`].
#[component]
pub fn Row(
  children: Children,
  #[prop(default = 8.0)] gap: f32,
  #[prop(into, default)] padding: Edges,
  #[prop(default)] align: Align,
  #[prop(default)] justify: Justify,
  #[prop(into, default)] width: Length,
  #[prop(into, default)] height: Length,
  #[prop(default)] grow: f32,
  #[prop(default)] scroll: bool,
) -> View {
  line(
    ElementKind::Row,
    children,
    gap,
    padding,
    align,
    justify,
    width,
    height,
    grow,
    scroll,
  )
}

/// Places its children on top of each other, the last one in front.
#[component]
pub fn Stack(children: Children) -> View {
  Element::new(ElementKind::Stack)
    .children(children)
    .into()
}

/// Empty space. Without `size` it takes what its row or column leaves, so
/// it pushes what comes after it to the end; with `size` it is that many
/// logical pixels each way.
#[component]
pub fn Spacer(#[prop(default)] size: Option<f32>) -> View {
  let style = match size {
    Some(size) => Style {
      width: Length::Fixed(size),
      height: Length::Fixed(size),
      ..Style::default()
    },
    None => Style { grow: 1.0, ..Style::default() },
  };
  Element::new(ElementKind::Box).style(style).into()
}

/// A heading, in the theme's title text. Assistive tools say it is a
/// heading.
#[component]
pub fn Heading(#[prop(into)] text: String) -> View {
  let title = theme().text.title;
  Element::new(ElementKind::Box)
    .style(Style {
      font_size: Some(title.size),
      font_weight: Some(title.weight),
      ..Style::default()
    })
    .role(Role::Heading)
    .label(text.clone())
    .children([View::text(text)])
    .into()
}

/// A raised area that groups its children in a column, with the theme's
/// background, corners and spacing, under an optional `title`.
///
/// `width` and `height` size it, and `grow` takes a share of what its
/// parent's row or column leaves.
#[component]
pub fn Panel(
  children: Children,
  #[prop(into, default)] title: String,
  #[prop(into, default)] width: Length,
  #[prop(into, default)] height: Length,
  #[prop(default)] grow: f32,
) -> View {
  let t = theme();
  let heading = (!title.is_empty()).then(|| ui! { Heading { text: title } });
  Element::new(ElementKind::Column)
    .style(Style {
      width,
      height,
      grow,
      padding: Edges::all(t.spacing.of(4.0)),
      gap: t.spacing.of(2.0),
      background: t.colors.surface_container_low,
      radius: t.shapes.large.into(),
      ..Style::default()
    })
    .children(heading.into_iter().chain(children))
    .into()
}

/// A `label` above its children, such as a control, in the theme's small
/// text. The label is for the eye: a text field inside still needs its
/// own `label` for assistive tools.
#[component]
pub fn Field(
  children: Children,
  #[prop(into)] label: String,
) -> View {
  let t = theme();
  let caption: View = Element::new(ElementKind::Box)
    .style(Style {
      font_size: Some(t.text.body_small.size),
      text_color: Some(t.colors.on_surface_variant),
      ..Style::default()
    })
    .children([View::text(label)])
    .into();
  Element::new(ElementKind::Column)
    .style(Style {
      gap: t.spacing.of(1.0),
      ..Style::default()
    })
    .children(std::iter::once(caption).chain(children))
    .into()
}
