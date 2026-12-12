//! R01's validation editor: a small PCB-like board, drawn on a GPU canvas,
//! with a docked inspector, undo, and saving. It was made with
//! `dovetail new document-editor`, then joined to the workspace.
//!
//! - `cargo run -p example-document-editor` opens it. Click shapes on the
//!   board to select them, drag a box to select several, drag with the
//!   right button to pan and turn the wheel to zoom. The inspector edits
//!   the selected shape. Every edit can be undone, and the board is saved
//!   as a `.dpcb` file.
//! - `cargo run -p example-document-editor -- --self-test` does all of
//!   that by itself, in a window of its own.

mod board;
mod canvas;
mod inspector;
mod render;
mod self_test;

use std::cell::Cell;
use std::path::PathBuf;
use std::process::ExitCode;

use dovetail::commands::{CommandButton, CommandScope, Commands, Toolbar};
use dovetail::controls::Camera;
use dovetail::docking::{
  Axis, Dock, DockArea, DockLayout, Node, PanelInfo, TabStack,
};
use dovetail::documents::{Document, DocumentFrame};
use dovetail::locale::tr;
use dovetail::prelude::*;
use dovetail::theme::{Density, Theme, ThemeData};
use dovetail::{Align, Edges, Element, ElementKind, Length, Style};

use crate::board::{Board, Kind, Shape};
use crate::canvas::{BoardCanvas, fitted};

// The window's words, from the files in `messages/`.
dovetail::locale::messages!();

/// The editor's state. It lives outside the panels, which docking builds
/// again when they move, so it stays.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Editor {
  /// The board.
  pub(crate) doc: Document<Board>,
  /// The commands, with their shortcuts.
  pub(crate) commands: Commands,
  /// The selected shapes, by index, in order.
  pub(crate) selected: Signal<Vec<usize>>,
  /// Where the canvas looks, or `None` while it shows the whole board.
  pub(crate) view: Signal<Option<Camera>>,
  /// The canvas's size in logical pixels.
  pub(crate) canvas_size: Signal<(f32, f32)>,
}

thread_local! {
  /// The window's editor, for the self-test.
  pub(crate) static EDITOR: Cell<Option<Editor>> = const { Cell::new(None) };
}

impl Editor {
  /// The selected shapes that are on the board, in order. An undo can
  /// take a selected shape away.
  pub(crate) fn selection(self) -> Vec<usize> {
    let count = self.doc.read(|b| b.shapes.len());
    self
      .selected
      .get()
      .into_iter()
      .filter(|&i| i < count)
      .collect()
  }

  /// Selects `hits`; with `adding`, as well as what is selected, and with
  /// `toggle` too, a hit that is selected is unselected.
  pub(crate) fn select(
    self,
    hits: Vec<usize>,
    adding: bool,
    toggle: bool,
  ) {
    let mut next = if adding { self.selection() } else { Vec::new() };
    for i in hits {
      match next.iter().position(|&s| s == i) {
        Some(at) if toggle => {
          next.remove(at);
        },
        Some(_) => {},
        None => next.push(i),
      }
    }
    next.sort_unstable();
    self.selected.set(next);
  }

  /// What is selected, in words.
  pub(crate) fn selection_text(self) -> String {
    match self.selection()[..] {
      [] => tr!("selected-none"),
      [one] => self.doc.read(|b| b.shapes[one].name.clone()),
      ref many => tr!("selected-many", count = many.len()),
    }
  }

  /// The camera that shows the whole board in the canvas.
  pub(crate) fn fitted(self) -> Camera {
    fitted(self.doc.read(|b| b.size), self.canvas_size.get())
  }

  /// Where the canvas looks.
  pub(crate) fn camera(self) -> Camera {
    self.view.get().unwrap_or_else(|| self.fitted())
  }

  pub(crate) fn set_camera(
    self,
    camera: Camera,
  ) {
    self.view.set(Some(camera));
  }

  /// Zooms by `factor` about the canvas's middle.
  fn zoom(
    self,
    factor: f32,
  ) {
    let (w, h) = self.canvas_size.get();
    self.set_camera(self.camera().zoom_at((w / 2.0, h / 2.0), factor));
  }

  /// How far in it is zoomed, as a percentage of the whole board.
  pub(crate) fn zoom_percent(self) -> f32 {
    self.camera().zoom / self.fitted().zoom * 100.0
  }

  /// Changes the shape at `index`, as an edit called after `field`. A run
  /// of changes to one field of one shape undoes as one step.
  pub(crate) fn change(
    self,
    index: usize,
    field: &str,
    change: impl FnOnce(&mut Shape),
  ) {
    let Some(name) = self
      .doc
      .read(|b| b.shapes.get(index).map(|s| s.name.clone()))
    else {
      return;
    };
    self.doc.edit_joined(
      tr!("edit-change", field = field, shape = name),
      &format!("{field} {index}"),
      move |b| change(&mut b.shapes[index]),
    );
  }

  /// Moves the selected shapes by `by` millimetres. Moves one after
  /// another undo as one step.
  pub(crate) fn nudge(
    self,
    by: (f32, f32),
  ) {
    let chosen = self.selection();
    let key = format!("move {chosen:?}");
    self.doc.edit_joined(
      tr!("edit-move", count = chosen.len()),
      &key,
      move |b| {
        for i in chosen {
          let s = &mut b.shapes[i];
          let (x, y) = s.position();
          s.move_to((x + by.0, y + by.1));
        }
      },
    );
  }

  /// Adds a shape of the kind `prefix` names in the middle of the board,
  /// and selects it.
  fn add(
    self,
    prefix: &'static str,
  ) {
    let (name, index, (w, h)) = self
      .doc
      .read(|b| (b.next_name(prefix), b.shapes.len(), b.size));
    let centre = (w / 2.0, h / 2.0);
    let kind = match prefix {
      "P" => Kind::Pad { centre, size: (3.0, 2.0) },
      "V" => Kind::Via { centre, diameter: 2.0 },
      _ => Kind::Trace {
        from: (centre.0 - 5.0, centre.1),
        to: (centre.0 + 5.0, centre.1),
        width: 0.6,
      },
    };
    let shape = Shape { name: name.clone(), kind };
    self
      .doc
      .edit(tr!("edit-add", shape = name), move |b| b.shapes.push(shape));
    self.selected.set(vec![index]);
  }

  /// Deletes the selected shapes.
  fn delete(self) {
    let chosen = self.selection();
    if chosen.is_empty() {
      return;
    }
    let what = self.selection_text();
    self
      .doc
      .edit(tr!("edit-delete", what = what), move |b| {
        for &i in chosen.iter().rev() {
          b.shapes.remove(i);
        }
      });
    self.selected.set(Vec::new());
  }
}

fn define_commands(editor: Editor) {
  let has_selection = move || !editor.selection().is_empty();
  editor
    .doc
    .file()
    .add_commands(editor.commands)
    .define("board.add_pad", tr!("command-add-pad"), None, move || {
      editor.add("P")
    })
    .define("board.add_via", tr!("command-add-via"), None, move || {
      editor.add("V")
    })
    .define(
      "board.add_trace",
      tr!("command-add-trace"),
      None,
      move || editor.add("T"),
    )
    .define(
      "board.delete",
      tr!("command-delete"),
      Some("Delete"),
      move || editor.delete(),
    )
    .enabled_when("board.delete", has_selection)
    .define(
      "board.select_all",
      tr!("command-select-all"),
      Some("Mod+A"),
      move || {
        let count = editor.doc.read(|b| b.shapes.len());
        editor.select((0..count).collect(), false, false);
      },
    )
    .define(
      "view.zoom_in",
      tr!("command-zoom-in"),
      Some("Mod+="),
      move || editor.zoom(1.25),
    )
    .define(
      "view.zoom_out",
      tr!("command-zoom-out"),
      Some("Mod+-"),
      move || editor.zoom(0.8),
    )
    .define("view.fit", tr!("command-fit"), Some("Mod+0"), move || {
      editor.view.set(None)
    });
}

/// The panels: the board, a list of its shapes, and the inspector.
fn panels() -> Vec<PanelInfo> {
  vec![
    PanelInfo::new("shapes", tr!("panel-shapes")),
    PanelInfo::new("board", tr!("panel-board")),
    PanelInfo::new("inspector", tr!("panel-inspector")),
  ]
}

/// The shapes on the left, the board in the middle, and the inspector on
/// the right.
fn default_layout() -> DockLayout {
  DockLayout::new(Node::split(
    Axis::Horizontal,
    vec![
      (0.18, Node::Tabs(TabStack::one("shapes"))),
      (0.57, Node::Tabs(TabStack::one("board"))),
      (0.25, Node::Tabs(TabStack::one("inspector"))),
    ],
  ))
}

/// The list of shapes: clicking one selects it.
fn shape_list(editor: Editor) -> View {
  let chosen = editor.selection();
  let names: Vec<String> = editor
    .doc
    .read(|b| b.shapes.iter().map(|s| s.name.clone()).collect());
  let rows: Vec<View> = names
    .into_iter()
    .enumerate()
    .map(|(i, name)| {
      let kind = if chosen.contains(&i) {
        ButtonKind::Filled
      } else {
        ButtonKind::Quiet
      };
      ui! {
        Button {
          text: name,
          kind: kind,
          on_click: move |_| editor.select(vec![i], false, false),
        }
      }
    })
    .collect();
  Element::new(ElementKind::Column)
    .style(Style {
      padding: Edges::all(8.0),
      gap: 2.0,
      width: Length::Fill,
      height: Length::Fill,
      align: Align::Stretch,
      scroll: true,
      ..Style::default()
    })
    .label(tr!("panel-shapes"))
    .children(rows)
    .into()
}

fn panel(
  id: &str,
  editor: Editor,
) -> View {
  match id {
    "board" => ui! { BoardCanvas { editor: editor } },
    "inspector" => inspector::inspector(editor),
    _ => shape_list(editor),
  }
}

#[component]
fn App() -> View {
  let doc = use_state(|| Document::new(board::kind())).get();
  let editor = Editor {
    doc,
    commands: use_state(Commands::new).get(),
    selected: use_state(Vec::new),
    view: use_state(|| None),
    canvas_size: use_state(|| (600.0, 400.0)),
  };
  use_state(move || define_commands(editor));
  EDITOR.set(Some(editor));
  // Boards the system asks it to open: from a second copy, or the file
  // manager (M21).
  dovetail::on_open_files(move |files: Vec<PathBuf>| {
    if let Some(board) = files
      .into_iter()
      .find(|f| f.extension().is_some_and(|e| e == "dpcb"))
    {
      doc.file().open_file(board);
    }
  });
  let dock = use_state(move || {
    Dock::new(panels(), default_layout(), move |id| panel(id, editor))
  })
  .get();

  let commands = editor.commands;
  let toolbar = ui! {
    Toolbar {
      overflow: true,
      CommandButton { commands: commands, id: "file.new" }
      CommandButton { commands: commands, id: "file.open" }
      CommandButton { commands: commands, id: "file.save" }
      CommandButton { commands: commands, id: "edit.undo" }
      CommandButton { commands: commands, id: "edit.redo" }
      CommandButton { commands: commands, id: "board.add_pad" }
      CommandButton { commands: commands, id: "board.add_via" }
      CommandButton { commands: commands, id: "board.add_trace" }
      CommandButton { commands: commands, id: "board.delete" }
      CommandButton { commands: commands, id: "view.zoom_in" }
      CommandButton { commands: commands, id: "view.zoom_out" }
      CommandButton { commands: commands, id: "view.fit" }
    }
  };
  let status = ui! {
    Row {
      gap: 24.0,
      Text { value: tr!("status-zoom", percent = editor.zoom_percent().round() as i64), size: Some(13.0) }
      Text { value: tr!("status-selected", what = editor.selection_text()), size: Some(13.0) }
    }
  };
  let bar = |child: View| -> View {
    Element::new(ElementKind::Box)
      .style(Style {
        padding: Edges::xy(8.0, 4.0),
        width: Length::Fill,
        ..Style::default()
      })
      .children([child])
      .into()
  };
  let body: View = Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fill,
      height: Length::Fill,
      align: Align::Stretch,
      ..Style::default()
    })
    .children([
      bar(toolbar),
      Element::new(ElementKind::Box)
        .style(Style {
          grow: 1.0,
          width: Length::Fill,
          height: Length::Fill,
          align: Align::Stretch,
          ..Style::default()
        })
        .children([ui! { DockArea { dock: dock } }])
        .into(),
      bar(status),
    ])
    .into();
  // Light or dark as the system is, at the compact density that suits a
  // window of tools (M35).
  let compact = |data: ThemeData| data.with_density(Density::Compact);
  ui! {
    Theme {
      data: compact(ThemeData::light()),
      dark: Some(compact(ThemeData::dark())),
      DocumentFrame {
        file: doc.file(),
        app: tr!("app-name"),
        CommandScope { commands: commands, { body } }
      }
    }
  }
}

fn main() -> ExitCode {
  // The name and id in Cargo.toml's [package.metadata.dovetail] (M27).
  dovetail::set_identity(dovetail::identity!());
  if std::env::args().any(|a| a == "--self-test") {
    return self_test::run();
  }
  // One copy at a time: a board opened from the file manager while it
  // runs opens in the running one (M21).
  if dovetail::single_instance(None) == dovetail::Instance::HandedOver {
    return ExitCode::SUCCESS;
  }
  dovetail::queue_open_files(dovetail::args().files);
  match dovetail::run("Board Designer", ui! { App {} }) {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("document-editor: {e}");
      ExitCode::FAILURE
    },
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use dovetail_testing::{TestUi, label, text};

  #[test]
  fn clicking_a_shape_in_the_list_shows_it_in_the_inspector() {
    let mut ui = TestUi::new(ui! { App {} });
    ui.find(text("Nothing is selected. Click a shape on the board."));
    ui.click(label("P1"));
    ui.find(text("Pad"));
    ui.find(label("Name"));
    ui.find(text("Selected: P1"));
  }
}
