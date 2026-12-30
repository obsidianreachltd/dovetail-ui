//! The views: the frame round a document's window, the questions it asks,
//! its own file dialog, and a box that shows a task's progress.

use std::path::{Path, PathBuf};

use dovetail::{
  Align, Border, Callback, Children, Edges, Element, ElementKind, FileDialog,
  FileDialogKind, Length, Progress, Role, Style, View, use_state,
};
use dovetail_controls::{Dialog, DialogButton, ProgressBar, TextField};
use dovetail_locale::{NumberFormat, tr};
use dovetail_macros::{component, ui};

use crate::document::{After, DocumentFile, Question};

/// The frame round a document's window. It fills the window with its
/// children, sets the window's title (the file's name, with `*` while
/// there are unsaved changes, and `app`), asks before the window closes
/// with unsaved changes, and shows the document's questions.
///
/// A notes editor's window: the frame round its content, with the file
/// commands and their shortcuts:
///
/// ```
/// # extern crate dovetail_core as dovetail;
/// use dovetail::{Tree, View, use_state};
/// use dovetail_commands::{CommandScope, Commands};
/// use dovetail_controls::Text;
/// use dovetail_documents::{Document, DocumentFrame};
/// use dovetail_macros::{component, ui};
/// # use dovetail_documents::DocumentKind;
/// # fn notes() -> DocumentKind<Vec<String>> {
/// #   DocumentKind::new("Notes", &["notes"], Vec::new, |n: &Vec<String>| {
/// #     n.join("\n").into_bytes()
/// #   }, |bytes| -> Result<Vec<String>, String> {
/// #     let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
/// #     Ok(text.lines().map(str::to_owned).collect())
/// #   })
/// # }
///
/// #[component]
/// fn Editor() -> View {
///   let doc = use_state(|| Document::new(notes())).get();
///   let commands =
///     use_state(move || doc.file().add_commands(Commands::new())).get();
///   ui! {
///     DocumentFrame {
///       file: doc.file(),
///       app: "Notes",
///       CommandScope {
///         commands: commands,
///         Text { value: format!("{} notes", doc.read(Vec::len)) }
///       }
///     }
///   }
/// }
///
/// let mut tree = Tree::new();
/// tree.mount(ui! { Editor {} });
/// ```
#[component]
pub fn DocumentFrame(
  file: DocumentFile,
  #[prop(into)] app: String,
  children: Children,
) -> View {
  let body: View = Element::new(ElementKind::Column)
    .style(Style {
      width: Length::Fill,
      height: Length::Fill,
      align: Align::Stretch,
      ..Style::default()
    })
    .children(children)
    .into();
  let mut parts = vec![body];
  if let Some(question) = file.question() {
    parts.push(question_view(file, question));
  }
  Element::new(ElementKind::Stack)
    .style(Style {
      width: Length::Fill,
      height: Length::Fill,
      align: Align::Stretch,
      ..Style::default()
    })
    .window_title(file.title(&app))
    .close_guard(
      file.close_guard(),
      Callback::new(move |()| file.ask(After::Close)),
    )
    .children(parts)
    .into()
}

fn question_view(
  file: DocumentFile,
  question: Question,
) -> View {
  let cancel = move |()| file.keep_open();
  match question {
    Question::Unsaved(after) => {
      let name = file.name();
      // One whole sentence for each thing being done, so that a
      // translation can order its words as the language needs.
      let message = match &after {
        After::New => tr!("unsaved-new", name = name),
        After::Open => tr!("unsaved-open", name = name),
        After::OpenFile(path) => {
          let other = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
          );
          tr!("unsaved-open-file", name = name, other = other)
        },
        After::Close => tr!("unsaved-close", name = name),
      };
      let (save_after, drop_after) = (after.clone(), after);
      ui! {
        Dialog {
          title: tr!("unsaved-title"),
          message: message,
          buttons: vec![
            DialogButton::new(tr!("save"), move || file.save(Some(save_after.clone()))),
            DialogButton::new(tr!("dont-save"), move || file.carry_out(drop_after.clone())),
            DialogButton::new(tr!("cancel"), move || file.keep_open()),
          ],
          on_cancel: cancel,
        }
      }
    },
    // What went wrong in the user's language, and below it the error's
    // own text, which stays English for developers.
    Question::Failed(error) => ui! {
      Dialog {
        title: tr!("failed-title"),
        message: error.summary(),
        content: Some(wrapped(error.to_string())),
        buttons: vec![DialogButton::new(tr!("ok"), move || file.keep_open())],
        on_cancel: cancel,
      }
    },
    Question::Recover(found) => {
      let newest = &found[0];
      let message = recover_message(&newest.name(), newest.written);
      let (keep, drop) = (found.clone(), found);
      ui! {
        Dialog {
          title: tr!("recover-title"),
          message: message,
          buttons: vec![
            DialogButton::new(tr!("recover"), move || {
              if let Err(e) = file.recover(&keep) {
                file.set_question(Some(Question::Failed(e)));
              }
            }),
            DialogButton::new(tr!("discard"), move || {
              for r in &drop {
                r.discard();
              }
              file.set_question(None);
            }),
          ],
          on_cancel: cancel,
        }
      }
    },
    Question::ChooseFile(dialog, done) => {
      ui! { FilePicker { file: file, dialog: dialog, done: done } }
    },
  }
}

/// Text that goes on to the next line in a dialog when it is long, as an
/// error with a file's path can be.
fn wrapped(text: String) -> View {
  Element::new(ElementKind::Box)
    .style(Style { wrap: Some(true), ..Style::default() })
    .children([View::text(text)])
    .into()
}

/// The question for recovered work called `name`, written at `time`:
/// one whole sentence for each way of saying how long ago that was.
fn recover_message(
  name: &str,
  time: std::time::SystemTime,
) -> String {
  let secs = time.elapsed().map_or(0, |d| d.as_secs());
  match secs {
    0..60 => tr!("recover-now", name = name),
    60..3600 => tr!("recover-minutes", name = name, minutes = secs / 60),
    _ => tr!("recover-hours", name = name, hours = secs / 3600),
  }
}

/// Where the picker starts: the dialog's folder and name, or the current
/// folder.
fn start_path(dialog: &FileDialog) -> PathBuf {
  let folder = dialog
    .folder
    .clone()
    .or_else(|| std::env::current_dir().ok())
    .unwrap_or_default();
  match &dialog.name {
    Some(name) if dialog.kind != FileDialogKind::Folder => folder.join(name),
    _ => folder.join(""),
  }
}

/// The files in `folder` that the dialog's first filter takes, by name.
fn files_in(
  folder: &Path,
  dialog: &FileDialog,
) -> Vec<PathBuf> {
  let Ok(entries) = std::fs::read_dir(folder) else {
    return Vec::new();
  };
  let filter = dialog.filters.first();
  let mut files: Vec<PathBuf> = entries
    .flatten()
    .map(|e| e.path())
    .filter(|p| p.is_file() && filter.is_none_or(|f| f.accepts(p)))
    .collect();
  files.sort();
  files.truncate(12);
  files
}

/// The folders in `folder`, by name, without those whose names start with
/// a dot, which are hidden on most systems.
fn folders_in(folder: &Path) -> Vec<PathBuf> {
  let Ok(entries) = std::fs::read_dir(folder) else {
    return Vec::new();
  };
  let mut folders: Vec<PathBuf> = entries
    .flatten()
    .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
    .map(|e| e.path())
    .filter(|p| p.is_dir())
    .collect();
  folders.sort();
  folders.truncate(12);
  folders
}

/// The file dialog drawn by Dovetail, for systems with none of their own
/// (D0017): a path to type, and the files in its folder to pick from. To
/// choose a folder (D0063), it lists the folders in the one typed, and a
/// press goes into one.
#[component]
fn FilePicker(
  file: DocumentFile,
  dialog: FileDialog,
  done: Callback<Option<PathBuf>>,
) -> View {
  let path = use_state({
    let dialog = dialog.clone();
    move || start_path(&dialog).display().to_string()
  });
  let typed = PathBuf::from(path.get());
  let folder = if typed.is_dir() {
    typed.clone()
  } else {
    typed
      .parent()
      .map(Path::to_owned)
      .unwrap_or_default()
  };
  let pick_folder = dialog.kind == FileDialogKind::Folder;
  let found = if pick_folder {
    folders_in(&folder)
  } else {
    files_in(&folder, &dialog)
  };
  let rows: Vec<View> = found
    .into_iter()
    .map(|p| {
      let name = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
      // A folder ends in a separator, so a name can be typed after it.
      let p = if pick_folder { p.join("") } else { p };
      let shown = p.display().to_string();
      Element::new(ElementKind::Box)
        .style(Style {
          padding: Edges::xy(6.0, 3.0),
          radius: dovetail_theme::theme().shapes.small.into(),
          ..Style::default()
        })
        .role(Role::ListBoxOption)
        .focusable(true)
        .on_press(Callback::new(move |()| path.set(shown.clone())))
        .children([View::text(name)])
        .into()
    })
    .collect();
  let list: View = Element::new(ElementKind::Column)
    .style(Style {
      gap: 2.0,
      padding: Edges::all(4.0),
      align: Align::Stretch,
      border: Border {
        width: 1.0,
        color: dovetail_theme::theme().colors.outline_variant,
      },
      radius: dovetail_theme::theme().shapes.small.into(),
      min_height: 2.0 * dovetail_theme::theme().sizes().row,
      ..Style::default()
    })
    .role(Role::ListBox)
    .label(if pick_folder {
      tr!("folders-in", folder = folder.display().to_string())
    } else {
      tr!("files-in", folder = folder.display().to_string())
    })
    .children(if rows.is_empty() {
      vec![View::text(if pick_folder {
        tr!("no-folders")
      } else {
        tr!("no-files")
      })]
    } else {
      rows
    })
    .into();
  let field = ui! {
    TextField {
      value: path.get(),
      on_change: move |v| path.set(v),
      width: 440.0,
      label: if pick_folder { tr!("folder-field") } else { tr!("file-field") },
    }
  };
  let content: View = Element::new(ElementKind::Column)
    .style(Style {
      gap: 8.0,
      align: Align::Stretch,
      ..Style::default()
    })
    .children([field, list])
    .into();
  let save = dialog.kind == FileDialogKind::Save;
  let ext = dialog.default_extension().map(str::to_owned);
  let choose = {
    let done = done.clone();
    move || {
      let mut chosen = PathBuf::from(path.get());
      if pick_folder {
        if chosen.is_dir() {
          file.set_question(None);
          done.call(Some(chosen));
        }
        return;
      }
      if chosen.as_os_str().is_empty() || chosen.is_dir() {
        return;
      }
      if save
        && chosen.extension().is_none()
        && let Some(ext) = &ext
      {
        chosen.set_extension(ext);
      }
      if !save && !chosen.is_file() {
        return;
      }
      file.set_question(None);
      done.call(Some(chosen));
    }
  };
  let cancel = move || {
    file.set_question(None);
    done.call(None);
  };
  let cancel_key = cancel.clone();
  ui! {
    Dialog {
      title: dialog.title.clone(),
      message: "",
      content: Some(content),
      buttons: vec![
        DialogButton::new(
          match dialog.kind {
            FileDialogKind::Open => tr!("open"),
            FileDialogKind::Save => tr!("save"),
            FileDialogKind::Folder => tr!("choose"),
          },
          choose,
        ),
        DialogButton::new(tr!("cancel"), cancel),
      ],
      on_cancel: move |()| cancel_key(),
    }
  }
}

/// A box above the window that shows a task's progress, with a Cancel
/// button that calls `on_cancel`. Show it while the task runs.
#[component]
pub fn TaskProgress(
  #[prop(into)] title: String,
  #[prop(default)] progress: Option<Progress>,
  on_cancel: Callback<()>,
) -> View {
  let progress = progress.unwrap_or_default();
  let percent = progress.fraction.map_or_else(String::new, |f| {
    NumberFormat::current().percent(f64::from(f), 0)
  });
  let line = match (progress.message.is_empty(), percent.is_empty()) {
    (true, _) => percent,
    (false, true) => progress.message.clone(),
    (false, false) => {
      tr!(
        "progress-line",
        message = &progress.message,
        percent = percent
      )
    },
  };
  let content: View = Element::new(ElementKind::Column)
    .style(Style { gap: 8.0, ..Style::default() })
    .children([
      ui! { ProgressBar { value: progress.fraction, width: 320.0, label: title.clone() } },
      wrapped(line),
    ])
    .into();
  let cancel = on_cancel.clone();
  ui! {
    Dialog {
      title: title,
      content: Some(content),
      buttons: vec![DialogButton::new(tr!("cancel"), move || cancel.call(()))],
      on_cancel: move |()| on_cancel.call(()),
    }
  }
}
