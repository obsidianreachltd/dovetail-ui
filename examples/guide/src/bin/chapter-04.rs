//! Garden Planner at the end of chapter 4, "Controls and data views": the
//! plants in a table that sorts, and the chosen plant edited with a text
//! field, a menu, a number field and a check box.
//!
//! - `cargo run -p example-guide --bin chapter-04` opens it.
//! - `cargo run -p example-guide --bin chapter-04 -- --self-test` adds,
//!   chooses, edits, sorts and removes plants in a real window.

use dovetail::controls::{CheckBox, NumberField, Select};
// guide: imports
use dovetail::data::{DataTable, RowState, Selection, SelectionMode, Sort, TableColumn};
// guide: end
use dovetail::prelude::*;
use dovetail::theme::{Theme, ThemeData, ThemeMode, theme};
use dovetail::{Edges, Element, ElementKind, Length, SortOrder, Style};

// guide: plant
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

// guide: sort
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
// guide: end

// guide: table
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
// guide: end

// guide: editor
/// The chosen plant's details, each in a control that changes it.
#[component]
fn PlantEditor(plant: Plant, plants: Signal<Vec<Plant>>) -> View {
    let id = plant.id;
    // Changes the plant whose id is `id`.
    let edit = move |change: &dyn Fn(&mut Plant)| {
        plants.update(|plants| {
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
                on_change: move |name: String| edit(&|p| p.name.clone_from(&name)),
            }
            Select {
                options: KINDS.iter().map(|k| k.to_string()).collect(),
                selected: Some(plant.kind),
                label: "Kind",
                on_change: move |kind| edit(&|p| p.kind = kind),
            }
            NumberField {
                value: plant.spacing,
                min: 5.0,
                max: 200.0,
                step: 5.0,
                label: "Spacing in centimetres",
                on_change: move |spacing| edit(&|p| p.spacing = spacing),
            }
            CheckBox {
                value: plant.perennial,
                label: "Comes back each year",
                on_change: move |on| edit(&|p| p.perennial = on),
            }
            Button {
                text: "Remove",
                on_click: move |_| plants.update(|plants| plants.retain(|p| p.id != id)),
            }
        }
    }
}
// guide: end

#[component]
fn Planner(mode: Signal<usize>) -> View {
    let plants = use_state(Vec::<Plant>::new);
    let name = use_state(String::new);
    // guide: state
    let next_id = use_state(|| 1u64);
    let selection = use_state(|| Selection::new(SelectionMode::Single)).get();
    let sort = use_state(|| None::<Sort>);
    // guide: end

    // guide: add
    let add = move |_| {
        let new = name.get().trim().to_string();
        if new.is_empty() {
            return;
        }
        let id = next_id.get();
        next_id.set(id + 1);
        plants.update(|plants| {
            plants.push(Plant {
                id,
                name: new,
                kind: 0,
                spacing: 30.0,
                perennial: false,
            });
            if let Some(by) = sort.get() {
                sort_plants(plants, by);
            }
        });
        name.set(String::new());
    };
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
                    Button { text: "Add", on_click: add }
                }
            },
            ui! { Text { value: count_text(plants.get().len()) } },
            ui! { PlantTable { plants: plants, selection: selection, sort: sort } },
        ],
    );

    // guide: chosen
    let chosen = selection
        .keys()
        .first()
        .and_then(|key| key.number())
        .and_then(|id| plants.get().into_iter().find(|p| p.id == id));
    let details = match chosen {
        Some(plant) => ui! { PlantEditor { plant: plant, plants: plants } },
        None => ui! {
            Text {
                value: "Choose a plant to see it here.",
                color: Some(t.colors.on_surface_variant),
            }
        },
    };
    // guide: end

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

    let menu = ui! {
        Select {
            options: MODES.iter().map(|(name, _)| name.to_string()).collect(),
            selected: Some(mode.get()),
            label: "Theme",
            width: 120.0,
            on_change: move |i| mode.set(i),
        }
    };
    ui! {
        Column {
            gap: 0.0,
            { toolbar(menu) }
            { body }
        }
    }
}

// guide: theme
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
// guide: end

/// The row along the top: the application's name, and `menu` at the end.
fn toolbar(menu: View) -> View {
    let t = theme();
    Element::new(ElementKind::Row)
        .style(Style {
            width: Length::Fill,
            padding: Edges::xy(t.spacing.of(4.0), t.spacing.of(2.0)),
            gap: t.spacing.of(2.0),
            ..Style::default()
        })
        .children([
            ui! { Text { value: "Garden Planner", size: Some(t.text.title.size) } },
            Element::new(ElementKind::Box)
                .style(Style {
                    grow: 1.0,
                    ..Style::default()
                })
                .into(),
            menu,
        ])
        .into()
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
    use dovetail::prelude::*;
    use dovetail_testing::windows::{TestWindow, TestWindows};
    use dovetail_testing::{label, role, text};

    fn add(t: &mut TestWindows, w: TestWindow, name: &str) {
        t.click(w, role(Role::TextInput).label("Plant name"));
        t.type_text(w, name);
        t.click(w, role(Role::Button).label("Add"));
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

    pub fn run() {
        let mut t = TestWindows::new();
        let w = t.open("Garden Planner", (820.0, 520.0), ui! { super::App {} });
        add(&mut t, w, "Tomato");
        add(&mut t, w, "Basil");
        t.find(w, text("2 plants"));
        assert_eq!(names(&mut t, w), ["Tomato", "Basil"]);
        println!("PASS  added plants are rows of the table");

        t.click(w, role(Role::Cell).label("Basil"));
        t.find(w, role(Role::TextInput).label("Name"));
        t.click(w, role(Role::ComboBox).label("Kind"));
        t.click(w, role(Role::ListBoxOption).label("Herb"));
        t.find(w, role(Role::Cell).label("Herb"));
        t.click(w, role(Role::CheckBox).label("Comes back each year"));
        assert_eq!(
            t.find(w, label("Comes back each year")).is_on(),
            Some(true),
            "the check box is ticked"
        );
        println!("PASS  the chosen plant is edited with controls, and the table follows");

        t.click(w, role(Role::ColumnHeader).label("Name"));
        t.wait_until("the plants are sorted by name", |t| {
            names(t, w) == ["Basil", "Tomato"]
        });
        println!("PASS  a header sorts the table");

        t.click(w, role(Role::Button).label("Remove"));
        t.find(w, text("1 plant"));
        t.find(w, text("Choose a plant to see it here."));
        println!("PASS  Remove takes away the chosen plant");
        t.close(w);
    }
}
