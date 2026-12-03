# 4. Controls and data views

In this chapter the list of plants becomes a table that sorts by any column, and the details panel becomes an editor. Each plant gains a kind, a spacing and whether it comes back each year, edited with a menu, a number field and a check box.

## More about each plant

A plant now has an id and three more fields:

<!-- sample: src/bin/chapter-04.rs#plant -->
```rust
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
```

The id never changes, so the table can follow a plant when the list is sorted, and a plant can be found again after other plants come and go. A counter in state gives each new plant the next id:

<!-- sample: src/bin/chapter-04.rs#state -->
```rust
let next_id = use_state(|| 1u64);
let selection = use_state(|| Selection::new(SelectionMode::Single)).get();
let sort = use_state(|| None::<Sort>);
```

<!-- sample: src/bin/chapter-04.rs#add -->
```rust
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
```

## Everyday controls

Dovetail's controls are in `dovetail::controls`, and the most common are also in `dovetail::prelude`. Each one shows a value it is given, and sends the new value through a callback when the user changes it. It does not keep the value itself: you keep it in state, as with the text field in chapter 2.

| Control | Shows | Sends |
|---|---|---|
| `TextField` | `value: String` | `on_change: String` |
| `Select` | `options: Vec<String>`, `selected: Option<usize>` | `on_change: usize` |
| `NumberField` | `value: f32`, with `min`, `max` and `step` | `on_change: f32` |
| `CheckBox` | `value: bool`, or a `CheckState` that can be mixed | `on_change: bool` |
| `Toggle` | `value: bool` | `on_change: bool` |
| `Slider` | `value: f32`, with `min` and `max` | `on_change: f32` |
| `Button` | `text` | `on_click: ()` |

There are also radio groups, toggle buttons, date, time and colour pickers, tabs, tooltips, dialogs and progress bars. The [controls example](../../examples/controls/src/main.rs) shows every one.

Give every control a `label`. A screen reader reads it, and tests find the control by it.

### The editor

The editor is a component that takes the chosen plant and the list, and shows a control for each field:

<!-- sample: src/bin/chapter-04.rs#editor -->
```rust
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
```

Each control's callback calls `edit`, which finds the plant by its id and changes it. The list changes, so the table and the editor build again and show the new value.

## A table

`DataTable`, in `dovetail::data`, shows rows and columns:

<!-- sample: src/bin/chapter-04.rs#imports -->
```rust
use dovetail::data::{DataTable, RowState, Selection, SelectionMode, Sort, TableColumn};
```

<!-- sample: src/bin/chapter-04.rs#table -->
```rust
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
```

A table does not hold its rows. It asks for them through functions:

- **`count`** is how many rows there are.
- **`cell`** makes the view for one cell, given its row and column.
- **`key`** gives each row a `ViewKey` that stays with it, here the plant's id.
- **`text`** gives each row's text, for screen readers and for typing to find a row.

A table makes only the rows in sight, and a few more, so the same table can show a hundred thousand rows as quickly as two. The [data example](../../examples/data/src/main.rs) does that.

`DataList` and `DataTree` work in the same way, for a list of rows and for rows that open to show more rows. `PropertyGrid` edits named values in sections, as the inspector of a design tool does.

### Selection

`Selection` holds which rows are selected, by key, and which row the keyboard is on. Make it with `use_state`, as with any state, and give it to the table. Clicks, Shift and Ctrl (Command on macOS), and the arrow keys then work as each system's users expect. `SelectionMode::Single` allows one row, and `SelectionMode::Multiple` any number.

The editor shows the plant whose id is selected:

<!-- sample: src/bin/chapter-04.rs#chosen -->
```rust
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
```

### Sorting

A table shows which column it is sorted by, and sends `on_sort` when a header is pressed. It does not sort the rows itself: the application sorts its own data, as it knows how. Garden Planner keeps the sort in state and sorts the list:

<!-- sample: src/bin/chapter-04.rs#sort -->
```rust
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
```

Because rows are found by key, the selected plant stays selected when the list is sorted.

## What you have

A table of plants that sorts by name, kind or spacing, and an editor for the chosen plant. The program is [`chapter-04.rs`](../../examples/guide/src/bin/chapter-04.rs).

So far every change is permanent: a plant removed by mistake is gone. Next: [Commands, menus, shortcuts and undo](05-commands-and-undo.md).
