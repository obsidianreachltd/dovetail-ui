//! The inspector panel: the selected shape's properties. Each change is
//! an edit of the document, and a run of changes to one field undoes as
//! one step.

use dovetail::controls::NumberField;
use dovetail::locale::tr;
use dovetail::prelude::*;
use dovetail::{Edges, Element, ElementKind, Length, Style};

use crate::Editor;
use crate::board::{Kind, Shape};

/// A field for one number of the shape at `index`, in millimetres.
fn number(
  editor: Editor,
  index: usize,
  label: String,
  value: f32,
  min: f32,
  set: fn(&mut Shape, f32),
) -> View {
  let field = label.clone();
  ui! {
    NumberField {
      value: value,
      label: label,
      min: min,
      max: 1000.0,
      step: 0.5,
      decimals: 1,
      on_change: move |v: f32| editor.change(index, &field, move |s| set(s, v)),
    }
  }
}

fn column(children: Vec<View>) -> View {
  Element::new(ElementKind::Column)
    .style(Style {
      padding: Edges::all(10.0),
      gap: 8.0,
      width: Length::Fill,
      ..Style::default()
    })
    .children(children)
    .into()
}

/// What the inspector shows: the one selected shape's fields, or a line
/// saying why there are none.
pub fn inspector(editor: Editor) -> View {
  let chosen = editor.selection();
  let [index] = chosen[..] else {
    let line = if chosen.is_empty() {
      tr!("inspector-none")
    } else {
      tr!("inspector-many", count = chosen.len())
    };
    return column(vec![ui! { Text { value: line } }]);
  };
  let shape = editor.doc.read(|b| b.shapes[index].clone());
  let name_label = tr!("field-name");
  let name_field = name_label.clone();
  let mut fields = vec![
    ui! { Text { value: tr!("inspector-kind", kind = shape.kind_word()), size: Some(13.0) } },
    ui! {
      TextField {
        value: shape.name.clone(),
        label: name_label,
        width: 160.0,
        on_change: move |v: String| {
          // A name is one word, so the file can hold it.
          let v = v.trim().to_owned();
          if !v.is_empty() && !v.contains(char::is_whitespace) {
            editor.change(index, &name_field, move |s| s.name = v);
          }
        },
      }
    },
  ];
  let (x, y) = shape.position();
  fields.push(number(editor, index, tr!("field-x"), x, -1000.0, |s, v| {
    let (_, y) = s.position();
    s.move_to((v, y));
  }));
  fields.push(number(editor, index, tr!("field-y"), y, -1000.0, |s, v| {
    let (x, _) = s.position();
    s.move_to((x, v));
  }));
  match shape.kind {
    Kind::Pad { size: (w, h), .. } => {
      fields.push(number(editor, index, tr!("field-width"), w, 0.1, |s, v| {
        if let Kind::Pad { size, .. } = &mut s.kind {
          size.0 = v;
        }
      }));
      fields.push(number(
        editor,
        index,
        tr!("field-height"),
        h,
        0.1,
        |s, v| {
          if let Kind::Pad { size, .. } = &mut s.kind {
            size.1 = v;
          }
        },
      ));
    },
    Kind::Via { diameter, .. } => {
      fields.push(number(
        editor,
        index,
        tr!("field-diameter"),
        diameter,
        0.1,
        |s, v| {
          if let Kind::Via { diameter, .. } = &mut s.kind {
            *diameter = v;
          }
        },
      ));
    },
    Kind::Trace { to: (ex, ey), width, .. } => {
      fields.push(number(
        editor,
        index,
        tr!("field-end-x"),
        ex,
        -1000.0,
        |s, v| {
          if let Kind::Trace { to, .. } = &mut s.kind {
            to.0 = v;
          }
        },
      ));
      fields.push(number(
        editor,
        index,
        tr!("field-end-y"),
        ey,
        -1000.0,
        |s, v| {
          if let Kind::Trace { to, .. } = &mut s.kind {
            to.1 = v;
          }
        },
      ));
      fields.push(number(
        editor,
        index,
        tr!("field-width"),
        width,
        0.1,
        |s, v| {
          if let Kind::Trace { width, .. } = &mut s.kind {
            *width = v;
          }
        },
      ));
    },
  }
  column(fields)
}
