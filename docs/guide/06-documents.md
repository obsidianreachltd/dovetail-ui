# 6. Documents

In this chapter a garden becomes a *document*: it is saved as a `.garden` file and opened again. The window's title shows the file's name, with a `*` while there are unsaved changes. Garden Planner asks before unsaved changes are lost, and lists recent files in its File menu. It keeps unsaved work safe in case it stops, and opens a `.garden` file that the system gives it, or that is dropped on its window. It also exports the garden for a spreadsheet.

The parts come from `dovetail::documents`:

<!-- sample: src/bin/chapter-06.rs#imports -->
```rust
use dovetail::documents::{Document, DocumentFrame, DocumentKind, RecentFiles, Recovery};
```

## What a garden is

Everything that is saved goes in one type, here `Garden`: the plants, and the id the next plant gets. Everything else, such as which plant is chosen and how the table is sorted, stays in the window's own state, and is not saved.

The name `Garden` now means something new. In chapter 5 it held the signals the commands change. From here on it is the data that is saved, and the commands are given `Parts`, shown [below](#the-file-commands).

<!-- sample: src/bin/chapter-06.rs#garden -->
```rust
/// A garden: what a `.garden` file holds.
#[derive(Clone, Debug, PartialEq)]
struct Garden {
    plants: Vec<Plant>,
    /// The id the next plant gets.
    next_id: u64,
}

impl Garden {
    fn new() -> Garden {
        Garden {
            plants: Vec::new(),
            next_id: 1,
        }
    }
}
```

### The file

A `DocumentKind` says what the document is called, its file extensions, how to make an empty one, and how to turn it into bytes and back:

<!-- sample: src/bin/chapter-06.rs#format -->
```rust
/// The first line of every `.garden` file.
const HEADER: &str = "dovetail-garden 1";

impl Garden {
    /// The file's text: the header, then a line for each plant, as
    /// `plant ID KIND SPACING PERENNIAL NAME`.
    fn to_text(&self) -> String {
        let mut text = format!("{HEADER}\n");
        for p in &self.plants {
            let perennial = u8::from(p.perennial);
            text += &format!(
                "plant {} {} {} {perennial} {}\n",
                p.id, p.kind, p.spacing, p.name
            );
        }
        text
    }

    /// Reads a file's text, or says what is wrong with it.
    fn from_text(text: &str) -> Result<Garden, String> {
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err("this is not a garden file".to_string());
        }
        let mut garden = Garden::new();
        for (n, line) in lines.enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let bad = || format!("line {} is not a plant", n + 2);
            let words: Vec<&str> = line.splitn(6, ' ').collect();
            let [_, id, kind, spacing, perennial, name] = words[..] else {
                return Err(bad());
            };
            let plant = Plant {
                id: id.parse().map_err(|_| bad())?,
                kind: kind
                    .parse()
                    .ok()
                    .filter(|k| *k < KINDS.len())
                    .ok_or_else(bad)?,
                spacing: spacing.parse().map_err(|_| bad())?,
                perennial: perennial == "1",
                name: name.to_string(),
            };
            garden.next_id = garden.next_id.max(plant.id + 1);
            garden.plants.push(plant);
        }
        Ok(garden)
    }
}

/// The kind of document a garden is.
fn kind() -> DocumentKind<Garden> {
    DocumentKind::new(
        "Garden",
        &["garden"],
        Garden::new,
        |garden: &Garden| garden.to_text().into_bytes(),
        |bytes| {
            let text = std::str::from_utf8(bytes).map_err(|_| "the file is not text")?;
            Garden::from_text(text)
        },
    )
}
```

Garden Planner writes plain text, a line for each plant, so a garden file can be read and compared in version control. Any format works: JSON through a crate such as `serde_json`, or a binary format of your own. Reading must check what it reads, and say what is wrong rather than panic, because people open the wrong files.

Every garden can be written, so `to_bytes` here gives plain bytes. If your document can hold something its format cannot write, return a `Result` instead, as `from_bytes` does. An error refuses the save: the file on disk is not touched, the changes stay unsaved, and `DocumentFrame` shows the reason. Recovery copies are written the same way, so while a document refuses, the last copy is kept but newer changes are not in it. Refuse only what cannot be written, not work that is merely unfinished.

Saving makes the bytes and writes the file on the UI thread, which is quick for a garden. If your documents can be many megabytes, add `for_task` to the kind. It copies the document, and the bytes are then made and written on another thread, so the window goes on working during a save. The API docs of `DocumentKind::for_task` have an example, and say what changes for your code.

Start the file with a header that names the format and its version, as `dovetail-garden 1` does. When the format changes, the version tells new code how to read old files.

## The document

Make the `Document` with `use_state`, like any state:

<!-- sample: src/bin/chapter-06.rs#state -->
```rust
let doc = use_state(|| Document::new(kind())).get();
let recent = use_state(|| {
    let file = settings.as_ref().map(|dir| dir.join("recent.txt"));
    RecentFiles::kept_in(file, 10)
})
.get();
// A report left by a run that panicked shows first, and the offer to
// recover unsaved work waits until it is closed.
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
        doc.file().use_recent(recent);
        if crash.map(Option::is_none) {
            keep();
        }
    }
});
```

The `crash` and `keep` lines show a report of a crash before the offer to recover unsaved work. [When something goes wrong](#when-something-goes-wrong) explains them.

A `Document` holds the data and knows its file:

| Call | What it does |
|---|---|
| `doc.get()`, `doc.read(\|g\| ...)` | Read the data, as a signal's `get` and `map` do. |
| `doc.edit(name, \|g\| ...)` | Change the data, as one step that can be undone. |
| `doc.edit_joined(name, key, \|g\| ...)` | The same, joined to the last step when it had the same key, as in chapter 5. |
| `doc.file()` | The file side: its path, its name, whether there are unsaved changes, saving and opening. |

Change the data only with `edit` and `edit_joined`. Each one goes in the document's own history, so it can be undone, and marks the document as changed. Undoing back to where it was saved marks it as unchanged again.

The editor and the commands from chapter 5 now edit the document. Here is the editor's `edit`:

<!-- sample: src/bin/chapter-06.rs#editor -->
```rust
/// The chosen plant's details, each in a control that edits the document.
#[component]
fn PlantEditor(plant: Plant, doc: Document<Garden>) -> View {
    let id = plant.id;
    // Changes the plant whose id is `id`, as a step named `name`. Changes
    // with the same `join` key in a row undo as one.
    let edit = move |name: &str, join: Option<String>, change: &dyn Fn(&mut Plant)| {
        let change = |garden: &mut Garden| {
            if let Some(plant) = garden.plants.iter_mut().find(|p| p.id == id) {
                change(plant);
            }
        };
        match join {
            Some(key) => doc.edit_joined(name, &key, change),
            None => doc.edit(name, change),
        }
    };
```

### Sorting is not an edit

The table sorts a copy of the plants for showing, not the document:

<!-- sample: src/bin/chapter-06.rs#table -->
```rust
/// The garden's plants, in a table, sorted as its header asks. Sorting
/// changes only what is shown, not the document.
#[component]
fn PlantTable(
    doc: Document<Garden>,
    selection: Selection,
    sort: Signal<Option<Sort>>,
    inches: bool,
) -> View {
    let mut list = doc.read(|garden| garden.plants.clone());
    if let Some(by) = sort.get() {
        sort_plants(&mut list, by);
    }
```

Sorting the document itself would mark it as changed, and put the sort in the undo history, when nothing in the garden has changed.

Dragging rows is different: the user chose an order, so it is saved. The rows were dropped where they show, which may be sorted, so the drop sorts the document as shown first, then moves them, as one step:

<!-- sample: src/bin/chapter-06.rs#drop -->
```rust
draggable: true,
// Moves them in the order shown, and keeps that order.
on_drop: Some(Callback::new(move |dropped: RowsDropped| {
    let by = sort.get();
    doc.edit("Move plants", |garden| {
        if let Some(by) = by {
            sort_plants(&mut garden.plants, by);
        }
        move_plants(&mut garden.plants, &dropped.keys, dropped.at);
    });
    sort.set(None);
})),
```

## The file commands

`doc.file().add_commands` defines New, Open, Save and Save As, with their usual shortcuts, and Undo and Redo for the document's history. The plant commands follow, as in chapter 5 but editing the document.

The commands are given `Parts`, which takes the place of chapter 5's `Garden`. It holds the document in place of the plants' signals, and its `chosen` and `add` read and edit the document:

<!-- sample: src/bin/chapter-06.rs#parts -->
```rust
/// What the commands change.
#[derive(Clone, Copy, PartialEq)]
struct Parts {
    doc: Document<Garden>,
    name: Signal<String>,
    selection: Selection,
    /// A message for the status bar, such as where the garden was
    /// exported.
    note: Signal<Option<String>>,
}

impl Parts {
    /// The id of the chosen plant, if there is one.
    fn chosen(self) -> Option<u64> {
        let id = self.selection.keys().first()?.number()?;
        self.doc
            .read(|garden| garden.plants.iter().any(|p| p.id == id).then_some(id))
    }

    /// Adds `plant`, with the next id, and chooses it.
    fn add(self, mut plant: Plant, step: &str) {
        let id = self.doc.read(|garden| garden.next_id);
        plant.id = id;
        self.doc.edit(step, |garden| {
            garden.plants.push(plant);
            garden.next_id += 1;
        });
        let at = self.doc.read(|garden| garden.plants.len() - 1);
        self.selection.select_only(at, ViewKey::from(id));
    }
}
```

The sample leaves out Add plant and Duplicate plant, which are as in chapter 5 but edit the document:

<!-- sample: src/bin/chapter-06.rs#commands -->
```rust
/// Garden Planner's commands: the file commands, Undo and Redo from the
/// document, and the plant commands.
fn define_commands(p: Parts) -> Commands {
    let commands = p
        .doc
        .file()
        .add_commands(Commands::new())
        .define("plant.remove", "Remove plant", Some("Delete"), move || {
            let Some(id) = p.chosen() else { return };
            p.doc.edit("Remove plant", |garden| {
                garden.plants.retain(|x| x.id != id)
            });
            p.selection.clear();
        })
        .enabled_when("plant.remove", move || p.chosen().is_some())
        .define("plant.copy", "Copy plant", Some("Mod+C"), move || {
            let Some(id) = p.chosen() else { return };
            if let Some(text) = p
                .doc
                .read(|g| g.plants.iter().find(|x| x.id == id).map(plant_text))
            {
                // The clipboard can be busy, or missing on a server with no
                // desktop. Then nothing is copied.
                let _ = set_clipboard_text(&text);
            }
        })
        .enabled_when("plant.copy", move || p.chosen().is_some())
        .define("plant.paste", "Paste plant", Some("Mod+V"), move || {
            if let Some(plant) = clipboard_text().and_then(|text| plant_from_text(&text)) {
                p.add(plant, "Paste plant");
            }
        })
        .define("file.export", "Export as CSV...", None, move || {
            export_csv(p)
        })
        .define_toggle("view.status_bar", "Status bar", None, |_| {})
        .define_choice("view.cm", "units", "Centimetres", None, || {})
        .define_choice("view.inches", "units", "Inches", None, || {})
        .with_icon("edit.undo", icons::undo())
        .with_icon("edit.redo", icons::redo())
        .with_icon("plant.remove", remove_icon())
        .with_icon("plant.add", icons::plus());
    // A toggle starts off, but the status bar starts shown.
    commands.set_on("view.status_bar", true);
    commands
}
```

- **Save** saves to the document's file, or asks for one the first time, through the system's save dialog.
- **New** and **Open** ask whether to save first when there are unsaved changes.
- Saving writes a new file next to the old one, then puts it in the old one's place, so a failed save never leaves half a file.

The File menu has them, and the recent files between Open and Save:

<!-- sample: src/bin/chapter-06.rs#menus -->
```rust
let menus = vec![
    Menu::new("File")
        .command("file.new")
        .command("file.open")
        .list(recent.menu(move |path| doc.file().open_file(path)))
        .separator()
        .command("file.save")
        .command("file.save_as")
        .command("file.export"),
```

## The frame

`DocumentFrame` goes round the window's content:

<!-- sample: src/bin/chapter-06.rs#frame -->
```rust
ui! {
    DocumentFrame {
        file: doc.file(),
        app: "Garden Planner",
        CommandScope {
            commands: commands,
            Column {
                gap: 0.0,
                MenuBar { commands: commands, menus: menus }
                { toolbar }
                { body }
                if commands.is_on("view.status_bar") == Some(true) {
                    StatusBar {
                        Text { value: count_text(doc.read(|g| g.plants.len())) }
                        Text { value: parts.note.get().unwrap_or_default() }
                    }
                }
            }
            CommandSearch { commands: commands }
            { report }
        }
    }
}
```

It:

- sets the window's title to the file's name and the application's, as in `vegetables.garden* - Garden Planner`;
- asks whether to save when the window is closed, or the application quits, with unsaved changes;
- shows the document's questions, such as "Save changes?", and says when a file cannot be opened or saved.

## Recent files

`RecentFiles` keeps a list of the files opened and saved, and the system's own list hears of them too, so they appear in the taskbar's or Dock's menu and in the system's recent documents. `RecentFiles::menu` makes the menu items. To put them in a menu of their own, as many applications do, give them to a submenu: `.submenu(Menu::new("Open Recent").list(recent.menu(..)))`. `use_recent` tells the document to add to the list.

Keep the list in a file in the application's settings folder, so it lasts between runs. `dovetail::app_settings_dir()` gives the application's own folder on each system, named by the id in its `Cargo.toml`. Its log is there too, so everything it keeps is in one place. Garden Planner's `main` passes it to `App` as `settings`, so the self-test can give a folder of its own.

## Recovery after a crash

`keep_recovery` keeps a copy of unsaved work in a folder, a moment after each change. When the document is saved or closed properly, the copy goes. If the program stops before then, because of a crash or a power cut, the copy is still there. The next time it starts, `DocumentFrame` offers to recover it.

## When something goes wrong

Dovetail keeps a log, and writes a report when the program panics, so you can find out what happened on someone else's computer.

### The log

Write to the log with `error!`, `warning!`, `info!` and `detail!`, not `println!`. Each takes a part first, a short name for what the message is about, then the text, as `format!` does. Garden Planner logs each garden the system asks it to open, with `dovetail::info!("files", "opening {} from the system", file.display())`, as [Files from the system](#files-from-the-system) shows.

Dovetail's own messages use parts such as `gpu`, `fonts`, `files` and `window`. Choose parts of your own for your application's messages.

Once `set_identity` has run, each run writes its own file in the `logs` folder of the application's settings folder. On Windows that is `%APPDATA%\<id>\logs`. The newest 10 files are kept. The file keeps information, warnings and errors. Details, the fourth level, are left out unless asked for.

The `DOVETAIL_LOG` environment variable chooses what is kept: a level for every part, then a level for each part named. For example, `DOVETAIL_LOG=warning,files=detail` keeps only warnings and errors, apart from every message about files. With `DOVETAIL_LOG` set, or under `dovetail dev`, the messages go to the terminal too.

In a test, `TestUi::logged(level)` returns what was logged at that level or above, so a test can check that a message was written ([chapter 10](10-testing.md) covers tests).

### A panic

A panic is a bug, but the user's work should survive it. When code on the user interface's thread panics, Dovetail:

1. stops running the application's code;
2. runs the *rescues*. A document with recovery writes a copy of its unsaved changes at once, and `Settings` writes a change that is still waiting;
3. writes a report beside the log, in a file ending `.crash.txt`. It says what panicked and where, and what was saved. It holds nothing from the documents, but a panic's own message may quote anything;
4. ends the program with exit code 101.

To save something of your own, register a rescue with `dovetail::on_panic`. It returns a guard: the rescue runs only while the guard is kept.

### Showing the report

On the next start, `dovetail::crash_reports()` lists the reports the user has not seen, newest first. `CrashReportDialog` shows one. Its **Copy** button puts the report on the clipboard, ready to send to you, and **Open folder** shows its folder. **Close** marks it seen, so it does not show again:

<!-- sample: src/bin/chapter-06.rs#crash-report -->
```rust
// The report, while it is shown. Closing it marks it seen.
let report = View::fragment(crash.get().map(|report| {
    ui! {
        CrashReportDialog {
            report: report,
            on_close: move |()| {
                crash.set(None);
                keep();
            },
        }
    }
}));
```

Garden Planner shows the report before `DocumentFrame` offers to recover unsaved work. The work is offered once the report is closed, which is what `keep` is for in [the document's state](#the-document).

## Files from the system

When someone opens a `.garden` file from their file manager, the system starts Garden Planner with the file. If it is already running, a second copy starts. Three calls in `main` and `Planner` handle both cases:

<!-- sample: src/bin/chapter-06.rs#main -->
```rust
fn main() {
    dovetail::set_identity(dovetail::identity!());
    // One Garden Planner at a time: a garden opened while it runs opens in
    // the running copy, and this one ends.
    if dovetail::single_instance(None) == dovetail::Instance::HandedOver {
        return;
    }
    // Gardens it was started with, as the file manager starts it.
    dovetail::queue_open_files(dovetail::args().files);
    let settings = dovetail::app_settings_dir();
    if let Err(error) = dovetail::run("Garden Planner", ui! { App { settings: settings } }) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
```

<!-- sample: src/bin/chapter-06.rs#system -->
```rust
// Gardens the system asks to open: from the file manager, or from a
// second copy started with a file.
dovetail::on_open_files(move |files: Vec<PathBuf>| {
    let garden = files
        .into_iter()
        .find(|f| f.extension().is_some_and(|e| e == "garden"));
    if let Some(file) = garden {
        dovetail::info!("files", "opening {} from the system", file.display());
        doc.file().open_file(file);
    }
});
```

- **`single_instance`** checks whether a copy is already running. If one is, it hands this copy's files to it and returns `Instance::HandedOver`, and this copy ends.
- **`queue_open_files`** passes on the files this copy was started with.
- **`on_open_files`** receives files, from this copy's command line, from a second copy, or from macOS's Finder, which sends files to the running application rather than starting a new one.

The system only knows to open `.garden` files with Garden Planner once it is installed, which [chapter 11](11-packaging.md) covers. Until then, try it from a terminal: `cargo run -p example-guide --bin chapter-06 -- my.garden`.

## Export as CSV

A spreadsheet cannot open a `.garden` file, but it can open CSV: text with a line for each row and commas between the fields. **File > Export as CSV...** writes one. It needs the file dialogs and the drop target from the main `dovetail` crate:

<!-- sample: src/bin/chapter-06.rs#file-imports -->
```rust
use dovetail::{DropHandler, DropKind, DroppedFiles, FileDialog, FileFilter, show_file_dialog};
```

`garden_csv` turns the garden into the text. A name with a comma in it would split into two fields, so it goes in quotes:

<!-- sample: src/bin/chapter-06.rs#csv -->
```rust
/// The garden as CSV, which spreadsheets open: a header, then a row for
/// each plant. A name with a comma, a quote or a line break is put in
/// quotes, with its own quotes doubled.
fn garden_csv(garden: &Garden) -> String {
    let mut csv = String::from("Name,Kind,Spacing (cm),Comes back\n");
    for p in &garden.plants {
        let name = if p.name.contains([',', '"', '\n']) {
            format!("\"{}\"", p.name.replace('"', "\"\""))
        } else {
            p.name.clone()
        };
        let perennial = if p.perennial { "yes" } else { "no" };
        csv += &format!("{name},{},{},{perennial}\n", KINDS[p.kind], p.spacing);
    }
    csv
}
```

`export_csv` asks where to write it. This is not saving: the document keeps its own file, and stays unsaved if it was. So the command uses `FileDialog::save` and `show_file_dialog` itself, rather than the document's Save As:

<!-- sample: src/bin/chapter-06.rs#export -->
```rust
/// Asks where to export the garden as CSV, and writes it there. The status
/// bar says how it went.
fn export_csv(p: Parts) {
    let csv = p.doc.read(garden_csv);
    let dialog = FileDialog::save("Export as CSV")
        .name("garden.csv")
        .filter(FileFilter::new("CSV files", &["csv"]));
    let done = Callback::new(move |path: Option<PathBuf>| {
        // `None` when the user cancelled.
        let Some(path) = path else { return };
        let name = path
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        p.note.set(Some(match std::fs::write(&path, &csv) {
            Ok(()) => format!("Exported {name}"),
            Err(e) => format!("Could not export {name}: {e}"),
        }));
    });
    if show_file_dialog(dialog, done).is_err() {
        p.note
            .set(Some("There is no file dialog here.".to_string()));
    }
}
```

- **`FileDialog::save`** makes a save dialog with a title. `name` suggests a file name, and `filter` offers only CSV files. `FileDialog::open` makes an open dialog the same way, and `FileDialog::choose_folder` one that chooses a folder, for a command that writes several files.
- **`show_file_dialog`** shows it and returns at once. The callback runs later, with the file chosen, or `None` when the user cancelled. It fails with `NoDialog`, and never calls the callback, when there is no file dialog to show.
- **`note`** is a new signal in `Parts`, which the status bar shows, so the user sees that the file was written, or why not.

The command is defined with the others, and the File menu has it after Save As.

## Files dropped on the window

A `.garden` file dragged from the file manager and dropped on the window opens too. The window's body has a drop target:

<!-- sample: src/bin/chapter-06.rs#drop-files -->
```rust
// Gardens dropped from the file manager open, the first of them.
.on_drop(DropHandler::new(move |e| {
    let Some(files) = e.data.get::<DroppedFiles>() else {
        return false;
    };
    let garden = files
        .0
        .iter()
        .find(|f| f.extension().is_some_and(|x| x == "garden"))
        .cloned();
    if let (DropKind::Drop, Some(path)) = (e.kind, &garden) {
        doc.file().open_file(path.clone());
    }
    garden.is_some()
}))
```

`on_drop` takes a `DropHandler`, which is asked about each drag over the element:

- **`DropKind::Over`** while the drag moves over it. Return `true` if it would take the drop there. The system is told, so the file manager shows whether it can be dropped.
- **`DropKind::Drop`** when it is let go. Return `true` if it was taken.
- **`DropKind::Leave`** when it goes somewhere else.

Files from the system arrive as `DroppedFiles`, a list of paths, in `e.data`. A drag of rows from the table carries other data, so this handler returns `false` for it, and the table takes it as before. Garden Planner opens only the first garden, through `open_file`, which asks first about unsaved changes, as Open does.

## What you have

Gardens that are saved, opened, recovered, exported, and opened from the system or by a drop, with Undo and Redo and a question before unsaved changes are lost. A log, and a report after a crash. The program is [`chapter-06.rs`](../../examples/guide/src/bin/chapter-06.rs).

Next: [Windows](07-windows.md), where the panels become panels you can move, and settings get a window of their own.
