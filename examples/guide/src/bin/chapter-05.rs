//! Garden Planner at the end of chapter 5, "Commands, menus, shortcuts and
//! undo": adding, duplicating and removing plants are commands, in a menu
//! bar, a toolbar and command search, with shortcuts, and every change can
//! be undone.
//!
//! - `cargo run -p example-guide --bin chapter-05` opens it.
//! - `cargo run -p example-guide --bin chapter-05 -- --self-test` runs the
//!   commands by button, key and shortcut, and undoes them, in a real
//!   window.

use std::sync::{Arc, LazyLock};

// guide: imports
use dovetail::commands::{
    CommandButton, CommandScope, CommandSearch, Commands, History, Menu, MenuBar, Toolbar,
};
// guide: end
// guide: more-imports
use dovetail::commands::{ContextMenu, MenuItem};
use dovetail::{clipboard_text, set_clipboard_text};
// guide: end
use dovetail::Fit;
use dovetail::controls::{CheckBox, Image, ImageSource, NumberField, Select, StatusBar, Tooltip};
use dovetail::data::{
    DataTable, RowState, RowsDropped, Selection, SelectionMode, Sort, TableColumn,
};
use dovetail::image::{Icon, icons};
use dovetail::prelude::*;
use dovetail::theme::{Brightness, Theme, ThemeData, ThemeMode, theme};
use dovetail::{Edges, Element, ElementKind, Length, SortOrder, Style};
use dovetail::{provide_context, use_context};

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

// guide: clipboard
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
// guide: end

// guide: spacing-text
/// A spacing as the table shows it: in centimetres, or in inches when the
/// View menu says so.
fn spacing_text(cm: f32, inches: bool) -> String {
    if inches {
        format!("{:.1} in", cm / 2.54)
    } else {
        format!("{cm} cm")
    }
}
// guide: end

/// The plants, in a table, with the spacing in inches when `inches` is
/// true.
#[component]
fn PlantTable(
    plants: Signal<Vec<Plant>>,
    history: History,
    selection: Selection,
    sort: Signal<Option<Sort>>,
    inches: bool,
) -> View {
    let list = plants.get();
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
            on_sort: move |by: Sort| {
                sort.set(Some(by));
                plants.update(|plants| sort_plants(plants, by));
            },

            draggable: true,
            on_drop: Some(Callback::new(move |dropped: RowsDropped| {
                change_plants(history, plants, "Move plants", None, |plants| {
                    move_plants(plants, &dropped.keys, dropped.at)
                });
                sort.set(None);
            })),      label: "Plants",
        }
    }
}

// guide: change
/// Changes the plants as one step that can be undone, named `name`. Steps
/// in a row with the same `join` key, such as the letters of a name being
/// typed, undo together.
fn change_plants(
    history: History,
    plants: Signal<Vec<Plant>>,
    name: &str,
    join: Option<String>,
    change: impl FnOnce(&mut Vec<Plant>),
) {
    let before = plants.get();
    let mut after = before.clone();
    change(&mut after);
    if after == before {
        return;
    }
    let redo = move || plants.set(after.clone());
    let undo = move || plants.set(before.clone());
    match join {
        Some(key) => history.apply_joined(name, &key, redo, undo),
        None => history.apply(name, redo, undo),
    }
}
// guide: end

// guide: editor
/// The chosen plant's details, each in a control that changes it through
/// the history.
#[component]
fn PlantEditor(plant: Plant, plants: Signal<Vec<Plant>>, history: History) -> View {
    let id = plant.id;
    // Changes the plant whose id is `id`, as a step named `name`.
    let edit = move |name: &str, join: Option<String>, change: &dyn Fn(&mut Plant)| {
        change_plants(history, plants, name, join, |plants| {
            if let Some(plant) = plants.iter_mut().find(|p| p.id == id) {
                change(plant);
            }
        })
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
// guide: end

// guide: garden
/// What the commands change.
#[derive(Clone, Copy, PartialEq)]
struct Garden {
    plants: Signal<Vec<Plant>>,
    name: Signal<String>,
    next_id: Signal<u64>,
    selection: Selection,
    sort: Signal<Option<Sort>>,
    history: History,
}

impl Garden {
    /// The id of the chosen plant, if there is one.
    fn chosen(self) -> Option<u64> {
        let id = self.selection.keys().first()?.number()?;
        self.plants
            .map(|plants| plants.iter().any(|p| p.id == id).then_some(id))
    }

    /// Adds `plant`, with the next id, and chooses it.
    fn add(self, mut plant: Plant, step: &str) {
        let id = self.next_id.get();
        self.next_id.set(id + 1);
        plant.id = id;
        let sort = self.sort.get();
        change_plants(self.history, self.plants, step, None, |plants| {
            plants.push(plant);
            if let Some(by) = sort {
                sort_plants(plants, by);
            }
        });
        if let Some(i) = self
            .plants
            .map(|plants| plants.iter().position(|p| p.id == id))
        {
            self.selection.select_only(i, ViewKey::from(id));
        }
    }
}
// guide: end

// guide: commands
/// Garden Planner's commands, with Undo and Redo from the history.
fn define_commands(g: Garden) -> Commands {
    let commands = Commands::new()
        .define("plant.add", "Add plant", Some("Mod+Shift+A"), move || {
            let typed = g.name.get().trim().to_string();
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
            g.add(plant, &format!("Add {name}"));
            g.name.set(String::new());
        })
        .define(
            "plant.duplicate",
            "Duplicate plant",
            Some("Mod+D"),
            move || {
                let Some(id) = g.chosen() else { return };
                let Some(plant) = g.plants.get().into_iter().find(|p| p.id == id) else {
                    return;
                };
                let step = format!("Duplicate {}", plant.name);
                g.add(plant, &step);
            },
        )
        .enabled_when("plant.duplicate", move || g.chosen().is_some())
        .define("plant.remove", "Remove plant", Some("Delete"), move || {
            let Some(id) = g.chosen() else { return };
            change_plants(g.history, g.plants, "Remove plant", None, |plants| {
                plants.retain(|p| p.id != id)
            });
            g.selection.clear();
        })
        .enabled_when("plant.remove", move || g.chosen().is_some())
        // guide: clipboard-commands
        .define("plant.copy", "Copy plant", Some("Mod+C"), move || {
            let Some(id) = g.chosen() else { return };
            if let Some(plant) = g.plants.get().iter().find(|p| p.id == id) {
                // The clipboard can be busy, or missing on a server with no
                // desktop. Then nothing is copied.
                let _ = set_clipboard_text(&plant_text(plant));
            }
        })
        .enabled_when("plant.copy", move || g.chosen().is_some())
        .define("plant.paste", "Paste plant", Some("Mod+V"), move || {
            if let Some(plant) = clipboard_text().and_then(|text| plant_from_text(&text)) {
                g.add(plant, "Paste plant");
            }
        })
        // guide: end
        // guide: view-commands
        .define_toggle("view.status_bar", "Status bar", None, |_| {})
        .define_choice("view.cm", "units", "Centimetres", None, || {})
        .define_choice("view.inches", "units", "Inches", None, || {});
    // A toggle starts off, but the status bar starts shown.
    commands.set_on("view.status_bar", true);
    // guide: end
    g.history
        .add_commands(commands)
        // guide: icons
        // Dovetail's own icons for Undo and Redo, and one of the planner's own.
        .with_icon("edit.undo", icons::undo())
        .with_icon("edit.redo", icons::redo())
        .with_icon("plant.remove", remove_icon())
        .with_icon("plant.add", icons::plus())
    // guide: end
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
fn Planner() -> View {
    let ThemeChoice(mode) = use_context().expect("App provides the theme choice");
    // guide: state
    let history = use_state(History::new).get();
    let garden = Garden {
        plants: use_state(Vec::<Plant>::new),
        name: use_state(String::new),
        next_id: use_state(|| 1u64),
        selection: use_state(|| Selection::new(SelectionMode::Single)).get(),
        sort: use_state(|| None::<Sort>),
        history,
    };
    let commands = use_state(move || define_commands(garden)).get();
    // guide: end
    let Garden {
        plants,
        name,
        selection,
        sort,
        ..
    } = garden;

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
                // guide: context-menu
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
                        plants: plants,
                        history: history,
                        selection: selection,
                        sort: sort,
                        inches: commands.chosen("units").as_deref() == Some("view.inches"),
                    }
                }
                // guide: end
            },
        ],
    );

    let chosen = garden
        .chosen()
        .and_then(|id| plants.get().into_iter().find(|p| p.id == id));
    let details = match chosen {
        Some(plant) => ui! { PlantEditor { plant: plant, plants: plants, history: history } },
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
        .into();

    // guide: menus
    let menus = vec![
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
        // guide: view-menu
        Menu::new("View")
            .command("view.status_bar")
            .separator()
            .command("view.cm")
            .command("view.inches"),
        // guide: end
    ];
    let toolbar = ui! {
        Toolbar {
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
    ui! {
        CommandScope {
            commands: commands,
            Column {
                gap: 0.0,
                MenuBar { commands: commands, menus: menus }
                { toolbar }
                { body }
                // guide: status-toggle
                if commands.is_on("view.status_bar") == Some(true) {
                    StatusBar {
                        Text { value: count_text(garden.plants.get().len()) }
                    }
                }
                // guide: end
            }
            CommandSearch { commands: commands }
        }
    }
    // guide: end
}

/// The whole application: the planner, in the theme chosen in its menu.
#[component]
fn App() -> View {
    let mode = use_state(|| 0usize);
    // Everything inside `App` can read the choice with `use_context`.
    provide_context(ThemeChoice(mode));
    ui! {
        Theme {
            data: ThemeData::from_seed(LEAF, Brightness::Light),
            dark: Some(ThemeData::from_seed(LEAF, Brightness::Dark)),
            mode: MODES[mode.get()].1,
            Planner {}
        }
    }
}

fn main() {
    if std::env::args().any(|a| a == "--self-test") {
        self_test::run();
        return;
    }
    dovetail::set_identity(dovetail::identity!());
    if let Err(error) = dovetail::run("Garden Planner", ui! { App {} }) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

mod self_test {
    use dovetail::Role;
    use dovetail::desktop::NamedKey;
    use dovetail::prelude::*;
    use dovetail_testing::windows::{TestWindow, TestWindows};
    use dovetail_testing::{role, text};

    fn add(t: &mut TestWindows, w: TestWindow, name: &str) {
        t.click(w, role(Role::TextInput).label("Plant name"));
        t.type_text(w, name);
        t.click(w, role(Role::Button).label("Add plant"));
    }

    /// The plants' names, in the table's order: the first of each row's
    /// three cells.
    fn names(t: &mut TestWindows, w: TestWindow) -> Vec<String> {
        t.find_all(w, role(Role::Cell))
            .iter()
            .step_by(3)
            .filter_map(|cell| cell.label().map(str::to_string))
            .collect()
    }

    fn button(name: &str) -> dovetail_testing::Find {
        role(Role::Button).label(name)
    }

    pub fn run() {
        let mut t = TestWindows::new();
        let w = t.open("Garden Planner", (860.0, 540.0), ui! { super::App {} });
        assert!(t.find(w, button("Undo")).is_disabled(), "nothing to undo");
        assert!(
            t.find(w, button("Remove plant")).is_disabled(),
            "nothing chosen"
        );
        add(&mut t, w, "Tomato");
        add(&mut t, w, "Basil");
        t.find(w, text("2 plants"));
        println!("PASS  Add plant is a command, on a button");

        t.click(w, role(Role::Cell).label("Basil"));
        assert!(t.key(w, NamedKey::Delete), "Delete runs Remove plant");
        t.find(w, text("1 plant"));
        println!("PASS  the Delete key removes the chosen plant");
        t.click(w, button("Undo"));
        t.find(w, text("2 plants"));
        t.click(w, button("Redo"));
        t.find(w, text("1 plant"));
        t.click(w, button("Undo"));
        t.find(w, text("2 plants"));
        println!("PASS  Undo and Redo take back and do again");

        let from = t.find(w, role(Role::Cell).label("Basil")).centre();
        let tomato = t.find(w, role(Role::Cell).label("Tomato")).rect();
        t.drag(w, from, (from.x, tomato.y + 2.0));
        t.wait_until("Basil is dragged above Tomato", |t| {
            names(t, w) == ["Basil", "Tomato"]
        });
        t.click(w, button("Undo"));
        t.wait_until("Undo puts Tomato first again", |t| {
            names(t, w) == ["Tomato", "Basil"]
        });
        println!("PASS  dragging a row is a step that Undo takes back");

        t.click(w, role(Role::Cell).label("Tomato"));
        assert!(t.shortcut(w, 'd'), "Mod+D runs Duplicate plant");
        t.find(w, text("3 plants"));
        println!("PASS  a shortcut duplicates the chosen plant");

        t.click(w, role(Role::TextInput).label("Name"));
        t.type_text(w, "es");
        t.find(w, role(Role::Cell).label("Tomatoes"));
        t.click(w, button("Undo"));
        t.wait_until("both copies are called Tomato again", |t| {
            t.find_all(w, role(Role::Cell).label("Tomato")).len() == 2
        });
        assert!(!t.has(w, role(Role::Cell).label("Tomatoes")));
        println!("PASS  typing a name undoes as one step");

        t.click(w, role(Role::Cell).label("Basil"));
        assert!(t.shortcut(w, 'c'), "Mod+C runs Copy plant");
        assert_eq!(t.clipboard().as_deref(), Some("Basil	0	30	no"));
        assert!(t.shortcut(w, 'v'), "Mod+V runs Paste plant");
        t.find(w, text("4 plants"));
        // The table still has focus, so text pastes into it as a plant.
        t.paste(w, "Mint");
        t.find(w, role(Role::Cell).label("Mint"));
        println!("PASS  a plant is copied and pasted, and text pastes as a new plant");

        t.right_click(w, role(Role::Cell).label("Mint"));
        t.find(w, role(Role::Menu).label("Plant menu"));
        t.click(w, role(Role::MenuItem).label("Remove plant"));
        t.wait_until("the context menu removes Mint", |t| {
            !t.has(w, role(Role::Cell).label("Mint"))
        });
        println!("PASS  the table's context menu runs commands");

        t.click(w, role(Role::MenuItem).label("View"));
        t.click(w, role(Role::MenuItemCheckBox).label("Status bar"));
        t.wait_until("the status bar is hidden", |t| {
            !t.has(w, role(Role::StatusBar))
        });
        t.click(w, role(Role::MenuItem).label("View"));
        t.click(w, role(Role::MenuItemRadio).label("Inches"));
        t.wait_until("the spacing is in inches", |t| {
            !t.find_all(w, role(Role::Cell).label("11.8 in")).is_empty()
        });
        println!("PASS  the View menu hides the status bar and shows inches");
        t.close(w);
    }
}
