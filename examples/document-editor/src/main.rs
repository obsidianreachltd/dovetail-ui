//! R01's validation editor: a small PCB-like board, drawn on a GPU canvas,
//! with a docked inspector, undo, saving, printing and a long check. It
//! was made with `dovetail new document-editor`, then joined to the
//! workspace.
//!
//! - `cargo run -p example-document-editor` opens it. Click shapes on the
//!   board to select them, drag a box to select several, drag with the
//!   right button to pan and turn the wheel to zoom. The inspector edits
//!   the selected shape. Every edit can be undone, and the board is saved
//!   as a `.dpcb` file, printed, or saved as PDF. Board > Check board looks
//!   for copper that overlaps, with its progress on the taskbar.
//! - Its settings, the panels' layout, its window's place, unsaved work and
//!   reports of a crash are kept in the user's settings folder.
//! - `cargo run -p example-document-editor -- --self-test` does all of
//!   that by itself, in a window of its own.
//! - `cargo run --release -p example-document-editor -- --bench` measures
//!   it with a board of 10,000 shapes: start-up, opening and saving,
//!   frames while zooming, panning and selecting, and memory.

mod bench;
mod board;
mod canvas;
mod check;
mod inspector;
mod print;
mod render;
mod self_test;

use std::cell::Cell;
use std::path::PathBuf;
use std::process::ExitCode;

use std::path::Path;

use dovetail::commands::{
  CommandButton, CommandScope, Commands, Menu, MenuBar, Toolbar,
};
use dovetail::controls::{Camera, CrashReportDialog};
use dovetail::data::{DataList, RowState, Selection, SelectionMode};
use dovetail::docking::{
  Axis, Dock, DockArea, DockLayout, Node, PanelInfo, TabStack,
};
use dovetail::documents::{
  Document, DocumentFrame, Recovery, TaskProgress, TaskbarTask,
};
use dovetail::locale::tr;
use dovetail::prelude::*;
use dovetail::print::{PrintDialogs, Printing};
use dovetail::theme::{Density, Theme, ThemeData};
use dovetail::{
  Align, Edges, Element, ElementKind, Length, Progress, SavedWindows, Settings,
  Style, Task,
};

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
  /// Print, Page Setup and Save as PDF.
  pub(crate) printing: Printing,
  /// The check while it runs, with the progress it last reported.
  pub(crate) check: Signal<Option<(Task, Option<Progress>)>>,
  /// The last thing done that the status line reports.
  pub(crate) status: Signal<String>,
}

thread_local! {
  /// The window's editor and dock, for the self-test.
  pub(crate) static EDITOR: Cell<Option<Editor>> = const { Cell::new(None) };
  pub(crate) static DOCK: Cell<Option<Dock>> = const { Cell::new(None) };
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
    })
    .define(
      "board.check",
      tr!("command-check"),
      Some("Mod+Shift+C"),
      move || check::start(editor),
    )
    .enabled_when("board.check", move || editor.check.map(Option::is_none));
  editor.printing.add_commands(editor.commands);
}

/// The menus: every command, where users look for it.
fn menus() -> Vec<Menu> {
  vec![
    Menu::new(tr!("menu-file"))
      .command("file.new")
      .command("file.open")
      .command("file.save")
      .command("file.save_as")
      .separator()
      .command("file.print")
      .command("file.page_setup")
      .command("file.save_pdf"),
    Menu::new(tr!("menu-edit"))
      .command("edit.undo")
      .command("edit.redo")
      .separator()
      .command("board.delete")
      .command("board.select_all"),
    Menu::new(tr!("menu-board"))
      .command("board.add_pad")
      .command("board.add_via")
      .command("board.add_trace")
      .separator()
      .command("board.check"),
    Menu::new(tr!("menu-view"))
      .command("view.zoom_in")
      .command("view.zoom_out")
      .command("view.fit"),
  ]
}

/// The settings kept in `settings.txt` in `dir`. With no folder, as in a
/// test that gives none, they last only while it runs.
fn kept_settings(dir: Option<&Path>) -> Settings {
  let kept = Settings::new();
  if let Some(dir) = dir
    && let Err(e) = kept.keep_in_file(dir.join("settings.txt"))
  {
    dovetail::warning!("settings", "some settings could not be read: {e}");
  }
  kept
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

/// The list of shapes. It makes only the rows in sight, so a board of
/// thousands of shapes costs no more than a small one. Clicking a row
/// selects its shape, with Shift and Ctrl as in other lists, and choosing
/// on the board selects the rows.
#[component]
fn ShapeList(editor: Editor) -> View {
  let selection = use_state(|| Selection::new(SelectionMode::Multiple)).get();
  // What the two selections last agreed on, to tell which one changed.
  // Shared, not copied: `get` gives the same cell each build.
  let agreed = use_state(|| {
    std::rc::Rc::new(std::cell::RefCell::new(Vec::<usize>::new()))
  })
  .get();
  let names: std::rc::Rc<Vec<String>> = std::rc::Rc::new(
    editor
      .doc
      .read(|b| b.shapes.iter().map(|s| s.name.clone()).collect()),
  );
  let count = names.len();
  let keys: std::collections::HashSet<ViewKey> =
    selection.keys().into_iter().collect();
  let in_list: Vec<usize> = (0..count)
    .filter(|&i| keys.contains(&ViewKey::from(i)))
    .collect();
  let mut on_board = editor.selection();
  on_board.sort_unstable();
  if in_list != on_board {
    if in_list != *agreed.borrow() {
      // A click in the list.
      editor.select(in_list.clone(), false, false);
      *agreed.borrow_mut() = in_list;
    } else {
      selection.set(on_board.iter().map(|&i| ViewKey::from(i)));
      *agreed.borrow_mut() = on_board;
    }
  }
  let row = {
    let names = std::rc::Rc::clone(&names);
    move |i: usize, _: &RowState| View::text(names[i].clone())
  };
  let text = move |i: usize| names[i].clone();
  ui! {
    DataList {
      count: count,
      row: row,
      key: |i: usize| ViewKey::from(i),
      text: text,
      selection: selection,
      label: tr!("panel-shapes"),
    }
  }
}

fn panel(
  id: &str,
  editor: Editor,
) -> View {
  match id {
    "board" => ui! { BoardCanvas { editor: editor } },
    "inspector" => inspector::inspector(editor),
    _ => ui! { ShapeList { editor: editor } },
  }
}

/// The editor. Its settings, the panels' layout and unsaved work are kept
/// in `settings`, the user's settings folder; with none, as in a test,
/// they last only while it runs.
#[component]
fn App(#[prop(default)] settings: Option<PathBuf>) -> View {
  let kept = use_state(|| kept_settings(settings.as_deref())).get();
  let doc = use_state(|| Document::new(board::kind())).get();
  let editor = Editor {
    doc,
    commands: use_state(Commands::new).get(),
    selected: use_state(Vec::new),
    view: use_state(|| None),
    canvas_size: use_state(|| (600.0, 400.0)),
    printing: use_state(|| {
      Printing::new(tr!("app-name"), print::BoardPages { doc })
    })
    .get(),
    check: use_state(|| None),
    status: use_state(|| tr!("status-ready")),
  };
  // A report the last run left when it panicked comes first (M29); the
  // offer to recover unsaved work waits until it is closed.
  let crash = use_state(|| dovetail::crash_reports().into_iter().next());
  let recovery = settings
    .as_ref()
    .map(|dir| Recovery::new(dir.join("recovery")));
  let keep = move || {
    if let Some(recovery) = recovery.clone() {
      doc.file().keep_recovery(recovery);
    }
  };
  use_state({
    let keep = keep.clone();
    move || {
      define_commands(editor);
      if crash.map(Option::is_none) {
        keep();
      }
    }
  });
  EDITOR.set(Some(editor));
  // Printing is titled after the board.
  let name = doc.file().name();
  if editor.printing.title() != name {
    editor.printing.set_title(name);
  }
  // Boards the system asks it to open: from a second copy, or the file
  // manager (M21).
  dovetail::on_open_files(move |files: Vec<PathBuf>| {
    if let Some(board) = files
      .into_iter()
      .find(|f| f.extension().is_some_and(|e| e == "dpcb"))
    {
      dovetail::info!("files", "opening {} from the system", board.display());
      doc.file().open_file(board);
    }
  });
  // The panels' layout, as the user left it last time (M34).
  let dock = use_state(move || {
    let dock =
      Dock::new(panels(), default_layout(), move |id| panel(id, editor));
    if let Some(layout) = kept.get::<DockLayout>("dock.layout") {
      dock.set_layout(layout);
    }
    dock
  })
  .get();
  DOCK.set(Some(dock));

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
      CommandButton { commands: commands, id: "board.check" }
    }
  };
  let status = ui! {
    Row {
      gap: 24.0,
      Text { value: editor.status.get(), size: Some(13.0) }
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
  let mut extra = Vec::new();
  if let Some((task, progress)) = editor.check.get() {
    extra.push(ui! {
      TaskProgress {
        title: tr!("check-title"),
        progress: progress.clone(),
        on_cancel: move |()| task.cancel(),
      }
    });
    // On the taskbar button or dock icon too (M23).
    extra.push(
      ui! { TaskbarTask { progress: progress.or(Some(Progress::default())) } },
    );
  }
  if let Some(report) = crash.get() {
    extra.push(ui! {
      CrashReportDialog {
        report: report,
        on_close: move |()| {
          crash.set(None);
          keep();
        },
      }
    });
  }
  extra.push(ui! { PrintDialogs { printing: editor.printing } });
  extra.push(ui! { KeepLayout { dock: dock, kept: kept } });
  let body: View = Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fill,
      height: Length::Fill,
      align: Align::Stretch,
      ..Style::default()
    })
    // Busy while the check runs: the pointer shows that the editor is
    // working, and it still answers (M32).
    .busy(editor.check.map(Option::is_some))
    .children([
      ui! { MenuBar { commands: commands, menus: menus() } },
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
      View::fragment(extra),
    ])
    .into();
  // package-check (M27) hands the installed copy a board as the system
  // does, and asks which file it opened.
  if let (Some(report), Some(path)) =
    (std::env::var_os("PACKAGE_CHECK_OPENED"), doc.file().path())
  {
    let _ = std::fs::write(report, path.display().to_string());
    std::process::exit(0);
  }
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

/// Keeps the panels' layout in the settings whenever it changes. A
/// component of its own, so a splitter dragged builds only this again.
#[component]
fn KeepLayout(
  dock: Dock,
  kept: Settings,
) -> View {
  // The settings write only what is new.
  kept.set("dock.layout", dock.layout());
  View::Empty
}

/// The editor's window, at a size of its own, and where it was last time
/// (M19).
#[component]
pub(crate) fn MainWindow(settings: Option<PathBuf>) -> View {
  let saved = use_state(|| {
    let saved = SavedWindows::new();
    if let Some(dir) = &settings
      && let Err(e) = saved.keep_in_file(dir.join("windows.txt"))
    {
      dovetail::warning!(
        "settings",
        "the saved windows could not be read: {e}"
      );
    }
    saved
  })
  .get();
  let open = use_state(|| true);
  if !open.get() {
    return View::Empty;
  }
  ui! {
    Window {
      title: tr!("app-name"),
      name: "main",
      saved: saved,
      size: (1100.0, 700.0),
      min_size: (720.0, 480.0),
      on_close: move |()| open.set(false),
      App { settings: settings }
    }
  }
}

fn main() -> ExitCode {
  // The name and id in Cargo.toml's [package.metadata.dovetail] (M27).
  dovetail::set_identity(dovetail::identity!());
  let args: Vec<String> = std::env::args().collect();
  if let Some(code) = self_test::run(&args) {
    return code;
  }
  if let Some(code) = bench::run(&args) {
    return code;
  }
  // One copy at a time: a board opened from the file manager while it
  // runs opens in the running one (M21).
  if dovetail::single_instance(None) == dovetail::Instance::HandedOver {
    return ExitCode::SUCCESS;
  }
  dovetail::queue_open_files(dovetail::args().files);
  let settings = dovetail::app_settings_dir();
  match dovetail::run_windows(ui! { MainWindow { settings: settings } }) {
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
    ui.click(text("P1"));
    ui.find(text("Pad"));
    ui.find(label("Name"));
    ui.find(text("Selected: P1"));
  }
}
