//! Garden Planner at the end of chapter 4, "Controls and data views": the
//! plants in a table that sorts and whose rows can be dragged, the chosen
//! plant edited with a text field, a menu, a number field and a check box,
//! a picture from the `assets` folder, and a status bar.
//!
//! - `cargo run -p example-guide --bin chapter-04` opens it.
//! - `cargo run -p example-guide --bin chapter-04 -- --self-test` adds,
//!   chooses, edits, sorts and removes plants in a real window.

use std::sync::{Arc, LazyLock};

// guide: control-imports
use dovetail::controls::{CheckBox, NumberField, Select, StatusBar, Tooltip};
// guide: end
// guide: imports
use dovetail::SortOrder;
use dovetail::data::{
    DataTable, RowState, RowsDropped, Selection, SelectionMode, Sort, TableColumn,
};
// guide: end
// guide: image-imports
use dovetail::Fit;
use dovetail::controls::{Image, ImageSource};
use dovetail::image::icons;
// guide: end
use dovetail::prelude::*;
use dovetail::theme::{Brightness, Theme, ThemeData, ThemeMode, theme};
use dovetail::{Edges, Element, ElementKind, Length, Style};
use dovetail::{provide_context, use_context};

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

// guide: seedling
/// A seedling, shown while no plant is chosen. The PNG is in the `assets`
/// folder, and `include_bytes!` builds it into the program. It is made
/// into an `Arc` once, so every `Image` that shows it shares one copy.
static SEEDLING: LazyLock<Arc<[u8]>> =
    LazyLock::new(|| Arc::from(&include_bytes!("../../assets/seedling.png")[..]));
// guide: end

/// The theme around the component that is building, with its error
/// colours in place of its primary ones, for a button that destroys
/// something.
fn danger() -> ThemeData {
    let mut t = theme();
    t.colors.primary = t.colors.error;
    t.colors.on_primary = t.colors.on_error;
    t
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

// guide: move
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
            // Rows can be dragged to put the plants in an order of their own.
            // guide: drop
            draggable: true,
            on_drop: Some(Callback::new(move |dropped: RowsDropped| {
                plants.update(|plants| move_plants(plants, &dropped.keys, dropped.at));
                sort.set(None);
            })),
            // guide: end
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
            // guide: tooltip
            Tooltip {
                text: "How far apart to plant them",
                NumberField {
                    value: plant.spacing,
                    min: 5.0,
                    max: 200.0,
                    step: 5.0,
                    label: "Spacing in centimetres",
                    on_change: move |spacing| edit(&|p| p.spacing = spacing),
                }
            }
            // guide: end
            CheckBox {
                value: plant.perennial,
                label: "Comes back each year",
                on_change: move |on| edit(&|p| p.perennial = on),
            }
            Theme {
                data: danger(),
                Button {
                    text: "Remove",
                    kind: ButtonKind::Filled,
                    on_click: move |_| plants.update(|plants| plants.retain(|p| p.id != id)),
                }
            }
        }
    }
}
// guide: end

#[component]
fn Planner() -> View {
    let ThemeChoice(mode) = use_context().expect("App provides the theme choice");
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
                    // guide: add-button
                    Button {
                        text: "Add",
                        kind: ButtonKind::Filled,
                        icon: Some(icons::plus()),
                        enabled: !name.get().trim().is_empty(),
                        on_click: add,
                    }
                    // guide: end
                }
            },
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
            Column {
                gap: 8.0,
                // guide: picture
                Image {
                    source: ImageSource::Bytes(SEEDLING.clone()),
                    label: "",
                    fit: Fit::Contain,
                    width: Length::Fixed(64.0),
                    height: Length::Fixed(64.0),
                }
                // guide: end
                Text {
                    value: "Choose a plant to see it here.",
                    color: Some(t.colors.on_surface_variant),
                }
            }
        },
    };
    // guide: end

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
            // guide: status
            StatusBar {
                Text { value: count_text(plants.get().len()) }
            }
            // guide: end
        }
    }
}

// guide: theme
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
        let add_button = || role(Role::Button).label("Add");
        assert!(
            t.find(w, add_button()).is_disabled(),
            "Add waits for a name"
        );
        add(&mut t, w, "Tomato");
        assert!(t.find(w, add_button()).is_disabled(), "the name is cleared");
        println!("PASS  Add is disabled until there is a name");
        add(&mut t, w, "Basil");
        t.find(w, role(Role::StatusBar));
        t.find(w, text("2 plants"));
        assert_eq!(names(&mut t, w), ["Tomato", "Basil"]);
        println!("PASS  added plants are rows of the table, counted in the status bar");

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

        t.hover(w, role(Role::SpinButton).label("Spacing in centimetres"));
        t.wait_until("the spacing's tooltip shows", |t| {
            t.has(w, text("How far apart to plant them"))
        });
        t.leave(w);
        println!("PASS  the spacing field has a tooltip");

        t.click(w, role(Role::ColumnHeader).label("Name"));
        t.wait_until("the plants are sorted by name", |t| {
            names(t, w) == ["Basil", "Tomato"]
        });
        println!("PASS  a header sorts the table");

        let from = t.find(w, role(Role::Cell).label("Tomato")).centre();
        let basil = t.find(w, role(Role::Cell).label("Basil")).rect();
        t.drag(w, from, (from.x, basil.y + 2.0));
        t.wait_until("Tomato is dragged above Basil", |t| {
            names(t, w) == ["Tomato", "Basil"]
        });
        println!("PASS  a row is dragged to a new place");

        t.click(w, role(Role::Button).label("Remove"));
        t.find(w, text("1 plant"));
        t.find(w, text("Choose a plant to see it here."));
        println!("PASS  Remove takes away the chosen plant");
        t.close(w);
    }
}
