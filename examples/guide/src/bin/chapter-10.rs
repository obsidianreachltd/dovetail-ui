//! Garden Planner at the end of chapter 10, "Testing": the same program as
//! chapter 9, with tests at the end of the file that run without a window.
//!
//! - `cargo test -p example-guide --bin chapter-10` runs the tests.
//! - `cargo run -p example-guide --bin chapter-10 -- --self-test` checks it
//!   in a real window, as in chapter 9.

use std::sync::{Arc, LazyLock};

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use dovetail::Fit;
use dovetail::commands::{
    CommandButton, CommandScope, CommandSearch, Commands, Menu, MenuBar, Toolbar,
};
use dovetail::commands::{ContextMenu, MenuItem};
use dovetail::commands::{Shortcut, ShortcutConflict};
use dovetail::controls::{
    Camera, CheckBox, Dialog, DialogButton, Image, ImageSource, NumberField, Select, StatusBar,
    Tooltip,
};
use dovetail::data::{
    DataTable, RowState, RowsDropped, Selection, SelectionMode, Sort, TableColumn,
};
use dovetail::docking::{Axis, Dock, DockArea, DockLayout, Node, PanelInfo, TabStack};
use dovetail::documents::{
    Document, DocumentFrame, DocumentKind, RecentFiles, Recovery, TaskProgress,
};
use dovetail::image::{Icon, icons};
use dovetail::locale::{Locale, Localised, NumberFormat, tr};
use dovetail::prelude::*;
use dovetail::render::wgpu::util::DeviceExt;
use dovetail::render::{CanvasFrame, CanvasPainter, GpuGeneration, wgpu};
use dovetail::theme::{Brightness, Theme, ThemeData, ThemeMode, theme};
use dovetail::{Cancelled, Progress, Task, TaskEnd, spawn_task};
use dovetail::{
    CursorIcon, Edges, Element, ElementKind, KeyCode, KeyHandler, Length, NamedKey, PointerHandler,
    PointerKind, Role, SavedWindows, SortOrder, Style, WheelEvent,
};
use dovetail::{clipboard_text, set_clipboard_text};
use dovetail::{provide_context, use_context};
// guide: file-imports
use dovetail::{DropHandler, DropKind, DroppedFiles, FileDialog, FileFilter, show_file_dialog};
// guide: end

// Garden Planner's words, from the files in `messages`.
dovetail::locale::messages!();

/// How many kinds of plant there are.
const KINDS: usize = 4;

/// The names of the kinds of plant, in the order the menu shows them, in
/// the language of the component that is building.
fn kinds() -> [String; KINDS] {
    [tr!("vegetable"), tr!("herb"), tr!("fruit"), tr!("flower")]
}

/// A plant in the garden.
#[derive(Clone, Debug, PartialEq)]
struct Plant {
    /// Never changes, so the table and its selection can follow the plant
    /// when the list is sorted.
    id: u64,
    name: String,
    /// An index into `kinds()`.
    kind: usize,
    /// How far apart to plant them, in centimetres.
    spacing: f32,
    /// Whether it comes back each year.
    perennial: bool,
    /// Where it is in the bed, across and down from its top-left corner,
    /// in centimetres.
    x: f32,
    y: f32,
}
/// The bed's width and depth, in centimetres.
const BED: (f32, f32) = (600.0, 400.0);

/// A free place for the `n`th plant: across the bed in rows.
fn place_for(n: usize) -> (f32, f32) {
    let across = 6;
    let (column, row) = (n % across, (n / across) % 4);
    (50.0 + 100.0 * column as f32, 50.0 + 100.0 * row as f32)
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
/// The first line of every `.garden` file. Version 2 adds each plant's
/// place; version 1 files still open, with the plants placed in rows.
const HEADER: &str = "dovetail-garden 2";
const HEADER_1: &str = "dovetail-garden 1";

impl Garden {
    /// The file's text: the header, then a line for each plant, as
    /// `plant ID KIND SPACING PERENNIAL X Y NAME`.
    fn to_text(&self) -> String {
        let mut text = format!("{HEADER}\n");
        for p in &self.plants {
            let perennial = u8::from(p.perennial);
            text += &format!(
                "plant {} {} {} {perennial} {} {} {}\n",
                p.id, p.kind, p.spacing, p.x, p.y, p.name
            );
        }
        text
    }

    /// Reads a file's text, of either version, or says what is wrong.
    fn from_text(text: &str) -> Result<Garden, String> {
        let mut lines = text.lines();
        let version = match lines.next() {
            Some(HEADER) => 2,
            Some(HEADER_1) => 1,
            _ => return Err(tr!("not-a-garden")),
        };
        let mut garden = Garden::new();
        for (n, line) in lines.enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let bad = || tr!("not-a-plant", line = n + 2);
            let count = if version == 1 { 6 } else { 8 };
            let words: Vec<&str> = line.splitn(count, ' ').collect();
            let (id, kind, spacing, perennial, place, name) = match words[..] {
                [_, id, kind, spacing, perennial, name] if version == 1 => {
                    let place = place_for(garden.plants.len());
                    (id, kind, spacing, perennial, place, name)
                }
                [_, id, kind, spacing, perennial, x, y, name] => {
                    let x = x.parse().map_err(|_| bad())?;
                    let y = y.parse().map_err(|_| bad())?;
                    (id, kind, spacing, perennial, (x, y), name)
                }
                _ => return Err(bad()),
            };
            let plant = Plant {
                id: id.parse().map_err(|_| bad())?,
                kind: kind.parse().ok().filter(|k| *k < KINDS).ok_or_else(bad)?,
                spacing: spacing.parse().map_err(|_| bad())?,
                perennial: perennial == "1",
                name: name.to_string(),
                x: place.0,
                y: place.1,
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
        tr!("garden"),
        &["garden"],
        Garden::new,
        |garden: &Garden| garden.to_text().into_bytes(),
        |bytes| {
            let text = std::str::from_utf8(bytes).map_err(|_| tr!("not-text"))?;
            Garden::from_text(text)
        },
    )
}

/// How many plants there are, in words: "No plants yet", "1 plant" or
/// "2 plants" in English.
fn count_text(count: usize) -> String {
    tr!("plant-count", count = count)
}

/// The theme modes, in the order the menu shows them.
const MODES: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];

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
        x: -1.0,
        y: -1.0,
    };
    if let [_, kind, spacing, perennial] = fields[..] {
        plant.kind = kind.parse().ok().filter(|k| *k < KINDS).unwrap_or(0);
        plant.spacing = spacing.parse().unwrap_or(30.0);
        plant.perennial = perennial == "yes";
    }
    (!plant.name.is_empty()).then_some(plant)
}

/// Garden Planner's own green, which its themes are made from.
const LEAF: Color = Color::hex(0x3a7d44);

/// The theme the user chose, as an index into `MODES`. `App` provides it,
/// and the components inside it read it with `use_context`.
#[derive(Clone, Copy)]
struct ThemeChoice(Signal<usize>);

// guide: plan-colours
/// The plan's own colours, which Garden Planner adds to each theme: one
/// for each kind of plant, in the order the Kind menu shows them, and the
/// bed's soil.
#[derive(Clone, Debug, PartialEq)]
struct PlanColours {
    kinds: [Color; 4],
    soil: Color,
}

impl PlanColours {
    /// Colours that stand out on the light theme's background.
    const LIGHT: PlanColours = PlanColours {
        kinds: [
            Color::hex(0x2e7d32),
            Color::hex(0x00796b),
            Color::hex(0xc62828),
            Color::hex(0x8e24aa),
        ],
        soil: Color::hex(0xd7ccc8),
    };

    /// Colours that stand out on the dark theme's background.
    const DARK: PlanColours = PlanColours {
        kinds: [
            Color::hex(0x81c784),
            Color::hex(0x4db6ac),
            Color::hex(0xef9a9a),
            Color::hex(0xce93d8),
        ],
        soil: Color::hex(0x4e342e),
    };
}

/// Garden Planner's theme for `brightness`: made from its green, with the
/// plan's colours added.
fn garden_theme(brightness: Brightness) -> ThemeData {
    let plan = if brightness == Brightness::Dark {
        PlanColours::DARK
    } else {
        PlanColours::LIGHT
    };
    ThemeData::from_seed(LEAF, brightness).with_extension(plan)
}
// guide: end

/// What the settings window keeps between runs: the theme, and the
/// shortcuts the user gave commands.
#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    /// The settings folder, or `None` to keep nothing, as in a test.
    dir: Option<PathBuf>,
    /// An index into `MODES`.
    theme: usize,
    /// Command ids, each with its shortcut as `Shortcut::portable` writes
    /// it, which every system reads back.
    shortcuts: Vec<(String, String)>,
}

impl Kept {
    /// Reads `settings.txt` in `dir`: a line for each setting, such as
    /// `theme 2` or `shortcut plant.add Mod+Shift+G`. A line it does not
    /// know is skipped, so a later version can add its own.
    fn read(dir: Option<PathBuf>) -> Kept {
        let text = dir
            .as_ref()
            .and_then(|d| std::fs::read_to_string(d.join("settings.txt")).ok())
            .unwrap_or_default();
        let mut kept = Kept {
            dir,
            ..Kept::default()
        };
        for line in text.lines() {
            match line.split_once(' ') {
                Some(("theme", n)) => kept.theme = n.parse().unwrap_or(0).min(MODES.len() - 1),
                Some(("shortcut", rest)) => {
                    if let Some((id, keys)) = rest.split_once(' ') {
                        kept.shortcuts.push((id.to_string(), keys.to_string()));
                    }
                }
                _ => {}
            }
        }
        kept
    }

    /// Writes `settings.txt` again, whole.
    fn write(&self) {
        let Some(dir) = &self.dir else { return };
        let mut text = format!("theme {}\n", self.theme);
        for (id, keys) in &self.shortcuts {
            text += &format!("shortcut {id} {keys}\n");
        }
        if let Err(e) = std::fs::write(dir.join("settings.txt"), text) {
            eprintln!("garden: the settings could not be saved: {e}");
        }
    }
}

/// Sorts `plants` as the table's header asks.
fn sort_plants(plants: &mut [Plant], sort: Sort) {
    let kinds = kinds();
    plants.sort_by(|a, b| {
        let order = match sort.column {
            0 => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            1 => kinds[a.kind].cmp(&kinds[b.kind]),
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
    let kinds = kinds();
    // Numbers in the user's way: "12.5" in English, "12,5" in German.
    let numbers = NumberFormat::current();
    ui! {
            DataTable {
                columns: vec![
                    TableColumn::new(tr!("name"), 120.0),
                    TableColumn::new(tr!("kind"), 90.0),
                    TableColumn::new(tr!("spacing"), 80.0).at_end(),
                ],
                count: count,
                cell: move |row: usize, column: usize, _: &RowState| {
                    let plant = &cells[row];
                    View::text(match column {
                        0 => plant.name.clone(),
                        1 => kinds[plant.kind].clone(),
                        _ if inches => tr!(
        "spacing-in",
        spacing = numbers.decimal((plant.spacing / 2.54).into(), 1)
    ),
                        // At most one figure after the decimal mark.
                        _ => tr!("spacing-cm", spacing = numbers.decimal(plant.spacing.into(), 1)),
                    })
                },
                key: move |row: usize| ViewKey::from(keys[row].id),
                text: move |row: usize| names[row].name.clone(),
                selection: selection,
                sort: sort.get(),
                on_sort: move |by: Sort| sort.set(Some(by)),
                label: tr!("plants"),
                draggable: true,
                // Moves them in the order shown, and keeps that order.
                on_drop: Some(Callback::new(move |dropped: RowsDropped| {
                    let by = sort.get();
                    doc.edit(&tr!("step-reorder"), |garden| {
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
                label: tr!("name"),
                on_change: move |name: String| {
                    edit(&tr!("step-rename"), Some(format!("name {id}")), &|p| p.name.clone_from(&name))
                },
            }
            Select {
                options: kinds().to_vec(),
                selected: Some(plant.kind),
                label: tr!("kind"),
                on_change: move |kind| edit(&tr!("step-kind"), None, &|p| p.kind = kind),
            }
            Tooltip {
                text: tr!("spacing-tip"),
                NumberField {
                    value: plant.spacing,
                    min: 5.0,
                    max: 200.0,
                    step: 5.0,
                    label: tr!("spacing-label"),
                    on_change: move |spacing| {
                        edit(&tr!("step-spacing"), Some(format!("spacing {id}")), &|p| p.spacing = spacing)
                    },
                }
            }
            CheckBox {
                value: plant.perennial,
                label: tr!("perennial"),
                on_change: move |on| edit(&tr!("step-perennial"), None, &|p| p.perennial = on),
            }
            Row {
                NumberField {
                    value: plant.x,
                    min: 0.0,
                    max: BED.0,
                    step: 10.0,
                    width: 100.0,
                    label: tr!("across"),
                    on_change: move |x| edit(&tr!("step-move"), Some(format!("x {id}")), &|p| p.x = x),
                }
                NumberField {
                    value: plant.y,
                    min: 0.0,
                    max: BED.1,
                    step: 10.0,
                    width: 100.0,
                    label: tr!("down"),
                    on_change: move |y| edit(&tr!("step-move"), Some(format!("y {id}")), &|p| p.y = y),
                }
            }
        }
    }
}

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
    check: Signal<Check>,
    /// A message for the status bar, such as where the garden was
    /// exported.
    note: Signal<Option<String>>,
}

/// The spacing check: not running, running, or showing what it found.
#[derive(Clone, Debug, Default, PartialEq)]
enum Check {
    #[default]
    Idle,
    /// Its task, how far it has got, and whether its progress shows yet.
    Running {
        task: Task,
        progress: Option<Progress>,
        shown: bool,
    },
    /// The pairs of plants it found too close.
    Found(Vec<(String, String)>),
    /// It stopped with an error.
    Failed,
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
        // A plant with no place yet goes in the next free one.
        if plant.x < 0.0 {
            (plant.x, plant.y) = self.doc.read(|garden| place_for(garden.plants.len()));
        }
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
    let kinds = kinds();
    let mut csv = format!("{}\n", tr!("csv-header"));
    for p in &garden.plants {
        let name = if p.name.contains([',', '"', '\n']) {
            format!("\"{}\"", p.name.replace('"', "\"\""))
        } else {
            p.name.clone()
        };
        let perennial = if p.perennial { tr!("yes") } else { tr!("no") };
        csv += &format!("{name},{},{},{perennial}\n", kinds[p.kind], p.spacing);
    }
    csv
}
// guide: end

// guide: export
/// Asks where to export the garden as CSV, and writes it there. The status
/// bar says how it went.
fn export_csv(p: Parts) {
    let csv = p.doc.read(garden_csv);
    let dialog = FileDialog::save(tr!("export-csv-title"))
        .name("garden.csv")
        .filter(FileFilter::new(tr!("csv-files"), &["csv"]));
    let done = Callback::new(move |path: Option<PathBuf>| {
        // `None` when the user cancelled.
        let Some(path) = path else { return };
        let name = path
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        p.note.set(Some(match std::fs::write(&path, &csv) {
            Ok(()) => tr!("exported", name = name),
            Err(e) => tr!("export-failed", name = name, error = e.to_string()),
        }));
    });
    if show_file_dialog(dialog, done).is_err() {
        p.note.set(Some(tr!("no-file-dialog")));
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
        .define(
            "plant.add",
            tr!("add-plant"),
            Some("Mod+Shift+A"),
            move || {
                let typed = p.name.get().trim().to_string();
                let name = if typed.is_empty() {
                    tr!("new-plant")
                } else {
                    typed
                };
                let plant = Plant {
                    id: 0,
                    name: name.clone(),
                    kind: 0,
                    spacing: 30.0,
                    perennial: false,
                    x: -1.0,
                    y: -1.0,
                };
                p.add(plant, &tr!("step-add", name = &name));
                p.name.set(String::new());
            },
        )
        .define(
            "plant.duplicate",
            tr!("duplicate-plant"),
            Some("Mod+D"),
            move || {
                let Some(id) = p.chosen() else { return };
                let Some(plant) = p
                    .doc
                    .read(|g| g.plants.iter().find(|x| x.id == id).cloned())
                else {
                    return;
                };
                let step = tr!("step-duplicate", name = &plant.name);
                // The copy goes just beside the plant.
                let plant = Plant {
                    x: (plant.x + 20.0).min(BED.0),
                    y: (plant.y + 20.0).min(BED.1),
                    ..plant
                };
                p.add(plant, &step);
            },
        )
        .enabled_when("plant.duplicate", move || p.chosen().is_some())
        .define(
            "plant.remove",
            tr!("remove-plant"),
            Some("Delete"),
            move || {
                let Some(id) = p.chosen() else { return };
                p.doc.edit(&tr!("step-remove"), |garden| {
                    garden.plants.retain(|x| x.id != id)
                });
                p.selection.clear();
            },
        )
        .enabled_when("plant.remove", move || p.chosen().is_some())
        .define("plant.copy", tr!("copy-plant"), Some("Mod+C"), move || {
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
        .define(
            "plant.paste",
            tr!("paste-plant"),
            Some("Mod+V"),
            move || {
                if let Some(plant) = clipboard_text().and_then(|text| plant_from_text(&text)) {
                    p.add(plant, &tr!("step-paste"));
                }
            },
        )
        .define("file.export", tr!("export-csv"), None, move || {
            export_csv(p)
        })
        .define_toggle("view.status_bar", tr!("status-bar"), None, |_| {})
        .define_choice("view.cm", "units", tr!("centimetres"), None, || {})
        .define_choice("view.inches", "units", tr!("inches"), None, || {})
        .with_icon("edit.undo", icons::undo())
        .with_icon("edit.redo", icons::redo())
        .with_icon("plant.remove", remove_icon())
        .with_icon("plant.add", icons::plus())
        .define("app.settings", tr!("settings"), Some("Mod+,"), move || {
            p.settings_open.set(true)
        })
        .define("plant.check", tr!("check-spacing"), None, move || {
            check_spacing(p)
        })
        .enabled_when("plant.check", move || {
            !matches!(p.check.get(), Check::Running { .. })
        });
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

/// Checks, on another thread, that no two plants are closer than their
/// spacing, then shows what it found.
fn check_spacing(p: Parts) {
    let plants = p.doc.read(|garden| garden.plants.clone());
    let task = spawn_task(
        move |cx| {
            let mut crowded = Vec::new();
            for (i, a) in plants.iter().enumerate() {
                // Stops here once Cancel is pressed.
                cx.check()?;
                cx.progress(i as f32 / plants.len() as f32, a.name.clone());
                for b in &plants[i + 1..] {
                    let apart = (a.x - b.x).hypot(a.y - b.y);
                    if apart < (a.spacing + b.spacing) / 2.0 {
                        crowded.push((a.name.clone(), b.name.clone()));
                    }
                }
            }
            Ok::<_, Cancelled>(crowded)
        },
        Some(Callback::new(move |now: Progress| {
            p.check.update(|check| {
                if let Check::Running { progress, .. } = check {
                    *progress = Some(now);
                }
            })
        })),
        Callback::new(move |end: TaskEnd<Vec<(String, String)>, Cancelled>| {
            p.check.set(match end {
                TaskEnd::Done(crowded) => Check::Found(crowded),
                TaskEnd::Cancelled => Check::Idle,
                TaskEnd::Failed(_) | TaskEnd::Panicked(_) => Check::Failed,
            })
        }),
    );
    p.check.set(Check::Running {
        task,
        progress: None,
        shown: false,
    });
    // The progress shows only once the check has run for a moment, so a
    // quick one does not flash a box.
    Task::after(
        Duration::from_millis(300),
        Callback::new(move |()| {
            p.check.update(|check| {
                if let Check::Running { shown, .. } = check {
                    *shown = true;
                }
            })
        }),
    );
}

/// The check's progress while it runs, then what it found.
fn check_view(p: Parts) -> View {
    match p.check.get() {
        Check::Running {
            task,
            progress,
            shown: true,
        } => ui! {
            TaskProgress {
                title: tr!("checking-spacing"),
                progress: progress,
                on_cancel: move |()| task.cancel(),
            }
        },
        Check::Found(crowded) if crowded.is_empty() => answer(p, tr!("spacing-fine")),
        Check::Found(crowded) => {
            let pairs: Vec<String> = crowded
                .iter()
                .map(|(a, b)| tr!("spacing-pair", first = a, second = b))
                .collect();
            answer(p, tr!("spacing-crowded", pairs = pairs.join(", ")))
        }
        Check::Failed => answer(p, tr!("spacing-failed")),
        _ => View::Empty,
    }
}

/// A box that says what the check found, until OK is pressed.
fn answer(p: Parts, found: String) -> View {
    ui! {
        Dialog {
            title: tr!("spacing-title"),
            message: found,
            buttons: vec![DialogButton::new(tr!("ok"), move || p.check.set(Check::Idle))],
            on_cancel: move |()| p.check.set(Check::Idle),
        }
    }
}
// guide: end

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
                    label: tr!("plant-name"),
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
                label: tr!("plant-menu"),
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
                    value: tr!("choose-hint"),
                    color: Some(t.colors.on_surface_variant),
                }
            }
        },
    })
}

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

/// The settings window's content: the theme, and the commands'
/// shortcuts. Each change is kept at once.
#[component]
fn Settings(commands: Commands, kept: Signal<Kept>, on_done: Callback<()>) -> View {
    let ThemeChoice(mode) = use_context().expect("App provides the theme choice");
    padded(ui! {
        Column {
            gap: 12.0,
            Select {
                options: vec![tr!("theme-system"), tr!("theme-light"), tr!("theme-dark")],
                selected: Some(mode.get()),
                label: tr!("theme"),
                width: 160.0,
                on_change: move |i| {
                    mode.set(i);
                    kept.update(|k| {
                        k.theme = i;
                        k.write();
                    });
                },
            }
            ShortcutEditor { commands: commands, kept: kept }
            Button { text: tr!("done"), kind: ButtonKind::Filled, on_click: move |_| on_done.call(()) }
        }
    })
}

/// Chooses a command and changes its shortcut.
#[component]
fn ShortcutEditor(commands: Commands, kept: Signal<Kept>) -> View {
    let chosen = use_state(|| 0usize);
    let typed = use_state(String::new);
    let problem = use_state(|| None::<String>);
    let list = commands.list();
    let command = list.get(chosen.get()).cloned();
    let id = command.as_ref().map_or(String::new(), |c| c.id.clone());
    let now = match command.and_then(|c| c.shortcut) {
        Some(shortcut) => shortcut.to_string(),
        None => tr!("shortcut-none").to_string(),
    };
    // Says which command has a shortcut, by the name the menus show.
    let taken = move |c: ShortcutConflict| {
        let name = commands
            .info(&c.held_by)
            .map_or(c.held_by.clone(), |i| i.name);
        tr!(
            "shortcut-taken",
            keys = c.shortcut.to_string(),
            command = name
        )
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
                kept.update(|k| {
                    k.shortcuts.retain(|(i, _)| *i != set_id);
                    k.shortcuts.push((set_id.clone(), keys));
                    k.write();
                });
                typed.set(String::new());
                problem.set(None);
            }
            // Another command has it.
            Err(conflict) => problem.set(Some(taken(conflict))),
        }
    };
    let reset = move |_| match commands.reset_shortcut(&id) {
        Ok(()) => {
            kept.update(|k| {
                k.shortcuts.retain(|(i, _)| *i != id);
                k.write();
            });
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
                label: tr!("command"),
                width: 220.0,
                on_change: move |i| {
                    chosen.set(i);
                    typed.set(String::new());
                    problem.set(None);
                },
            }
            Text { value: tr!("shortcut-now", keys = now) }
            Row {
                gap: 8.0,
                TextField {
                    value: typed.get(),
                    label: tr!("new-shortcut"),
                    placeholder: "Mod+Shift+G",
                    width: 140.0,
                    on_change: move |text: String| typed.set(text),
                }
                Button { text: tr!("set-shortcut"), on_click: set }
                Button { text: tr!("reset-shortcut"), on_click: reset }
            }
            Text { value: problem.get().unwrap_or_default() }
        }
    }
}
/// One shape for the GPU: where it is, what it is and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    /// A circle round `centre`.
    Circle {
        centre: (f32, f32),
        radius: f32,
        colour: Color,
    },
    /// A box from `(x0, y0)` to `(x1, y1)`.
    Box {
        rect: (f32, f32, f32, f32),
        colour: Color,
    },
}

impl Shape {
    /// The shape's twelve floats, as the shader reads them.
    fn floats(self) -> [f32; 12] {
        let (place, kind, c) = match self {
            Shape::Circle {
                centre,
                radius,
                colour,
            } => ([centre.0, centre.1, radius, 0.0], 0.0, colour),
            Shape::Box {
                rect: (x0, y0, x1, y1),
                colour,
            } => {
                let place = [
                    (x0 + x1) / 2.0,
                    (y0 + y1) / 2.0,
                    (x1 - x0) / 2.0,
                    (y1 - y0) / 2.0,
                ];
                (place, 1.0, colour)
            }
        };
        let [r, g, b] = [c.r, c.g, c.b].map(linear);
        let [x, y, w, h] = place;
        [x, y, w, h, kind, 0.0, 0.0, 0.0, r, g, b, c.a]
    }
}

/// An sRGB value as linear light, which the canvas's texture takes.
fn linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Draws the plan. A new painter is made whenever the plan changes, and
/// the canvas is painted again.
struct PlanPainter {
    /// The pipeline, kept between painters.
    pipeline: Rc<RefCell<Option<Pipeline>>>,
    shapes: Vec<Shape>,
    camera: Camera,
}

/// What the GPU keeps between frames.
struct Pipeline {
    /// The GPU device's generation and the texture's format it was made
    /// for. When either changes, it is made again.
    made_for: (GpuGeneration, wgpu::TextureFormat),
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl CanvasPainter for PlanPainter {
    fn paint(&self, frame: &mut CanvasFrame<'_>) {
        let mut kept = self.pipeline.borrow_mut();
        // A lost GPU device is replaced with a new generation, and
        // everything made with the old one must be made again.
        if kept
            .as_ref()
            .is_none_or(|p| p.made_for != (frame.generation, frame.format))
        {
            *kept = Some(make_pipeline(frame));
        }
        let Some(gpu) = kept.as_ref() else { return };
        if self.shapes.is_empty() {
            return;
        }
        let floats: Vec<f32> = self.shapes.iter().flat_map(|s| s.floats()).collect();
        let shapes = frame
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("plan shapes"),
                contents: &bytes(&floats),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let [_, _, w, h] = frame.viewport;
        let c = self.camera;
        let view = [c.origin.x, c.origin.y, c.zoom, frame.scale, w, h, 0.0, 0.0];
        let uniform = frame
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("plan view"),
                contents: &bytes(&view),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let group = frame.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("plan view"),
            layout: &gpu.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let mut pass = frame.begin("plan");
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.set_vertex_buffer(0, shapes.slice(..));
        pass.draw(0..6, 0..self.shapes.len() as u32);
    }
}

/// Floats as bytes, for a buffer.
fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}
/// The plan's render pipeline: one quad for each shape, from `plan.wgsl`.
fn make_pipeline(frame: &CanvasFrame<'_>) -> Pipeline {
    let device = frame.device;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("plan"),
        source: wgpu::ShaderSource::Wgsl(include_str!("plan.wgsl").into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("plan view"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("plan"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    // Three vec4s for each shape: where, what, and its colour.
    let attributes = [0, 1, 2].map(|i| wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x4,
        offset: 16 * i as u64,
        shader_location: i,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("plan"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: 48,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: frame.format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    Pipeline {
        made_for: (frame.generation, frame.format),
        pipeline,
        layout,
    }
}

/// How far the pointer may move and still count as a click, in pixels.
const SLOP: f32 = 4.0;

/// Space round the bed when the plan fits it to the canvas, in pixels.
const MARGIN: f32 = 16.0;
/// The plan of the garden: the bed, and each plant as a circle as wide as
/// its spacing. Click a plant to choose it, drag it to move it, and turn
/// the wheel to zoom.
#[component]
fn Plan(parts: Parts) -> View {
    let t = theme();
    let doc = parts.doc;
    let pipeline = use_state(|| Rc::new(RefCell::new(None::<Pipeline>))).get();
    let size = use_state(Size::default);
    // None while the whole bed is shown; the wheel sets a camera of its own.
    let zoomed = use_state(|| None::<Camera>);
    // The plant being dragged, the drag's number and where it started.
    let drag = use_state(|| None::<(u64, u64, (f32, f32))>);
    let drags = use_state(|| 0u64);
    let fitted = Camera::fit(Rect::new(0.0, 0.0, BED.0, BED.1), size.get(), MARGIN);
    let camera = zoomed.get().unwrap_or(fitted);
    let chosen = parts.chosen();
    // How far the ring round the chosen plant has grown, from 0 to 1. With
    // less motion set, it jumps.
    let grown = use_animated(
        if chosen.is_some() { 1.0f32 } else { 0.0 },
        t.motion.short(),
    );
    // The plan's colours from the theme, or the light ones if a theme
    // has none.
    let plan = t
        .extensions
        .get::<PlanColours>()
        .cloned()
        .unwrap_or(PlanColours::LIGHT);
    let mut shapes = vec![Shape::Box {
        rect: (0.0, 0.0, BED.0, BED.1),
        colour: plan.soil,
    }];
    for plant in doc.read(|g| g.plants.clone()) {
        let radius = plant.spacing / 2.0;
        if Some(plant.id) == chosen {
            // A ring round the chosen plant, four pixels wide when grown.
            shapes.push(Shape::Circle {
                centre: (plant.x, plant.y),
                radius: radius + 4.0 * grown / camera.zoom,
                colour: t.colors.on_surface,
            });
        }
        shapes.push(Shape::Circle {
            centre: (plant.x, plant.y),
            radius,
            colour: plan.kinds[plant.kind],
        });
    }
    let pointer = PointerHandler::new(move |e| {
        let at = camera.to_world((e.x, e.y));
        match e.kind {
            PointerKind::Down => {
                let hit = doc.read(|g| plant_at(g, at));
                match hit {
                    Some((index, id)) => {
                        parts.selection.select_only(index, ViewKey::from(id));
                        drags.update(|n| *n += 1);
                        drag.set(Some((id, drags.get(), (e.x, e.y))));
                    }
                    None => parts.selection.clear(),
                }
            }
            PointerKind::Move => {
                let Some((id, number, from)) = drag.get() else {
                    return;
                };
                let moved = (e.x - from.0).hypot(e.y - from.1);
                if moved < SLOP {
                    return;
                }
                // Every move in one drag joins one step, so Undo puts the
                // plant back where the drag started.
                let (x, y) = (at.x.clamp(0.0, BED.0), at.y.clamp(0.0, BED.1));
                doc.edit_joined(&tr!("step-move"), &format!("move {number}"), |g| {
                    if let Some(p) = g.plants.iter_mut().find(|p| p.id == id) {
                        (p.x, p.y) = (x.round(), y.round());
                    }
                });
            }
            PointerKind::Up => drag.set(None),
        }
    });
    let wheel = Callback::new(move |e: WheelEvent| {
        let factor = Camera::wheel_factor(e.dy);
        zoomed.set(Some(camera.zoom_at((e.x, e.y), factor)));
    });
    let keys = KeyHandler::new(move |e| {
        // The arrows move the chosen plant 10 cm, or 1 cm with Shift.
        let step = if e.modifiers.shift { 1.0 } else { 10.0 };
        let by = match &e.key {
            KeyCode::Named(NamedKey::ArrowLeft) => (-step, 0.0),
            KeyCode::Named(NamedKey::ArrowRight) => (step, 0.0),
            KeyCode::Named(NamedKey::ArrowUp) => (0.0, -step),
            KeyCode::Named(NamedKey::ArrowDown) => (0.0, step),
            KeyCode::Named(NamedKey::Escape) => {
                parts.selection.clear();
                return true;
            }
            // + and - zoom about the middle, and 0 shows the whole bed.
            KeyCode::Character(c) if c == "+" || c == "=" || c == "-" => {
                let factor = if c == "-" { 0.8 } else { 1.25 };
                let Size {
                    width: w,
                    height: h,
                } = size.get();
                zoomed.set(Some(camera.zoom_at((w / 2.0, h / 2.0), factor)));
                return true;
            }
            KeyCode::Character(c) if c == "0" => {
                zoomed.set(None);
                return true;
            }
            _ => return false,
        };
        let Some(id) = parts.chosen() else {
            return false;
        };
        // Presses in a row join one step, as typing in a field does.
        doc.edit_joined(&tr!("step-move"), &format!("keys {id}"), |g| {
            if let Some(p) = g.plants.iter_mut().find(|p| p.id == id) {
                p.x = (p.x + by.0).clamp(0.0, BED.0);
                p.y = (p.y + by.1).clamp(0.0, BED.1);
            }
        });
        true
    });
    let painter = PlanPainter {
        pipeline,
        shapes,
        camera,
    };
    // The label says what is shown, and changes with it.
    let plan = tr!("plan", count = doc.read(|g| g.plants.len()));
    let chosen = chosen.and_then(|id| doc.read(|g| g.plants.iter().find(|p| p.id == id).cloned()));
    let label = match chosen {
        Some(p) => tr!("plan-chosen", plan = plan, name = p.name, x = p.x, y = p.y),
        None => plan,
    };
    Element::new(ElementKind::Box)
        .style(Style {
            width: Length::Fill,
            height: Length::Fill,
            clip: true,
            ..Style::default()
        })
        .role(Role::Canvas)
        .label(label)
        .description(tr!("plan-help"))
        .focusable(true)
        .on_key(keys)
        // The closed hand while a plant is held.
        .cursor(if drag.get().is_some() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Default
        })
        .on_pointer(pointer)
        .on_wheel(wheel)
        .on_size(Callback::new(move |wh: Size| {
            if size.get() != wh {
                size.set(wh);
            }
        }))
        .canvas(dovetail::render::canvas(painter))
        .into()
}
/// The index and id of the plant at `at`, in centimetres: the last drawn,
/// which is on top.
fn plant_at(garden: &Garden, at: Point) -> Option<(usize, u64)> {
    let (index, plant) = garden.plants.iter().enumerate().rev().find(|(_, p)| {
        let radius = (p.spacing / 2.0).max(5.0);
        (p.x - at.x).hypot(p.y - at.y) <= radius
    })?;
    Some((index, plant.id))
}

#[component]
fn Planner(settings: Option<PathBuf>, kept: Signal<Kept>) -> View {
    let doc = use_state(|| Document::new(kind())).get();
    let recent = use_state(|| {
        let file = settings.as_ref().map(|dir| dir.join("recent.txt"));
        RecentFiles::kept_in(file, 10)
    })
    .get();
    // The windows' places, which `MainWindow` keeps, or none in a test that
    // shows `App` on its own.
    let saved = use_context::<SavedWindows>().unwrap_or_default();
    use_state(|| {
        doc.file().use_recent(recent);
        if let Some(dir) = &settings {
            doc.file()
                .keep_recovery(Recovery::new(dir.join("recovery")));
        }
    });
    let settings_open = use_state(|| false);
    let parts = Parts {
        doc,
        name: use_state(String::new),
        selection: use_state(|| Selection::new(SelectionMode::Single)).get(),
        sort: use_state(|| None::<Sort>),
        commands: use_state(Commands::new).get(),
        settings_open,
        check: use_state(Check::default),
        note: use_state(|| None),
    };
    let commands = use_state(move || define_commands(parts)).get();
    let parts = Parts { commands, ..parts };
    // The shortcuts the user gave commands in an earlier run.
    use_state(|| {
        for (id, keys) in kept.get().shortcuts {
            if let Ok(shortcut) = Shortcut::parse(&keys) {
                let _ = commands.set_shortcut(&id, Some(shortcut));
            }
        }
    });
    let dock = use_state(|| {
        let dock = Dock::new(
            vec![
                PanelInfo::new("plants", tr!("plants")),
                PanelInfo::new("plan", tr!("plan-panel")),
                PanelInfo::new("details", tr!("details")),
            ],
            DockLayout::new(Node::split(
                Axis::Horizontal,
                vec![
                    (0.32, Node::Tabs(TabStack::one("plants"))),
                    (0.43, Node::Tabs(TabStack::one("plan"))),
                    (0.25, Node::Tabs(TabStack::one("details"))),
                ],
            )),
            move |id| match id {
                "plants" => ui! { PlantsPanel { parts: parts } },
                "plan" => ui! { Plan { parts: parts } },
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

    dovetail::on_open_files(move |files: Vec<PathBuf>| {
        let garden = files
            .into_iter()
            .find(|f| f.extension().is_some_and(|e| e == "garden"));
        if let Some(file) = garden {
            doc.file().open_file(file);
        }
    });

    let menus = vec![
        Menu::new(tr!("menu-file"))
            .command("file.new")
            .command("file.open")
            .list(recent.menu(move |path| doc.file().open_file(path)))
            .separator()
            .command("file.save")
            .command("file.save_as")
            .command("file.export")
            .separator()
            .command("app.settings"),
        Menu::new(tr!("menu-edit"))
            .command("edit.undo")
            .command("edit.redo")
            .separator()
            .command("plant.duplicate")
            .command("plant.remove")
            .separator()
            .command("plant.copy")
            .command("plant.paste"),
        Menu::new(tr!("menu-plant"))
            .command("plant.add")
            .command("plant.check"),
        Menu::new(tr!("menu-view"))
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
            CommandButton { commands: commands, id: "plant.check" }
        }
    };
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
            }
            if settings_open.get() {
                Window {
                    title: tr!("settings-title"),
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
            { check_view(parts) }
        }
    }
}

/// The whole application: the planner, in the theme chosen in its
/// settings, and in `locale`, or the system's language when it is `None`.
/// Recent files, unsaved work and the windows' places are kept in
/// `settings`.
#[component]
fn App(
    #[prop(default)] settings: Option<PathBuf>,
    #[prop(default)] locale: Option<Locale>,
) -> View {
    let kept = use_state(|| Kept::read(settings.clone()));
    let mode = use_state(|| kept.get().theme);
    // Everything inside `App` can read the choice with `use_context`.
    provide_context(ThemeChoice(mode));
    // guide: themes
    // Made once: a theme with extensions is the same theme only while it
    // has the same extensions, not equal ones.
    let (light, dark) = use_state(|| {
        (
            garden_theme(Brightness::Light),
            garden_theme(Brightness::Dark),
        )
    })
    .get();
    // guide: end
    ui! {
        Localised {
            locale: locale,
            Theme {
                data: light,
                dark: Some(dark),
                mode: MODES[mode.get()],
                Planner { settings: settings, kept: kept }
            }
        }
    }
}

// guide: main
/// Garden Planner's main window, at a size of its own, and where it was
/// last time.
#[component]
fn MainWindow(settings: Option<PathBuf>) -> View {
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

fn main() {
    if std::env::args().any(|a| a == "--self-test") {
        self_test::run();
        return;
    }
    // guide: end
    // guide: identity
    // Who the application is, from Cargo.toml, for the system to see.
    dovetail::set_identity(dovetail::identity!());
    // guide: end
    // One Garden Planner at a time: a garden opened while it runs opens in
    // the running copy, and this one ends.
    if dovetail::single_instance(None) == dovetail::Instance::HandedOver {
        return;
    }
    // Gardens it was started with, as the file manager starts it.
    dovetail::queue_open_files(dovetail::args().files);
    let settings = dovetail::desktop::settings_dir("garden-planner");
    if let Err(error) = dovetail::run_windows(ui! { MainWindow { settings: settings } }) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

// guide: self-test
mod self_test {
    use dovetail::NamedKey;
    use dovetail::Role;
    use dovetail::controls::Camera;
    use dovetail::locale::Locale;
    use dovetail::prelude::*;
    use dovetail_testing::windows::{TestWindow, TestWindows};
    use dovetail_testing::{role, text};

    fn add(t: &mut TestWindows, w: TestWindow, name: &str) {
        t.click(w, role(Role::TextInput).label("Plant name"));
        t.type_text(w, name);
        t.click(w, role(Role::Button).label("Add plant"));
    }

    // guide: end
    /// Where the point `at`, in centimetres, is in the window, with the
    /// whole bed shown.
    fn on_plan(t: &mut TestWindows, w: TestWindow, at: (f32, f32)) -> (f32, f32) {
        let r = t.find(w, role(Role::Canvas)).rect();
        let camera = Camera::fit(
            Rect::new(0.0, 0.0, super::BED.0, super::BED.1),
            (r.width, r.height),
            super::MARGIN,
        );
        let Point { x, y } = camera.to_screen(at);
        (r.x + x, r.y + y)
    }

    fn plan_label(t: &mut TestWindows, w: TestWindow) -> String {
        t.find(w, role(Role::Canvas))
            .label()
            .unwrap_or_default()
            .to_string()
    }

    // guide: self-test
    pub fn run() {
        let dir = std::env::temp_dir().join(format!("garden-guide-10-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder for the test");
        let mut t = TestWindows::new();
        let settings = Some(dir.clone());
        let w = t.open(
            "Garden Planner",
            (1100.0, 600.0),
            ui! { super::App { settings: settings } },
        );
        add(&mut t, w, "Tomato");
        add(&mut t, w, "Basil");
        let description = t
            .find(w, role(Role::Canvas))
            .description()
            .map(str::to_string);
        assert!(description.is_some_and(|d| d.starts_with("Arrow keys")));
        println!("PASS  the plan says how to use it from the keyboard");
        // guide: end

        // Clicking Basil, at (150, 50), chooses it and gives the plan focus.
        let basil = on_plan(&mut t, w, (150.0, 50.0));
        t.click_at(w, basil);
        t.wait_until("the plan says Basil is chosen", |t| {
            plan_label(t, w) == "Plan of the garden: 2 plants. Basil chosen, 150 across and 50 down"
        });
        println!("PASS  the plan's label says which plant is chosen and where");

        for _ in 0..3 {
            t.key(w, NamedKey::ArrowRight);
        }
        t.key(w, NamedKey::ArrowDown);
        t.wait_until("Basil has moved", |t| {
            plan_label(t, w).ends_with("Basil chosen, 180 across and 60 down")
        });
        println!("PASS  the arrow keys move the chosen plant");
        t.click(w, role(Role::Button).label("Undo"));
        t.wait_until("Basil is back", |t| {
            plan_label(t, w).ends_with("Basil chosen, 150 across and 50 down")
        });
        println!("PASS  one Undo takes back a run of key presses");

        t.click_at(w, basil);
        t.key(w, NamedKey::Escape);
        t.find(w, text("Choose a plant to see it here."));
        println!("PASS  Escape chooses nothing");

        // Arabic is written right to left; the name is shown as written.
        add(&mut t, w, "ريحان");
        t.find(w, role(Role::Cell).label("ريحان"));
        t.wait_until("the plan says the Arabic name", |t| {
            plan_label(t, w).contains("ريحان chosen")
        });
        println!("PASS  a plant can be named in a right-to-left script");

        // The same planner in German, as a German user would see it.
        let german = Locale::parse("de").ok();
        let de = t.open(
            "Garden Planner",
            (1100.0, 600.0),
            ui! { super::App { locale: german } },
        );
        t.find(de, text("Noch keine Pflanzen"));
        t.click(de, role(Role::TextInput).label("Name der Pflanze"));
        t.type_text(de, "Tomate");
        t.click(de, role(Role::Button).label("Pflanze hinzufügen"));
        t.find(de, text("1 Pflanze"));
        // The spacing check answers in German too.
        t.click(de, role(Role::Button).label("Abstände prüfen"));
        t.wait_until("the check's answer in German", |t| {
            t.has(de, text("Keine Pflanzen stehen zu dicht."))
        });
        t.click(de, role(Role::Button).label("OK"));
        println!("PASS  the planner's words come from its messages, in German");
        t.close(de);
        t.close(w);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// guide: tests
#[cfg(test)]
mod tests {
    use super::*;
    use dovetail::{KeyEvent, Modifiers};
    use dovetail_testing::{Options, TestUi, role, text};
    // guide: end

    // guide: format
    #[test]
    fn a_garden_reads_back_what_it_saved() {
        let mut garden = Garden::new();
        garden.plants.push(Plant {
            id: 1,
            name: "Sweet pea".to_string(),
            kind: 1,
            spacing: 15.0,
            perennial: false,
            x: 120.0,
            y: 80.0,
        });
        garden.next_id = 2;
        assert_eq!(Garden::from_text(&garden.to_text()), Ok(garden));
    }

    #[test]
    fn version_1_files_still_open_with_the_plants_in_rows() {
        let text = "dovetail-garden 1\nplant 4 0 30 0 Tomato\nplant 5 2 20 1 Basil\n";
        let garden = Garden::from_text(text).expect("a garden");
        let places: Vec<_> = garden.plants.iter().map(|p| (p.x, p.y)).collect();
        assert_eq!(places, [(50.0, 50.0), (150.0, 50.0)]);
        assert_eq!(garden.next_id, 6);
    }

    #[test]
    fn a_file_that_is_not_a_garden_is_refused() {
        let refused = Garden::from_text("plant 1 0 30 0 Tomato");
        assert_eq!(refused, Err("this is not a garden file".to_string()));
    }
    // guide: end

    // guide: planner
    /// Garden Planner in a test window. With no settings folder, nothing
    /// is read or saved.
    fn planner() -> TestUi {
        let options = Options {
            size: (1100.0, 600.0).into(),
            ..Options::default()
        };
        TestUi::with_options(ui! { App {} }, options)
    }

    /// Adds a plant as a user would: types its name and presses the button.
    fn add(ui: &mut TestUi, name: &str) {
        ui.click(role(Role::TextInput).label("Plant name"));
        ui.type_text(name);
        ui.click(role(Role::Button).label("Add plant"));
    }
    // guide: end

    // guide: add
    #[test]
    fn adding_a_plant_lists_it_and_undo_takes_it_away() {
        let mut ui = planner();
        ui.find(text("No plants yet"));
        add(&mut ui, "Tomato");
        ui.find(role(Role::Cell).label("Tomato"));
        ui.find(text("1 plant"));
        ui.click(role(Role::Button).label("Undo"));
        ui.find(text("No plants yet"));
        assert!(!ui.has(role(Role::Cell).label("Tomato")));
    }
    // guide: end

    // guide: keys
    #[test]
    fn the_arrow_keys_move_the_chosen_plant() {
        let mut ui = planner();
        add(&mut ui, "Basil");
        ui.focus(role(Role::Canvas));
        ui.key(NamedKey::ArrowRight);
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        ui.press(KeyEvent::named(NamedKey::ArrowDown).with_modifiers(shift));
        let plan = ui.find(role(Role::Canvas));
        assert_eq!(
            plan.label(),
            Some("Plan of the garden: 1 plant. Basil chosen, 60 across and 51 down")
        );
    }
    // guide: end

    #[test]
    fn the_planner_speaks_the_users_language() {
        let options = Options {
            size: (1100.0, 600.0).into(),
            ..Options::default()
        }
        .in_locale(Locale::parse("de").expect("German"));
        let mut ui = TestUi::with_options(ui! { App {} }, options);
        ui.find(text("Noch keine Pflanzen"));
        for name in ["Tomate", "Basilikum"] {
            ui.click(role(Role::TextInput).label("Name der Pflanze"));
            ui.type_text(name);
            ui.click(role(Role::Button).label("Pflanze hinzufügen"));
        }
        ui.find(text("2 Pflanzen"));
        ui.find(role(Role::Cell).label("Tomate"));
        assert!(ui.has(role(Role::Cell).label("Gemüse")));
    }
}
