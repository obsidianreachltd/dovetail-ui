# 4. Controls and data views

In this chapter the list of plants becomes a table that sorts by any column, and whose rows can be dragged into an order of their own. The details panel becomes an editor. Each plant gains a kind, a spacing and whether it comes back each year, edited with a menu, a number field and a check box. A status bar counts the plants, and a picture shows in the details panel, beside a hint, while no plant is chosen.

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
| `TextField` | `value: String`, with a `placeholder` hint while it is empty | `on_change: String` |
| `Select` | `options: Vec<String>`, `selected: Option<usize>` | `on_change: usize` |
| `NumberField` | `value: f32`, with `min`, `max` and `step` | `on_change: f32` |
| `CheckBox` | `value: bool`, or a `CheckState` that can be mixed | `on_change: bool` |
| `Toggle` | `value: bool` | `on_change: bool` |
| `Slider` | `value: f32`, with `min` and `max` | `on_change: f32` |
| `Button` | `text` | `on_click: ()` |

Give every control a `label`. A screen reader reads it, and tests find the control by it.

The controls this chapter adds come from `dovetail::controls`:

<!-- sample: src/bin/chapter-04.rs#control-imports -->
```rust
use dovetail::controls::{CheckBox, NumberField, Select, StatusBar, Tooltip};
```

### Enabled or not

Most controls that can be used have `enabled`, which is `true` unless you say otherwise. `TextField` and `Toggle` do not have it yet. A control that is not enabled is greyed out, cannot take focus, and ignores the pointer. The Add button waits until there is a name to add:

<!-- sample: src/bin/chapter-04.rs#add-button -->
```rust
Button {
    text: "Add",
    kind: ButtonKind::Filled,
    icon: Some(icons::plus()),
    enabled: !name.get().trim().is_empty(),
    on_click: add,
}
```

Its `icon` is one of Dovetail's own, from `dovetail::image::icons`, shown before the text. [Pictures](#pictures) says more.

### Tooltips

`Tooltip` shows a short text while the pointer rests on what is inside it, after a moment, and while it has the keyboard's focus. The spacing field has one:

<!-- sample: src/bin/chapter-04.rs#tooltip -->
```rust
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
```

A tooltip only adds to a label. Put nothing in it that the user needs, as touch screens and some users never see it.

### A status bar

`StatusBar` lays out what is inside it in a row along the bottom of the window, in the theme's small text. Garden Planner's counts the plants, in place of the count above the list in chapter 3:

<!-- sample: src/bin/chapter-04.rs#status -->
```rust
StatusBar {
    Text { value: count_text(plants.get().len()) }
}
```

### Other controls

Most of these are in the [controls example](../../examples/controls/src/main.rs), with a self-test that uses them. `ProgressBar` is in the [themes example](../../examples/themes/src/main.rs), `Dialog` in the [images example](../../examples/images/src/main.rs), and both in chapter 8:

| Control | For | Its main properties |
|---|---|---|
| `RadioGroup` | one choice from a few, all in sight | `options`, `selected`, `on_change`, `across` to lay them out in a row |
| `Tabs` | pages, one in sight at a time | `tabs`, `selected`, `on_change`, and the chosen page as its children. A button at the end lists tabs that do not fit |
| `TabStrip` | a row of tabs that you draw yourself, with the same list | `tabs`, `titles`, `current`, `on_pick` |
| `Collapsible` | a section that opens and closes | `title`, `open`, `on_change`, and the section as its children |
| `Link` | text that does something when pressed | `text`, `on_click`. To open a web page, call `dovetail::open_url(url)`, which opens it in the user's browser |
| `ProgressBar` | how far long work has gone | `value`, from 0 to 1, or `None` while it is not known. [Chapter 8](08-canvas.md#long-work) shows one in a box with Cancel |
| `ToggleButton` | a button that stays pressed while it is on | `value`, `on_change`, `text` or `icon` |
| `ButtonGroup` | buttons side by side, one or more of them chosen | `buttons`, `selected`, `on_press` |
| `DateField`, `TimeField`, `ColourButton` | dates, times and colours | `value`, `on_change` |
| `Dialog` | a box over the window that asks or tells something | `title`, `message`, `buttons`, `on_cancel`. [Chapter 8](08-canvas.md#progress-and-dialogs) shows one |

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
```

Each control's callback calls `edit`, which finds the plant by its id and changes it. The list changes, so the table and the editor build again and show the new value.

## A table

`DataTable`, in `dovetail::data`, shows rows and columns. `SortOrder`, which says which way a column is sorted, is in `dovetail` itself, because a screen reader is told it too:

<!-- sample: src/bin/chapter-04.rs#imports -->
```rust
use dovetail::SortOrder;
use dovetail::data::{
    DataTable, RowState, RowsDropped, Selection, SelectionMode, Sort, TableColumn,
};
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
            // Rows can be dragged to put the plants in an order of their own.
            draggable: true,
            on_drop: Some(Callback::new(move |dropped: RowsDropped| {
                plants.update(|plants| move_plants(plants, &dropped.keys, dropped.at));
                sort.set(None);
            })),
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

### Other data views

`DataList` and `DataTree` work in the same way as the table, with a `selection` and a `text` for each row. A list takes a `key` for each row, as the table does. A tree's nodes are `ViewKey`s themselves:

- **`DataList`** is a list of rows: `count` rows, each made by `row`.
- **`DataTree`** is rows that open to show more rows. It asks `has_children` whether a node can open, and `nodes` for a node's children only when it opens, so a tree of files or a database loads what is in sight. An `Expansion`, made with `use_state` like a `Selection`, holds which nodes are open.
- **`PropertyGrid`** edits named values in sections, as the inspector of a design tool does. Each change goes through a `History`, which [chapter 5](05-commands-and-undo.md) introduces, so it can be undone.

The table, the list and the tree take a `row_height`. The default is the theme's. `RowHeight::Fixed` gives every row the same height, and `RowHeight::Measured` lets each row be as tall as its content, such as text over two lines. The [data example](../../examples/data/src/main.rs) shows each of these, with a hundred thousand rows.

### Selection

`Selection` holds which rows are selected, by key, and which row the keyboard is on. Make it with `use_state`, as with any state, and give it to the table. Clicks, Shift and Ctrl (Command on macOS), and the arrow keys then work as each system's users expect. `SelectionMode::Single` allows one row, and `SelectionMode::Multiple` any number. With `Multiple`, `selection.keys()` gives every selected row's key, in no particular order. Garden Planner allows one, so it reads only the first.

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

### Dragging rows

With `draggable: true`, rows can be dragged. Dragging a selected row drags every selected row, and dragging another drags only that one. A view with `on_drop` takes rows dropped on it, from itself or another view, and is told their keys and where they were dropped, as a `RowsDropped`. The table's last lines, in the sample above, let the user drag plants into an order of their own:

<!-- sample: src/bin/chapter-04.rs#drop -->
```rust
draggable: true,
on_drop: Some(Callback::new(move |dropped: RowsDropped| {
    plants.update(|plants| move_plants(plants, &dropped.keys, dropped.at));
    sort.set(None);
})),
```

The view shows where the rows would go, but moves nothing itself, as with sorting. `move_plants` moves them:

<!-- sample: src/bin/chapter-04.rs#move -->
```rust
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
```

The list is then in no column's order, so the sort is cleared, and the header shows no arrow.

## Pictures

Images and icons come from `dovetail::controls` and `dovetail::image`, and how an image fits its box from `dovetail` itself:

<!-- sample: src/bin/chapter-04.rs#image-imports -->
```rust
use dovetail::Fit;
use dovetail::controls::{Image, ImageSource};
use dovetail::image::icons;
```

### An image from the assets folder

Put an application's pictures in a folder called `assets`, beside `Cargo.toml`. `dovetail dev` watches it, so a changed picture shows at once. `include_bytes!` builds a file into the program, so the installed application needs no files beside it:

<!-- sample: src/bin/chapter-04.rs#seedling -->
```rust
/// A seedling, shown while no plant is chosen. The PNG is in the `assets`
/// folder, and `include_bytes!` builds it into the program. It is made
/// into an `Arc` once, so every `Image` that shows it shares one copy.
static SEEDLING: LazyLock<Arc<[u8]>> =
    LazyLock::new(|| Arc::from(&include_bytes!("../../assets/seedling.png")[..]));
```

`Image` shows a PNG, JPEG or GIF, from bytes or a file. It decodes it on another thread, once for all the images that show the same bytes, and shows a placeholder until then. The details panel shows the seedling while no plant is chosen:

<!-- sample: src/bin/chapter-04.rs#picture -->
```rust
Image {
    source: ImageSource::Bytes(SEEDLING.clone()),
    label: "",
    fit: Fit::Contain,
    width: Length::Fixed(64.0),
    height: Length::Fixed(64.0),
}
```

- **`width` and `height`** give its box. Without them it is its own size.
- **`fit`** says how it fills a box of another shape: `Fit::Contain`, the default, shows all of it; `Fit::Cover` fills the box and cuts off the rest; `Fit::Stretch` stretches it; and `Fit::None` keeps its own size.
- **`label`** names it for screen readers. An empty label marks it as decoration, as here: the text beside it says all there is to say.

Draw an image twice the size it shows at, and give `density: 2.0`, to keep it sharp on displays at 200%. The [images example](../../examples/images/src/main.rs) shows the rest, such as animations and large files.

### Icons

An icon is a small drawing that takes the colour of the text around it, so it follows the theme. `dovetail::image::icons` has Dovetail's own, such as `plus`, `undo`, `save` and `search`. A `Button` shows one before its text with `icon`, as the Add button does, and the `Icon` control shows one on its own, with a `size` and a `label`. [Chapter 5](05-commands-and-undo.md#icons) makes an icon from an SVG file of your own.

## What you have

A table of plants that sorts by name, kind or spacing and whose rows can be dragged, an editor for the chosen plant with a tooltip, a picture from the assets folder, and a status bar. The program is [`chapter-04.rs`](../../examples/guide/src/bin/chapter-04.rs).

So far every change is permanent: a plant removed by mistake is gone. Next: [Commands, menus, shortcuts and undo](05-commands-and-undo.md).
