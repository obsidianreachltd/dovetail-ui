//! Garden Planner at the end of chapter 7, "Windows": the plants and the
//! details are dock panels, which can be moved, resized and floated, and
//! the theme and the commands' shortcuts are chosen in a modal settings
//! window. The panels' layout, the settings window's place, the theme and
//! the shortcuts are kept between runs.
//!
//! - `cargo run -p example-guide --bin chapter-07` opens it.
//! - `cargo run -p example-guide --bin chapter-07 -- --self-test` checks the
//!   panels and the settings window in real windows.

use std::sync::{Arc, LazyLock};

use std::path::{Path, PathBuf};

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
use dovetail::docking::{Axis, Dock, DockArea, DockLayout, Node, PanelInfo, TabStack};
// guide: end
use dovetail::Fit;
use dovetail::commands::{ContextMenu, MenuItem};
use dovetail::documents::{Document, DocumentFrame, DocumentKind, RecentFiles, Recovery};
use dovetail::image::{Icon, icons};
use dovetail::prelude::*;
use dovetail::theme::{Brightness, Theme, ThemeData, ThemeMode, theme};
use dovetail::{Edges, Element, ElementKind, Length, SavedWindows, Setting, SortOrder, Style};
use dovetail::{clipboard_text, set_clipboard_text};
use dovetail::{provide_context, use_context};
// guide: shortcut-imports
use dovetail::commands::{Shortcut, ShortcutConflict};
// guide: end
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

/// The theme the user chose, kept between runs. `App` provides it, and
/// the components inside it read it with `use_context`.
#[derive(Clone, Copy)]
struct ThemeChoice(Setting<ThemeMode>);

// guide: kept
/// The settings the user chose, kept in `settings.txt` in `dir`, such as
/// `theme = dark` or `shortcut.plant.add = Mod+Shift+G`. With no folder,
/// as in a test that gives none, they last only while it runs.
fn kept_settings(dir: Option<&Path>) -> dovetail::Settings {
    let kept = dovetail::Settings::new();
    if let Some(dir) = dir
        && let Err(e) = kept.keep_in_file(dir.join("settings.txt"))
    {
        eprintln!("garden: some settings could not be read: {e}");
    }
    kept
}
// guide: end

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
        }
    }
}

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
/// What the panels and commands share. It is `Copy`, so each closure and
/// panel can have its own.
#[derive(Clone, Copy, PartialEq)]
struct Parts {
    doc: Document<Garden>,
    name: Signal<String>,
    selection: Selection,
    sort: Signal<Option<Sort>>,
    commands: Commands,
    settings_open: Signal<bool>,
    /// A message for the status bar, such as where the garden was
    /// exported.
    note: Signal<Option<String>>,
}
// guide: end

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

/// Garden Planner's commands: the file commands, Undo and Redo from the
/// document, the plant commands, and Settings.
fn define_commands(p: Parts) -> Commands {
    let commands = p
        .doc
        .file()
        .add_commands(p.commands)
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
        .with_icon("plant.add", icons::plus())
        // guide: command
        .define("app.settings", "Settings...", Some("Mod+,"), move || {
            p.settings_open.set(true)
        });
    // guide: end
    // A toggle starts off, but the status bar starts shown.
    commands.set_on("view.status_bar", true);
    commands
}

// guide: remove-icon
/// The icon for Remove plant, a pot with a minus, from an SVG file beside
/// the program.
fn remove_icon() -> Icon {
    Icon::from_svg(include_str!("remove.svg")).expect("remove.svg is a valid icon")
}
// guide: end

// guide: panels
/// The plants panel: a field and button to add a plant, and the table.
#[component]
fn PlantsPanel(parts: Parts) -> View {
    let Parts {
        doc,
        name,
        selection,
        sort,
        commands,
        ..
    } = parts;
    padded(ui! {
        Column {
            Row {
                TextField {
                    value: name.get(),
                    label: "Plant name",
                    width: 200.0,
                    on_change: move |text| name.set(text),
                }
                CommandButton { commands: commands, id: "plant.add" }
            }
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
        }
    })
}

/// The details panel: the chosen plant's editor, or a hint.
#[component]
fn DetailsPanel(parts: Parts) -> View {
    let t = theme();
    let doc = parts.doc;
    let chosen = parts
        .chosen()
        .and_then(|id| doc.read(|g| g.plants.iter().find(|p| p.id == id).cloned()));
    padded(match chosen {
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
    })
}
// guide: end

/// `view` with the theme's space round it.
fn padded(view: View) -> View {
    let t = theme();
    Element::new(ElementKind::Column)
        .style(Style {
            width: Length::Fill,
            height: Length::Fill,
            padding: Edges::all(t.spacing.of(4.0)),
            ..Style::default()
        })
        .children([view])
        .into()
}

// guide: settings
/// The settings window's content: the theme, and the commands'
/// shortcuts. Each change is kept at once.
#[component]
fn Settings(commands: Commands, kept: dovetail::Settings, on_done: Callback<()>) -> View {
    let ThemeChoice(mode) = use_context().expect("App provides the theme choice");
    padded(ui! {
        Column {
            gap: 12.0,
            Select {
                options: MODES.iter().map(|(name, _)| name.to_string()).collect(),
                selected: MODES.iter().position(|(_, m)| *m == mode.get()),
                label: "Theme",
                width: 160.0,
                on_change: move |i: usize| mode.set(MODES[i].1),
            }
            ShortcutEditor { commands: commands, kept: kept }
            Button { text: "Done", kind: ButtonKind::Filled, on_click: move |_| on_done.call(()) }
        }
    })
}
// guide: end

// guide: shortcuts
/// Chooses a command and changes its shortcut.
#[component]
fn ShortcutEditor(commands: Commands, kept: dovetail::Settings) -> View {
    let chosen = use_state(|| 0usize);
    let typed = use_state(String::new);
    let problem = use_state(|| None::<String>);
    let list = commands.list();
    let command = list.get(chosen.get()).cloned();
    let id = command.as_ref().map_or(String::new(), |c| c.id.clone());
    let now = match command.and_then(|c| c.shortcut) {
        Some(shortcut) => shortcut.to_string(),
        None => "none".to_string(),
    };
    // Says which command has a shortcut, by the name the menus show.
    let taken = move |c: ShortcutConflict| {
        let name = commands
            .info(&c.held_by)
            .map_or(c.held_by.clone(), |i| i.name);
        format!("{} is already the shortcut for {name}", c.shortcut)
    };
    let set_id = id.clone();
    let set = move |_| {
        let shortcut = match Shortcut::parse(&typed.get()) {
            Ok(shortcut) => shortcut,
            Err(e) => return problem.set(Some(e.to_string())),
        };
        // Kept as text that every system reads, however it was typed.
        let keys = shortcut.portable();
        match commands.set_shortcut(&set_id, Some(shortcut)) {
            Ok(()) => {
                kept.set(&format!("shortcut.{set_id}"), keys);
                typed.set(String::new());
                problem.set(None);
            }
            // Another command has it.
            Err(conflict) => problem.set(Some(taken(conflict))),
        }
    };
    let reset = move |_| match commands.reset_shortcut(&id) {
        Ok(()) => {
            kept.remove(&format!("shortcut.{id}"));
            problem.set(None);
        }
        Err(conflict) => problem.set(Some(taken(conflict))),
    };
    ui! {
        Column {
            gap: 8.0,
            Select {
                options: list.iter().map(|c| c.name.clone()).collect(),
                selected: Some(chosen.get()),
                label: "Command",
                width: 220.0,
                on_change: move |i| {
                    chosen.set(i);
                    typed.set(String::new());
                    problem.set(None);
                },
            }
            Text { value: format!("Shortcut: {now}") }
            Row {
                gap: 8.0,
                TextField {
                    value: typed.get(),
                    label: "New shortcut",
                    placeholder: "Mod+Shift+G",
                    width: 140.0,
                    on_change: move |text: String| typed.set(text),
                }
                Button { text: "Set", on_click: set }
                Button { text: "Reset", on_click: reset }
            }
            Text { value: problem.get().unwrap_or_default() }
        }
    }
}
// guide: end

#[component]
fn Planner(settings: Option<PathBuf>, kept: dovetail::Settings) -> View {
    let doc = use_state(|| Document::new(kind())).get();
    let recent = use_state(|| {
        let file = settings.as_ref().map(|dir| dir.join("recent.txt"));
        RecentFiles::kept_in(file, 10)
    })
    .get();
    // guide: use-saved
    // The windows' places, which `MainWindow` keeps, or none in a test that
    // shows `App` on its own.
    let saved = use_context::<SavedWindows>().unwrap_or_default();
    // guide: end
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
    // guide: open
    let settings_open = use_state(|| false);
    // guide: end
    let parts = Parts {
        doc,
        name: use_state(String::new),
        selection: use_state(|| Selection::new(SelectionMode::Single)).get(),
        sort: use_state(|| None::<Sort>),
        commands: use_state(Commands::new).get(),
        settings_open,
        note: use_state(|| None),
    };
    let commands = use_state(move || define_commands(parts)).get();
    let parts = Parts { commands, ..parts };
    // guide: apply-shortcuts
    // The shortcuts the user gave commands in an earlier run, each kept as
    // `shortcut.` and the command's id.
    use_state(|| {
        for name in kept.names("shortcut.") {
            let id = name.trim_start_matches("shortcut.");
            if let Some(shortcut) = kept.get::<Shortcut>(&name) {
                let _ = commands.set_shortcut(id, Some(shortcut));
            }
        }
    });
    // guide: end

    // guide: dock
    let dock = use_state(|| {
        let dock = Dock::new(
            vec![
                PanelInfo::new("plants", "Plants"),
                PanelInfo::new("details", "Details"),
            ],
            DockLayout::new(Node::split(
                Axis::Horizontal,
                vec![
                    (0.45, Node::Tabs(TabStack::one("plants"))),
                    (0.55, Node::Tabs(TabStack::one("details"))),
                ],
            )),
            move |id| match id {
                "plants" => ui! { PlantsPanel { parts: parts } },
                _ => ui! { DetailsPanel { parts: parts } },
            },
        );
        if let Some(dir) = &settings
            && let Err(e) = dock.keep_in_file(dir.join("layout.txt"))
        {
            eprintln!("garden: the panels' layout could not be read: {e:?}");
        }
        dock
    })
    .get();
    // guide: end

    dovetail::on_open_files(move |files: Vec<PathBuf>| {
        let garden = files
            .into_iter()
            .find(|f| f.extension().is_some_and(|e| e == "garden"));
        if let Some(file) = garden {
            dovetail::info!("files", "opening {} from the system", file.display());
            doc.file().open_file(file);
        }
    });

    let menus = vec![
        Menu::new("File")
            .command("file.new")
            .command("file.open")
            .list(recent.menu(move |path| doc.file().open_file(path)))
            .separator()
            .command("file.save")
            .command("file.save_as")
            .command("file.export")
            .separator()
            .command("app.settings"),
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
            CommandButton { commands: commands, id: "app.settings" }
        }
    };
    // guide: area
    let area: View = Element::new(ElementKind::Box)
        .style(Style {
            grow: 1.0,
            width: Length::Fill,
            ..Style::default()
        })
        .children([ui! { DockArea { dock: dock } }])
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
    // guide: end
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
    // guide: window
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
                    { area }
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
            if settings_open.get() {
                Window {
                    title: "Settings",
                    name: "settings",
                    saved: saved.clone(),
                    size: (420.0, 300.0),
                    resizable: false,
                    modal: true,
                    on_close: move |()| settings_open.set(false),
                    Settings {
                        commands: commands,
                        kept: kept,
                        on_done: move |()| settings_open.set(false),
                    }
                }
            }
        }
    }
    // guide: end
}

/// The whole application: the planner, in the theme chosen in its
/// settings. Recent files, unsaved work and the windows' places are kept
/// in `settings`.
#[component]
fn App(#[prop(default)] settings: Option<PathBuf>) -> View {
    // guide: kept-read
    let kept = use_state(|| kept_settings(settings.as_deref())).get();
    let mode = kept.setting("theme", ThemeMode::System);
    // guide: end
    // Everything inside `App` can read the choice with `use_context`.
    provide_context(ThemeChoice(mode));
    ui! {
        Theme {
            data: ThemeData::from_seed(LEAF, Brightness::Light),
            dark: Some(ThemeData::from_seed(LEAF, Brightness::Dark)),
            mode: mode.get(),
            Planner { settings: settings, kept: kept }
        }
    }
}

// guide: main-window
/// Garden Planner's main window, at a size of its own, and where it was
/// last time.
#[component]
fn MainWindow(settings: Option<PathBuf>) -> View {
    // guide: end
    // guide: saved
    let saved = use_state(|| {
        let saved = SavedWindows::new();
        if let Some(dir) = &settings
            && let Err(e) = saved.keep_in_file(dir.join("windows.txt"))
        {
            eprintln!("garden: the saved windows could not be read: {e}");
        }
        saved
    })
    .get();
    // guide: end
    // guide: main-window
    // The settings window keeps its place in the same file.
    provide_context(saved.clone());
    let open = use_state(|| true);
    if !open.get() {
        return View::Empty;
    }
    ui! {
        Window {
            title: "Garden Planner",
            name: "main",
            saved: saved,
            size: (900.0, 600.0),
            min_size: (640.0, 420.0),
            on_close: move |()| open.set(false),
            App { settings: settings }
        }
    }
}
// guide: end

fn main() {
    if std::env::args().any(|a| a == "--self-test") {
        self_test::run();
        return;
    }
    dovetail::set_identity(dovetail::identity!());
    // One Garden Planner at a time: a garden opened while it runs opens in
    // the running copy, and this one ends.
    if dovetail::single_instance(None) == dovetail::Instance::HandedOver {
        return;
    }
    // Gardens it was started with, as the file manager starts it.
    dovetail::queue_open_files(dovetail::args().files);
    // guide: run
    let settings = dovetail::desktop::settings_dir("garden-planner");
    if let Err(error) = dovetail::run_windows(ui! { MainWindow { settings: settings } }) {
        eprintln!("{error}");
        std::process::exit(1);
    }
    // guide: end
}

mod self_test {
    use dovetail::Role;
    use dovetail::commands::Shortcut;
    use dovetail::prelude::*;
    use dovetail::{KeyCode, KeyEvent, Modifiers};
    use dovetail_testing::windows::{TestWindow, TestWindows};
    use dovetail_testing::{role, text};

    fn add(t: &mut TestWindows, w: TestWindow, name: &str) {
        t.click(w, role(Role::TextInput).label("Plant name"));
        t.type_text(w, name);
        t.click(w, role(Role::Button).label("Add plant"));
    }

    pub fn run() {
        let dir = std::env::temp_dir().join(format!("garden-guide-07-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder for the test");
        let mut t = TestWindows::new();
        let settings = Some(dir.clone());
        // The whole application, as `main` runs it.
        t.set_root(ui! { super::MainWindow { settings: settings } });
        let w = t.windows()[0];
        t.find(w, role(Role::Tab).label("Plants"));
        t.find(w, role(Role::Tab).label("Details"));
        println!("PASS  the plants and the details are dock panels");

        add(&mut t, w, "Tomato");
        t.click(w, role(Role::Cell).label("Tomato"));
        t.find(w, role(Role::TextInput).label("Name"));
        println!("PASS  choosing a plant in one panel shows it in the other");

        t.click(w, role(Role::Button).label("Settings..."));
        let s = t.window_titled("Settings");
        assert_eq!(t.blocked_by(w), Some(s), "the settings window is modal");
        t.click(s, role(Role::ComboBox).label("Theme"));
        t.click(s, role(Role::ListBoxOption).label("Dark"));
        t.find(s, role(Role::ComboBox).label("Theme"));
        t.click(s, role(Role::Button).label("Done"));
        t.wait_until("the settings window closes", |t| !t.is_open(s));
        t.wait_until("the main window is no longer blocked", |t| {
            t.blocked_by(w).is_none()
        });
        println!("PASS  Settings opens a modal window, and Done closes it");

        t.click(w, role(Role::Button).label("Settings..."));
        let s = t.window_titled("Settings");
        t.find(s, text("Dark"));
        t.click(s, role(Role::Button).label("Done"));
        t.wait_until("the settings window closes", |t| !t.is_open(s));
        let saved = std::fs::read_to_string(dir.join("windows.txt")).expect("saved windows");
        assert!(saved.contains("settings"), "{saved}");
        println!("PASS  the theme is kept, and the settings window's place is saved");

        t.click(w, role(Role::Button).label("Settings..."));
        let s = t.window_titled("Settings");
        t.click(s, role(Role::ComboBox).label("Command"));
        t.click(s, role(Role::ListBoxOption).label("Add plant"));
        t.click(s, role(Role::TextInput).label("New shortcut"));
        t.type_text(s, "Mod+S");
        t.click(s, role(Role::Button).label("Set"));
        let save = Shortcut::parse("Mod+S").expect("a shortcut");
        t.find(s, text(format!("{save} is already the shortcut for Save")));
        println!("PASS  a shortcut another command has is refused");

        t.click(s, role(Role::TextInput).label("New shortcut"));
        t.shortcut(s, 'a');
        t.type_text(s, "ctrl+shift+g");
        t.click(s, role(Role::Button).label("Set"));
        let new = Shortcut::parse("Mod+Shift+G").expect("a shortcut");
        t.find(s, text(format!("Shortcut: {new}")));
        t.click(s, role(Role::Button).label("Done"));
        t.wait_until("the settings window closes", |t| !t.is_open(s));
        let press = KeyEvent::new(
            KeyCode::Character("G".to_string()),
            Modifiers {
                shift: true,
                ..Modifiers::COMMAND
            },
        );
        t.press(w, press);
        t.find(w, role(Role::Cell).label("New plant"));
        let kept = std::fs::read_to_string(dir.join("settings.txt")).expect("kept settings");
        assert_eq!(
            kept,
            "dovetail-settings 1\nshortcut.plant.add = Mod+Shift+G\ntheme = dark\n"
        );
        println!("PASS  a new shortcut works at once, and is kept with the theme");

        t.request_close(w);
        t.click(w, role(Role::Button).label("Don't save"));
        t.wait_until("the main window closes", |t| !t.is_open(w));
        let saved = std::fs::read_to_string(dir.join("windows.txt")).expect("saved windows");
        assert!(saved.contains("main"), "{saved}");
        println!("PASS  the main window asks about unsaved changes, closes, and keeps its place");
        t.set_root(View::Empty);

        // The next run, on the same folder: the theme and the shortcut
        // come back.
        let settings = Some(dir.clone());
        t.set_root(ui! { super::MainWindow { settings: settings } });
        let w = t.windows()[0];
        t.click(w, role(Role::Button).label("Settings..."));
        let s = t.window_titled("Settings");
        t.find(s, text("Dark"));
        t.click(s, role(Role::ComboBox).label("Command"));
        t.click(s, role(Role::ListBoxOption).label("Add plant"));
        t.find(s, text(format!("Shortcut: {new}")));
        t.click(s, role(Role::Button).label("Done"));
        t.wait_until("the settings window closes", |t| !t.is_open(s));
        println!("PASS  the theme and the shortcut are kept between runs");
        t.set_root(View::Empty);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
