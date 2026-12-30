//! M21 example: a viewer for text files that come from outside it.
//!
//! - Drop text files on the window from the file manager. The page takes
//!   text files and refuses others, and shows which while they are over
//!   it.
//! - Give files on the command line: `files notes.txt`.
//! - Start it again with a file while it runs: the file opens in the
//!   running copy, which comes to the front, and the new copy ends.
//! - File > Open Folder lists the text files in a folder, beside the page.
//! - File > Open, and the recent files in File > Open Recent, which are
//!   kept between runs and go on the system's recent list too.
//!
//! `--self-test` checks dropped files, a second copy, the recent list and
//! a chosen folder in a real window (`TestWindows`).

mod self_test;

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dovetail::commands::{CommandScope, Commands, Menu, MenuBar};
use dovetail::documents::{
  Document, DocumentFrame, DocumentKind, Question, RecentFiles,
};
use dovetail::prelude::*;
use dovetail::theme::theme;
use dovetail::{
  Align, Border, DropHandler, DropKind, DroppedFiles, Edges, Element,
  ElementKind, FileDialog, Length, Role, Signal, Style, show_file_dialog,
};

/// The name the running copy is found by, and the settings folder's.
pub(crate) const APP: &str = "dovetail-example-files";

/// How many characters of a file are shown.
const SHOWN: usize = 4000;

/// What the self-test reads and drives.
#[derive(Clone, Copy)]
pub(crate) struct State {
  pub(crate) doc: Document<String>,
  pub(crate) recent: RecentFiles,
}

thread_local! {
  pub(crate) static STATE: Cell<Option<State>> = const { Cell::new(None) };
  /// Where the recent files are kept, for the self-test; the settings
  /// folder otherwise.
  pub(crate) static RECENT_FILE: Cell<Option<&'static Path>> = const { Cell::new(None) };
}

/// Text files: read as UTF-8, written back as they are.
fn kind() -> DocumentKind<String> {
  DocumentKind::new(
    "Text",
    &["txt", "md"],
    String::new,
    |text: &String| text.clone().into_bytes(),
    |bytes| {
      String::from_utf8(bytes.to_vec())
        .map_err(|_| "it is not text in UTF-8".to_owned())
    },
  )
}

/// True for a file the viewer shows: a text file, by its extension.
pub(crate) fn is_text(path: &Path) -> bool {
  path
    .extension()
    .and_then(|e| e.to_str())
    .is_some_and(|e| {
      matches!(
        e.to_ascii_lowercase().as_str(),
        "txt" | "md" | "rs" | "toml" | "log" | "csv" | "json"
      )
    })
}

/// The name a file is shown by.
fn name_of(path: &Path) -> String {
  path.file_name().map_or_else(
    || path.display().to_string(),
    |n| n.to_string_lossy().into_owned(),
  )
}

/// The text files in `folder`, by name.
fn text_files(folder: &Path) -> Vec<PathBuf> {
  let Ok(entries) = std::fs::read_dir(folder) else {
    return Vec::new();
  };
  let mut files: Vec<PathBuf> = entries
    .flatten()
    .map(|e| e.path())
    .filter(|p| p.is_file() && is_text(p))
    .collect();
  files.sort();
  files
}

/// Asks for a folder, and lists its text files.
fn choose_folder(
  doc: Document<String>,
  listed: Signal<Option<(PathBuf, Vec<PathBuf>)>>,
) {
  let mut dialog = FileDialog::choose_folder("Open Folder");
  // Start in the folder listed now.
  dialog.folder = listed.get().map(|(folder, _)| folder);
  let done = Callback::new(move |chosen: Option<PathBuf>| {
    // `None` when the user cancelled.
    if let Some(folder) = chosen {
      let files = text_files(&folder);
      listed.set(Some((folder, files)));
    }
  });
  // Where the system has no dialog, the document's frame shows its own.
  if show_file_dialog(dialog.clone(), done.clone()).is_err() {
    doc
      .file()
      .set_question(Some(Question::ChooseFile(dialog, done)));
  }
}

/// The text files of the folder chosen, each a button that opens it.
fn folder_list(
  doc: Document<String>,
  folder: &Path,
  files: &[PathBuf],
) -> View {
  let rows: Vec<View> = if files.is_empty() {
    vec![View::text("No text files here.")]
  } else {
    files
      .iter()
      .cloned()
      .map(|file| {
        let name = name_of(&file);
        ui! {
          Button {
            text: name,
            kind: ButtonKind::Quiet,
            on_click: move |()| doc.file().open_file(file.clone()),
          }
        }
      })
      .collect()
  };
  Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fixed(180.0),
      height: Length::Fill,
      gap: 2.0,
      align: Align::Start,
      scroll: true,
      ..Style::default()
    })
    .role(Role::Group)
    .label(format!("Files in {}", name_of(folder)))
    .children(rows)
    .into()
}

/// The page files are dropped on: it shows the open file, and while files
/// are over it says whether it takes them.
fn page(
  doc: Document<String>,
  over: Signal<Option<bool>>,
) -> View {
  let colors = theme().colors;
  let text = doc.get();
  let shown: String = if text.is_empty() {
    "Drop a text file here, or choose File > Open.".to_owned()
  } else {
    text.chars().take(SHOWN).collect()
  };
  let (border, background) = match over.get() {
    Some(true) => (colors.primary, colors.primary_container),
    Some(false) => (colors.error, colors.surface),
    None => (colors.outline_variant, colors.surface),
  };
  let takes = DropHandler::new(move |e| {
    let Some(files) = e.data.get::<DroppedFiles>() else {
      return false;
    };
    let text: Vec<&PathBuf> = files.0.iter().filter(|f| is_text(f)).collect();
    match e.kind {
      DropKind::Over => over.set(Some(!text.is_empty())),
      DropKind::Leave => over.set(None),
      DropKind::Drop => {
        over.set(None);
        // The first text file opens; the viewer shows one at a time.
        if let Some(first) = text.first() {
          doc.file().open_file((*first).clone());
        }
      },
    }
    !text.is_empty()
  });
  Element::new(ElementKind::Column)
    .style(Style {
      grow: 1.0,
      width: Length::Fill,
      height: Length::Fill,
      padding: Edges::all(12.0),
      align: Align::Stretch,
      background,
      border: Border { width: 2.0, color: border },
      radius: 6.0.into(),
      scroll: true,
      ..Style::default()
    })
    .role(Role::Group)
    .label("Page")
    .description("Drop text files here to open them")
    .on_drop(takes)
    .children([View::text(shown)])
    .into()
}

#[component]
fn Viewer() -> View {
  let doc = use_state(|| Document::new(kind())).get();
  let recent = use_state(|| match RECENT_FILE.get() {
    Some(file) => RecentFiles::kept_in(Some(file.to_owned()), 10),
    None => RecentFiles::new(APP, 10),
  })
  .get();
  let commands = use_state(Commands::new).get();
  let over = use_state(|| None::<bool>);
  // The folder chosen, and its text files as they were then.
  let listed = use_state(|| None::<(PathBuf, Vec<PathBuf>)>);
  use_state(move || {
    doc.file().use_recent(recent);
    doc.file().add_commands(commands);
    commands.define("folder.open", "Open Folder...", None, move || {
      choose_folder(doc, listed);
    });
  });
  STATE.set(Some(State { doc, recent }));
  // Files from a second copy, or from the Finder, open here.
  dovetail::on_open_files(move |files: Vec<PathBuf>| {
    if let Some(first) = files.into_iter().find(|f| is_text(f)) {
      doc.file().open_file(first);
    }
  });

  let open_recent = Menu::new("Open Recent")
    .list(recent.menu(move |path| doc.file().open_file(path)));
  let menus = vec![
    Menu::new("File")
      .command("file.open")
      .command("folder.open")
      .submenu(open_recent)
      .separator()
      .command("file.save"),
  ];
  let status = match doc.file().path() {
    Some(path) => format!(
      "{} - {} lines",
      name_of(&path),
      doc.read(|t| t.lines().count())
    ),
    None => "No file open".to_owned(),
  };
  let mut beside = Vec::new();
  if let Some((folder, files)) = listed.get() {
    beside.push(folder_list(doc, &folder, &files));
  }
  beside.push(page(doc, over));
  let content: View = Element::new(ElementKind::Row)
    .style(Style {
      width: Length::Fill,
      grow: 1.0,
      gap: 8.0,
      align: Align::Stretch,
      ..Style::default()
    })
    .children(beside)
    .into();
  let body: View = Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fill,
      height: Length::Fill,
      gap: 8.0,
      padding: Edges::all(8.0),
      align: Align::Stretch,
      ..Style::default()
    })
    .children([
      ui! { MenuBar { commands: commands, menus: menus } },
      ui! { Text { value: status, size: Some(13.0) } },
      content,
    ])
    .into();
  ui! {
    DocumentFrame {
      file: doc.file(),
      app: "Files",
      CommandScope { commands: commands, { body } }
    }
  }
}

fn main() -> ExitCode {
  let args = dovetail::args();
  if std::env::args().any(|a| a == "--self-test") {
    return self_test::run();
  }
  // The self-test names its own copy, so it never meets one you run.
  let name = args
    .options
    .iter()
    .find_map(|o| o.strip_prefix("--copy-name="))
    .unwrap_or(APP)
    .to_owned();
  // A copy already running gets the files, and this one ends.
  if dovetail::single_instance(Some(&name)) == dovetail::Instance::HandedOver {
    println!("files: the running copy opens them");
    return ExitCode::SUCCESS;
  }
  // The files it was started with open as it starts.
  dovetail::queue_open_files(args.files);
  match dovetail::run("Files", ui! { Viewer {} }) {
    Ok(()) => ExitCode::SUCCESS,
    Err(e) => {
      eprintln!("files: {e}");
      ExitCode::FAILURE
    },
  }
}
