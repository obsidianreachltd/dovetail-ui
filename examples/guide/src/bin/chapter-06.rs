//! Garden Planner at the end of chapter 6, "Documents": gardens are saved
//! as `.garden` files and opened again, with a `*` in the title while there
//! are unsaved changes, a question before they are lost, recent files, and
//! recovery after a crash. A `.garden` file given on the command line, or
//! by the system, opens in the running copy.
//!
//! - `cargo run -p example-guide --bin chapter-06` opens it.
//! - `cargo run -p example-guide --bin chapter-06 -- --self-test` saves,
//!   edits, discards and opens a garden in a real window.

use std::sync::{Arc, LazyLock};

use std::path::PathBuf;

use dovetail::commands::{
    CommandButton, CommandScope, CommandSearch, Commands, Menu, MenuBar, Toolbar,
};
use dovetail::controls::{
    CheckBox, CrashReportDialog, Image, ImageSource, NumberField, Select, StatusBar, Tooltip,
};
use dovetail::data::{
    DataTable, RowState, RowsDropped, Selection, SelectionMode, Sort, TableColumn,
};
// guide: imports
use dovetail::documents::{Document, DocumentFrame, DocumentKind, RecentFiles, Recovery};
// guide: end
use dovetail::Fit;
use dovetail::commands::{ContextMenu, MenuItem};
use dovetail::image::{Icon, icons};
use dovetail::prelude::*;
use dovetail::theme::{Brightness, Theme, ThemeData, ThemeMode, theme};
use dovetail::{Edges, Element, ElementKind, Length, SortOrder, Style};
use dovetail::{clipboard_text, set_clipboard_text};
use dovetail::{provide_context, use_context};
// guide: file-imports
use dovetail::{DropHandler, DropKind, DroppedFiles, FileDialog, FileFilter, show_file_dialog};
// guide: end

/// The kinds of plant, in the order the menu shows them.
const KINDS: [&str; 4] = ["Vegetable", "Herb", "Fruit", "Flower"];

/// A plant in the garden.
#[derive(Clone, Debug, PartialEq)]
struct Plant {
    /// Never changes, so the table and its selection can follow the plant
    /// when the list is sorted.
    id: u64,
    name: String,
    /// An index into `KINDS`.
    kind: usize,
    /// How far apart to plant them, in centimetres.
    spacing: f32,
    /// Whether it comes back each year.
    perennial: bool,
}

// guide: garden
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
// guide: end

// guide: format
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
// guide: end

/// How many plants there are, in words.
fn count_text(count: usize) -> String {
    match count {
        0 => "No plants yet".to_string(),
        1 => "1 plant".to_string(),
        n => format!("{n} plants"),
    }
}

/// The theme modes, in the order the menu shows them.
const MODES: [(&str, ThemeMode); 3] = [
    ("System", ThemeMode::System),
    ("Light", ThemeMode::Light),
    ("Dark", ThemeMode::Dark),
];

/// A seedling, shown while no plant is chosen. The PNG is in the `assets`
/// folder, and `include_bytes!` builds it into the program. It is made
/// into an `Arc` once, so every `Image` that shows it shares one copy.
static SEEDLING: LazyLock<Arc<[u8]>> =
    LazyLock::new(|| Arc::from(&include_bytes!("../../assets/seedling.png")[..]));

/// Moves the plants whose ids are `keys` to where the row at `at` is, in
/// the order they are in now.
fn move_plants(plants: &mut Vec<Plant>, keys: &[ViewKey], at: usize) {
    let ids: Vec<u64> = keys.iter().filter_map(ViewKey::number).collect();
    // The first plant from `at` on that stays: the moved plants go before it.
    let before = plants[at.min(plants.len())..]
        .iter()
        .find(|p| !ids.contains(&p.id))
        .map(|p| p.id);
    let (moved, mut rest): (Vec<Plant>, Vec<Plant>) =
        plants.drain(..).partition(|p| ids.contains(&p.id));
    let at = before
        .and_then(|id| rest.iter().position(|p| p.id == id))
        .unwrap_or(rest.len());
    rest.splice(at..at, moved);
    *plants = rest;
}

/// A plant as text for the clipboard: its name, kind number, spacing and
/// whether it comes back each year, separated by tabs, so it also pastes
/// into a spreadsheet as a row.
fn plant_text(plant: &Plant) -> String {
    let perennial = if plant.perennial { "yes" } else { "no" };
    format!(
        "{}\t{}\t{}\t{perennial}",
        plant.name, plant.kind, plant.spacing
    )
}

/// A plant from the clipboard's text: a line from `plant_text`, or any
/// other text as the name of a new plant. `None` when there is no text.
fn plant_from_text(text: &str) -> Option<Plant> {
    let line = text.lines().next()?.trim();
    let fields: Vec<&str> = line.split('\t').collect();
    let mut plant = Plant {
        id: 0,
        name: fields[0].trim().to_string(),
        kind: 0,
        spacing: 30.0,
        perennial: false,
    };
    if let [_, kind, spacing, perennial] = fields[..] {
        plant.kind = kind.parse().ok().filter(|k| *k < KINDS.len()).unwrap_or(0);
        plant.spacing = spacing.parse().unwrap_or(30.0);
        plant.perennial = perennial == "yes";
    }
    (!plant.name.is_empty()).then_some(plant)
}

/// A spacing as the table shows it: in centimetres, or in inches when the
/// View menu says so.
fn spacing_text(cm: f32, inches: bool) -> String {
    if inches {
        format!("{:.1} in", cm / 2.54)
    } else {
        format!("{cm} cm")
    }
}

/// Garden Planner's own green, which its themes are made from.
const LEAF: Color = Color::hex(0x3a7d44);

/// The theme the user chose, as an index into `MODES`. `App` provides it,
/// and the components inside it read it with `use_context`.
#[derive(Clone, Copy)]
struct ThemeChoice(Signal<usize>);

/// A panel: a title above `children`, on the theme's panel colour.
fn panel(title: &str, width: Length, children: Vec<View>) -> View {
    let t = theme();
    let heading = ui! {
        Text { value: title, size: Some(t.text.title.size) }
    };
    Element::new(ElementKind::Column)
        .style(Style {
            width,
            height: Length::Fill,
            padding: Edges::all(t.spacing.of(4.0)),
            gap: t.spacing.of(2.0),
            background: t.colors.surface_container_low,
            radius: t.shapes.large.into(),
            ..Style::default()
        })
        .children(std::iter::once(heading).chain(children))
        .into()
}

/// Sorts `plants` as the table's header asks.
fn sort_plants(plants: &mut [Plant], sort: Sort) {
    plants.sort_by(|a, b| {
        let order = match sort.column {
            0 => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            1 => KINDS[a.kind].cmp(KINDS[b.kind]),
            _ => a.spacing.total_cmp(&b.spacing),
        };
        match sort.order {
            SortOrder::Ascending => order,
            SortOrder::Descending => order.reverse(),
        }
    });
}

// guide: table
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
    // guide: end
    let count = list.len();
    let (cells, keys, names) = (list.clone(), list.clone(), list);
    ui! {
        DataTable {
            columns: vec![
                TableColumn::new("Name", 120.0),
                TableColumn::new("Kind", 90.0),
                TableColumn::new("Spacing", 80.0).at_end(),
            ],
            count: count,
            cell: move |row: usize, column: usize, _: &RowState| {
                let plant = &cells[row];
                View::text(match column {
                    0 => plant.name.clone(),
                    1 => KINDS[plant.kind].to_string(),
                    _ => spacing_text(plant.spacing, inches),
                })
            },
            key: move |row: usize| ViewKey::from(keys[row].id),
            text: move |row: usize| names[row].name.clone(),
            selection: selection,
            sort: sort.get(),
            on_sort: move |by: Sort| sort.set(Some(by)),
            label: "Plants",
            // guide: drop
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
            // guide: end
        }
    }
}

// guide: editor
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
    // guide: end
    ui! {
        Column {
            gap: 12.0,
            TextField {
                value: plant.name,
                label: "Name",
                on_change: move |name: String| {
                    edit("Rename", Some(format!("name {id}")), &|p| p.name.clone_from(&name))
                },
            }
            Select {
                options: KINDS.iter().map(|k| k.to_string()).collect(),
                selected: Some(plant.kind),
                label: "Kind",
                on_change: move |kind| edit("Change kind", None, &|p| p.kind = kind),
            }
            Tooltip {
                text: "How far apart to plant them",
                NumberField {
                    value: plant.spacing,
                    min: 5.0,
                    max: 200.0,
                    step: 5.0,
                    label: "Spacing in centimetres",
                    on_change: move |spacing| {
                        edit("Change spacing", Some(format!("spacing {id}")), &|p| p.spacing = spacing)
                    },
                }
            }
            CheckBox {
                value: plant.perennial,
                label: "Comes back each year",
                on_change: move |on| edit("Change perennial", None, &|p| p.perennial = on),
            }
        }
    }
}

// guide: parts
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
// guide: end

// guide: csv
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
// guide: end

// guide: export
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
// guide: end

// guide: commands
/// Garden Planner's commands: the file commands, Undo and Redo from the
/// document, and the plant commands.
fn define_commands(p: Parts) -> Commands {
    let commands = p
        .doc
        .file()
        .add_commands(Commands::new())
        // guide: end
        .define("plant.add", "Add plant", Some("Mod+Shift+A"), move || {
            let typed = p.name.get().trim().to_string();
            let name = if typed.is_empty() {
                "New plant".to_string()
            } else {
                typed
            };
            let plant = Plant {
                id: 0,
                name: name.clone(),
                kind: 0,
                spacing: 30.0,
                perennial: false,
            };
            p.add(plant, &format!("Add {name}"));
            p.name.set(String::new());
        })
        .define(
            "plant.duplicate",
            "Duplicate plant",
            Some("Mod+D"),
            move || {
                let Some(id) = p.chosen() else { return };
                let Some(plant) = p
                    .doc
                    .read(|g| g.plants.iter().find(|x| x.id == id).cloned())
                else {
                    return;
                };
                let step = format!("Duplicate {}", plant.name);
                p.add(plant, &step);
            },
        )
        .enabled_when("plant.duplicate", move || p.chosen().is_some())
        // guide: commands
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
// guide: end

// guide: remove-icon
/// The icon for Remove plant, a pot with a minus, from an SVG file beside
/// the program.
fn remove_icon() -> Icon {
    Icon::from_svg(include_str!("remove.svg")).expect("remove.svg is a valid icon")
}
// guide: end

#[component]
fn Planner(settings: Option<PathBuf>) -> View {
    let ThemeChoice(mode) = use_context().expect("App provides the theme choice");
    // guide: state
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
    // guide: end
    let parts = Parts {
        doc,
        name: use_state(String::new),
        selection: use_state(|| Selection::new(SelectionMode::Single)).get(),
        note: use_state(|| None),
    };
    let commands = use_state(move || define_commands(parts)).get();
    let sort = use_state(|| None::<Sort>);
    let Parts {
        name, selection, ..
    } = parts;

    // guide: system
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
    // guide: end

    let t = theme();
    let list = panel(
        "Plants",
        Length::Fixed(340.0),
        vec![
            ui! {
                Row {
                    TextField {
                        value: name.get(),
                        label: "Plant name",
                        width: 200.0,
                        on_change: move |text| name.set(text),
                    }
                    CommandButton { commands: commands, id: "plant.add" }
                }
            },
            ui! {
                ContextMenu {
                    commands: commands,
                    items: vec![
                        MenuItem::Command("plant.copy".into()),
                        MenuItem::Command("plant.paste".into()),
                        MenuItem::Separator,
                        MenuItem::Command("plant.duplicate".into()),
                        MenuItem::Command("plant.remove".into()),
                    ],
                    label: "Plant menu",
                    PlantTable {
                        doc: doc,
                        selection: selection,
                        sort: sort,
                        inches: commands.chosen("units").as_deref() == Some("view.inches"),
                    }
                }
            },
        ],
    );

    let chosen = parts
        .chosen()
        .and_then(|id| doc.read(|g| g.plants.iter().find(|p| p.id == id).cloned()));
    let details = match chosen {
        Some(plant) => ui! { PlantEditor { plant: plant, doc: doc } },
        None => ui! {
            Column {
                gap: 8.0,
                Image {
                    source: ImageSource::Bytes(SEEDLING.clone()),
                    label: "",
                    fit: Fit::Contain,
                    width: Length::Fixed(64.0),
                    height: Length::Fixed(64.0),
                }
                Text {
                    value: "Choose a plant to see it here.",
                    color: Some(t.colors.on_surface_variant),
                }
            }
        },
    };

    let body: View = Element::new(ElementKind::Row)
        .style(Style {
            width: Length::Fill,
            grow: 1.0,
            padding: Edges::all(t.spacing.of(4.0)),
            gap: t.spacing.of(4.0),
            ..Style::default()
        })
        .children([list, panel("Details", Length::Fill, vec![details])])
        // guide: drop-files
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
        // guide: end
        .into();

    // guide: menus
    let menus = vec![
        Menu::new("File")
            .command("file.new")
            .command("file.open")
            .list(recent.menu(move |path| doc.file().open_file(path)))
            .separator()
            .command("file.save")
            .command("file.save_as")
            .command("file.export"),
        // guide: end
        Menu::new("Edit")
            .command("edit.undo")
            .command("edit.redo")
            .separator()
            .command("plant.duplicate")
            .command("plant.remove")
            .separator()
            .command("plant.copy")
            .command("plant.paste"),
        Menu::new("Plant").command("plant.add"),
        Menu::new("View")
            .command("view.status_bar")
            .separator()
            .command("view.cm")
            .command("view.inches"),
    ];
    let toolbar = ui! {
        Toolbar {
            CommandButton { commands: commands, id: "file.save" }
            CommandButton { commands: commands, id: "edit.undo" }
            CommandButton { commands: commands, id: "edit.redo" }
            CommandButton { commands: commands, id: "plant.remove" }
            Select {
                options: MODES.iter().map(|(name, _)| name.to_string()).collect(),
                selected: Some(mode.get()),
                label: "Theme",
                width: 120.0,
                on_change: move |i| mode.set(i),
            }
        }
    };
    // guide: crash-report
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
    // guide: end
    // guide: frame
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
    // guide: end
}

/// The whole application: the planner, in the theme chosen in its menu.
/// Recent files and unsaved work are kept in `settings`.
#[component]
fn App(#[prop(default)] settings: Option<PathBuf>) -> View {
    let mode = use_state(|| 0usize);
    // Everything inside `App` can read the choice with `use_context`.
    provide_context(ThemeChoice(mode));
    ui! {
        Theme {
            data: ThemeData::from_seed(LEAF, Brightness::Light),
            dark: Some(ThemeData::from_seed(LEAF, Brightness::Dark)),
            mode: MODES[mode.get()].1,
            Planner { settings: settings }
        }
    }
}

// guide: main
fn main() {
    // guide: end
    if std::env::args().any(|a| a == "--self-test") {
        self_test::run();
        return;
    }
    // guide: main
    dovetail::set_identity(dovetail::identity!());
    // One Garden Planner at a time: a garden opened while it runs opens in
    // the running copy, and this one ends.
    if dovetail::single_instance(None) == dovetail::Instance::HandedOver {
        return;
    }
    // Gardens it was started with, as the file manager starts it.
    dovetail::queue_open_files(dovetail::args().files);
    let settings = dovetail::desktop::settings_dir("garden-planner");
    if let Err(error) = dovetail::run("Garden Planner", ui! { App { settings: settings } }) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
// guide: end

mod self_test {
    use std::path::PathBuf;
    use std::rc::Rc;

    use dovetail::desktop::NamedKey;
    use dovetail::host::FileDialogs;
    use dovetail::prelude::*;
    use dovetail::{FileDialog, NoDialog, Role};
    use dovetail_testing::windows::{TestWindow, TestWindows};
    use dovetail_testing::{role, text};

    /// File dialogs that always choose the same file, or the same name
    /// with `.csv` for a dialog that offers CSV files.
    struct Choose(PathBuf);

    impl FileDialogs for Choose {
        fn show(
            &self,
            dialog: FileDialog,
            done: Callback<Option<PathBuf>>,
        ) -> Result<(), NoDialog> {
            let path = match dialog.default_extension() {
                Some("csv") => self.0.with_extension("csv"),
                _ => self.0.clone(),
            };
            done.call(Some(path));
            Ok(())
        }
    }

    fn add(t: &mut TestWindows, w: TestWindow, name: &str) {
        t.click(w, role(Role::TextInput).label("Plant name"));
        t.type_text(w, name);
        t.click(w, role(Role::Button).label("Add plant"));
    }

    pub fn run() {
        let dir = std::env::temp_dir().join(format!("garden-guide-06-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder for the test");
        let file = dir.join("vegetables.garden");

        let mut t = TestWindows::new();
        let settings = Some(dir.clone());
        let w = t.open(
            "Garden Planner",
            (900.0, 560.0),
            ui! { super::App { settings: settings } },
        );
        t.window_titled("Untitled - Garden Planner");
        // The test answers the file dialogs. The windows have their own,
        // so this comes after they open.
        dovetail::host::set_file_dialogs(Some(Rc::new(Choose(file.clone()))));
        add(&mut t, w, "Tomato");
        add(&mut t, w, "Basil");
        t.window_titled("Untitled* - Garden Planner");
        println!("PASS  the title shows unsaved changes");

        assert!(t.shortcut(w, 's'), "Mod+S saves");
        t.window_titled("vegetables.garden - Garden Planner");
        let saved = std::fs::read_to_string(&file).expect("the garden is saved");
        assert_eq!(
            saved,
            "dovetail-garden 1\nplant 1 0 30 0 Tomato\nplant 2 0 30 0 Basil\n"
        );
        println!("PASS  Save asks for a file and writes the garden to it");

        t.click(w, role(Role::MenuItem).label("File"));
        t.click(w, role(Role::MenuItem).label("Export as CSV..."));
        t.find(w, text("Exported vegetables.csv"));
        let csv = std::fs::read_to_string(dir.join("vegetables.csv")).expect("the CSV file");
        assert_eq!(
            csv,
            "Name,Kind,Spacing (cm),Comes back\nTomato,Vegetable,30,no\nBasil,Vegetable,30,no\n"
        );
        println!("PASS  Export as CSV writes the plants as a spreadsheet's rows");

        t.click(w, role(Role::Cell).label("Basil"));
        assert!(t.key(w, NamedKey::Delete));
        t.find(w, text("1 plant"));
        assert!(t.shortcut(w, 'n'), "Mod+N starts a new garden");
        t.click(w, role(Role::Button).label("Don't save"));
        t.find(w, text("No plants yet"));
        t.window_titled("Untitled - Garden Planner");
        println!("PASS  New asks first, and Don't save drops the changes");

        assert!(t.shortcut(w, 'o'), "Mod+O opens");
        t.find(w, text("2 plants"));
        t.find(w, role(Role::Cell).label("Basil"));
        t.window_titled("vegetables.garden - Garden Planner");
        let recent = std::fs::read_to_string(dir.join("recent.txt")).expect("recent files");
        assert!(recent.contains("vegetables.garden"), "{recent}");
        println!("PASS  Open reads the garden back, and it is a recent file");

        let herbs = dir.join("herbs.garden");
        std::fs::write(&herbs, "dovetail-garden 1\nplant 1 1 20 1 Mint\n")
            .expect("a second garden");
        t.drop_files(w, text("Choose a plant to see it here."), &[herbs]);
        t.window_titled("herbs.garden - Garden Planner");
        t.find(w, role(Role::Cell).label("Mint"));
        println!("PASS  a garden dropped on the window opens");
        t.close(w);
        dovetail::host::set_file_dialogs(None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
