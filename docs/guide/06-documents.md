# 6. Documents

In this chapter a garden becomes a *document*: it is saved as a `.garden` file and opened again. The window's title shows the file's name, with a `*` while there are unsaved changes. Garden Planner asks before unsaved changes are lost, and lists recent files in its File menu. It keeps unsaved work safe in case it stops, and opens a `.garden` file that the system gives it.

The parts come from `dovetail::documents`:

<!-- sample: src/bin/chapter-06.rs#imports -->
```rust
use dovetail::documents::{
    Document, DocumentFrame, DocumentKind, RecentFiles, Recovery, recent_files_menu,
};
```

## What a garden is

Everything that is saved goes in one type, here `Garden`: the plants, and the id the next plant gets. Everything else, such as which plant is chosen and how the table is sorted, stays in the window's own state, and is not saved.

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
use_state(|| {
    doc.file().use_recent(recent);
    if let Some(dir) = &settings {
        doc.file()
            .keep_recovery(Recovery::new(dir.join("recovery")));
    }
});
```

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
fn PlantTable(doc: Document<Garden>, selection: Selection, sort: Signal<Option<Sort>>) -> View {
    let mut list = doc.read(|garden| garden.plants.clone());
    if let Some(by) = sort.get() {
        sort_plants(&mut list, by);
    }
```

Sorting the document itself would mark it as changed, and put the sort in the undo history, when nothing in the garden has changed.

## The file commands

`doc.file().add_commands` defines New, Open, Save and Save As, with their usual shortcuts, and Undo and Redo for the document's history. The plant commands follow, as in chapter 5 but editing the document. Only one of them is shown here:

<!-- sample: src/bin/chapter-06.rs#commands -->
```rust
/// Garden Planner's commands: the file commands, Undo and Redo from the
/// document, and the plant commands.
fn define_commands(p: Parts) -> Commands {
    p.doc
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
        .list(recent_files_menu(recent, move |path| {
            doc.file().open_file(path)
        }))
        .separator()
        .command("file.save")
        .command("file.save_as"),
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
            }
            CommandSearch { commands: commands }
        }
    }
}
```

It:

- sets the window's title to the file's name and the application's, as in `vegetables.garden* - Garden Planner`;
- asks whether to save when the window is closed with unsaved changes;
- shows the document's questions, such as "Save changes?", and says when a file cannot be opened or saved.

## Recent files

`RecentFiles` keeps a list of the files opened and saved, and the system's own list hears of them too, so they appear in the taskbar's or Dock's menu and in the system's recent documents. `recent_files_menu` makes the menu items. `use_recent` tells the document to add to the list.

Keep the list in a file in the application's settings folder, so it lasts between runs. `dovetail::desktop::settings_dir(name)` gives the folder for each system. Garden Planner's `main` passes it to `App` as `settings`, so the self-test can give a folder of its own.

## Recovery after a crash

`keep_recovery` keeps a copy of unsaved work in a folder, a moment after each change. When the document is saved or closed properly, the copy goes. If the program stops before then, because of a crash or a power cut, the copy is still there. The next time it starts, `DocumentFrame` offers to recover it.

## Files from the system

When someone opens a `.garden` file from their file manager, the system starts Garden Planner with the file. If it is already running, a second copy starts. Three calls in `main` and `Planner` handle both cases:

<!-- sample: src/bin/chapter-06.rs#main -->
```rust
fn main() {
    dovetail::set_identity(dovetail::identity!());
    // One Garden Planner at a time: a garden opened while it runs opens in
    // the running copy, and this one ends.
    if !dovetail::single_instance(None) {
        return;
    }
    // Gardens it was started with, as the file manager starts it.
    dovetail::open_files(dovetail::args().files);
    let settings = dovetail::desktop::settings_dir("garden-planner");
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
        doc.file().open_file(file);
    }
});
```

- **`single_instance`** checks whether a copy is already running. If one is, it hands this copy's files to it and returns `false`, and this copy ends.
- **`open_files`** passes on the files this copy was started with.
- **`on_open_files`** receives files, from this copy's command line, from a second copy, or from macOS's Finder, which sends files to the running application rather than starting a new one.

The system only knows to open `.garden` files with Garden Planner once it is installed, which [chapter 11](11-packaging.md) covers. Until then, try it from a terminal: `cargo run -p example-guide --bin chapter-06 -- my.garden`.

## What you have

Gardens that are saved, opened, recovered and opened from the system, with Undo and Redo and a question before unsaved changes are lost. The program is [`chapter-06.rs`](../../examples/guide/src/bin/chapter-06.rs).

Next: [Windows](07-windows.md), where the panels become panels you can move, and settings get a window of their own.
