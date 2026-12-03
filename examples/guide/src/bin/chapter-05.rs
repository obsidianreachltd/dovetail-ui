//! Garden Planner at the end of chapter 5, "Commands, menus, shortcuts and
//! undo": adding, duplicating and removing plants are commands, in a menu
//! bar, a toolbar and command search, with shortcuts, and every change can
//! be undone.
//!
//! - `cargo run -p example-guide --bin chapter-05` opens it.
//! - `cargo run -p example-guide --bin chapter-05 -- --self-test` runs the
//!   commands by button, key and shortcut, and undoes them, in a real
//!   window.

// guide: imports
use dovetail::commands::{
    CommandButton, CommandScope, CommandSearch, Commands, History, Menu, MenuBar, Toolbar,
};
// guide: end
use dovetail::controls::{CheckBox, NumberField, Select};
use dovetail::data::{DataTable, RowState, Selection, SelectionMode, Sort, TableColumn};
use dovetail::prelude::*;
use dovetail::theme::{Theme, ThemeData, ThemeMode, theme};
use dovetail::{Edges, Element, ElementKind, Length, SortOrder, Style};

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
            radius: t.shapes.large,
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

/// The plants, in a table.
#[component]
fn PlantTable(
    plants: Signal<Vec<Plant>>,
    selection: Selection,
    sort: Signal<Option<Sort>>,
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
                    _ => format!("{} cm", plant.spacing),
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
            label: "Plants",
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
                value: plant.perennial,
                label: "Comes back each year",
                on_change: move |on| edit("Change perennial", None, &|p| p.perennial = on),
            }
        }
    }
}
// guide: end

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
        .enabled_when("plant.remove", move || g.chosen().is_some());
    g.history.add_commands(commands)
}
// guide: end

#[component]
fn Planner(mode: Signal<usize>) -> View {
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
            ui! { Text { value: count_text(plants.get().len()) } },
            ui! { PlantTable { plants: plants, selection: selection, sort: sort } },
        ],
    );

    let chosen = garden
        .chosen()
        .and_then(|id| plants.get().into_iter().find(|p| p.id == id));
    let details = match chosen {
        Some(plant) => ui! { PlantEditor { plant: plant, plants: plants, history: history } },
        None => ui! {
            Text {
                value: "Choose a plant to see it here.",
                color: Some(t.colors.on_surface_variant),
            }
        },
    };

    let body: View = Element::new(ElementKind::Row)
        .style(Style {
            width: Length::Fill,
            height: Length::Fill,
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
            .command("plant.remove"),
        Menu::new("Plant").command("plant.add"),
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
    ui! {
        Theme {
            data: ThemeData::light(),
            dark: Some(ThemeData::dark()),
            mode: MODES[mode.get()].1,
            Planner { mode: mode }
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
        t.close(w);
    }
}
