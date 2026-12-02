//! Garden Planner at the end of chapter 7, "Windows": the plants and the
//! details are dock panels, which can be moved, resized and floated, and
//! the theme is chosen in a modal settings window. The panels' layout and
//! the settings window's place are kept between runs.
//!
//! - `cargo run -p example-guide --bin chapter-07` opens it.
//! - `cargo run -p example-guide --bin chapter-07 -- --self-test` checks the
//!   panels and the settings window in real windows.

use std::path::PathBuf;

use dovetail::commands::{
    CommandButton, CommandScope, CommandSearch, Commands, Menu, MenuBar, Toolbar,
};
use dovetail::controls::{CheckBox, NumberField, Select};
use dovetail::data::{Column as TableColumn, DataTable, RowState, Selection, SelectionMode, Sort};
// guide: imports
use dovetail::docking::{Axis, Dock, DockArea, DockLayout, Node, PanelInfo, Tabs};
// guide: end
use dovetail::documents::{
    Document, DocumentFrame, DocumentKind, RecentFiles, Recovery, recent_files_menu,
};
use dovetail::prelude::*;
use dovetail::theme::{Theme, ThemeData, ThemeMode, theme};
use dovetail::{Edges, Element, ElementKind, SavedWindows, Size, SortOrder, Style};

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
fn PlantTable(doc: Document<Garden>, selection: Selection, sort: Signal<Option<Sort>>) -> View {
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
                    _ => format!("{} cm", plant.spacing),
                })
            },
            key: move |row: usize| Key::from(keys[row].id),
            text: move |row: usize| names[row].name.clone(),
            selection: selection,
            sort: sort.get(),
            on_sort: move |by: Sort| sort.set(Some(by)),
            label: "Plants",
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
            CheckBox {
                checked: plant.perennial,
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
        self.selection.select_only(at, Key::from(id));
    }
}

/// Garden Planner's commands: the file commands, Undo and Redo from the
/// document, the plant commands, and Settings.
fn define_commands(p: Parts) -> Commands {
    p.doc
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
        // guide: command
        .define("app.settings", "Settings...", Some("Mod+,"), move || {
            p.settings_open.set(true)
        })
    // guide: end
}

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
            Text { value: count_text(doc.read(|g| g.plants.len())) }
            PlantTable { doc: doc, selection: selection, sort: sort }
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
            Text {
                value: "Choose a plant to see it here.",
                color: Some(t.colors.on_surface_variant),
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
            width: Size::Fill,
            height: Size::Fill,
            padding: Edges::all(t.spacing.of(4.0)),
            ..Style::default()
        })
        .children([view])
        .into()
}

// guide: settings
/// The settings window's content: the theme, for now.
#[component]
fn Settings(mode: Signal<usize>, on_done: Callback<()>) -> View {
    padded(ui! {
        Column {
            gap: 12.0,
            Select {
                options: MODES.iter().map(|(name, _)| name.to_string()).collect(),
                selected: Some(mode.get()),
                label: "Theme",
                width: 160.0,
                on_change: move |i| mode.set(i),
            }
            Button { text: "Done", on_click: move |_| on_done.call(()) }
        }
    })
}
// guide: end

#[component]
fn Planner(mode: Signal<usize>, settings: Option<PathBuf>) -> View {
    let doc = use_state(|| Document::new(kind())).get();
    let recent = use_state(|| {
        let file = settings.as_ref().map(|dir| dir.join("recent.txt"));
        RecentFiles::kept_in(file, 10)
    })
    .get();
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
    use_state(|| {
        doc.file().use_recent(recent);
        if let Some(dir) = &settings {
            doc.file()
                .keep_recovery(Recovery::new(dir.join("recovery")));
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
    };
    let commands = use_state(move || define_commands(parts)).get();
    let parts = Parts { commands, ..parts };

    // guide: dock
    let dock = use_state(|| {
        let dock = Dock::new(
            vec![
                PanelInfo::new("plants", "Plants"),
                PanelInfo::new("details", "Details"),
            ],
            DockLayout::new(Node::split(
                Axis::Row,
                vec![
                    (0.45, Node::Tabs(Tabs::one("plants"))),
                    (0.55, Node::Tabs(Tabs::one("details"))),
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
            doc.file().open_file(file);
        }
    });

    let menus = vec![
        Menu::new("File")
            .command("file.new")
            .command("file.open")
            .list(recent_files_menu(recent, move |path| {
                doc.file().open_file(path)
            }))
            .separator()
            .command("file.save")
            .command("file.save_as")
            .separator()
            .command("app.settings"),
        Menu::new("Edit")
            .command("edit.undo")
            .command("edit.redo")
            .separator()
            .command("plant.duplicate")
            .command("plant.remove"),
        Menu::new("Plant").command("plant.add"),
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
            width: Size::Fill,
            height: Size::Fill,
            ..Style::default()
        })
        .children([ui! { DockArea { dock: dock } }])
        .into();
    // guide: end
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
                }
                CommandSearch { commands: commands }
            }
            if settings_open.get() {
                Window {
                    title: "Settings",
                    name: "settings",
                    saved: saved.clone(),
                    size: (320.0, 160.0),
                    resizable: false,
                    modal: true,
                    on_close: move |()| settings_open.set(false),
                    Settings { mode: mode, on_done: move |()| settings_open.set(false) }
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
    let mode = use_state(|| 0usize);
    ui! {
        Theme {
            data: ThemeData::light(),
            dark: Some(ThemeData::dark()),
            mode: MODES[mode.get()].1,
            Planner { mode: mode, settings: settings }
        }
    }
}

fn main() {
    if std::env::args().any(|a| a == "--self-test") {
        self_test::run();
        return;
    }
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

mod self_test {
    use dovetail::Role;
    use dovetail::prelude::*;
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
        let w = t.open(
            "Garden Planner",
            (900.0, 560.0),
            ui! { super::App { settings: settings } },
        );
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
        t.close(w);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
