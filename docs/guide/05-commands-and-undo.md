# 5. Commands, menus, shortcuts and undo

In this chapter adding, duplicating and removing plants become *commands*. Each one appears in a menu, on a toolbar button and in command search, with a keyboard shortcut. Every change to the plants goes through an undo history, so Undo and Redo work everywhere.

## Commands

A command is one thing the user can do, with an id, a name and perhaps a shortcut. You define it once in `Commands`, from `dovetail::commands`:

<!-- sample: src/bin/chapter-05.rs#imports -->
```rust
use dovetail::commands::{
    CommandButton, CommandScope, CommandSearch, Commands, History, Menu, MenuBar, Toolbar,
};
```

<!-- sample: src/bin/chapter-05.rs#commands -->
```rust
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
```

- **`define(id, name, shortcut, action)`** adds a command. Ids are short, dotted and unique, such as `plant.remove`.
- **Shortcuts** are written as text. `Mod` is Ctrl on Windows and Linux and Command on macOS, so `Mod+D` is the shortcut each system's users expect. Named keys, such as `Delete`, `Enter` and `F2`, work too.
- **`enabled_when(id, test)`** says when a command can run. Menus grey it out, buttons are disabled, and its shortcut does nothing when the test is false. Dovetail runs the test again whenever state it reads changes.

`Garden` is a small `Copy` struct that holds the signals the commands change, so one value can be moved into every closure. `g.chosen()` gives the id of the chosen plant, if there is one.

Make `Commands` with `use_state`, as with other state, so it is made once:

<!-- sample: src/bin/chapter-05.rs#state -->
```rust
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
```

## Menus, toolbars and search

Anything that runs a command takes the `Commands` and the command's id. It shows the command's name and shortcut, and follows whether it is enabled:

<!-- sample: src/bin/chapter-05.rs#menus -->
```rust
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
```

- **`MenuBar`** shows the menus. On macOS they go in the system's menu bar at the top of the screen, and nothing is drawn in the window. Elsewhere they are drawn along the top of the window, and F10 opens the first one.
- **`Toolbar`** lays out buttons and other controls in a row. **`CommandButton`** is a button that runs a command.
- **`CommandSearch`** opens with Ctrl+Shift+P (Command+Shift+P on macOS) and finds any command by typing part of its name.
- **`CommandScope`** makes the commands' shortcuts work anywhere inside it. Put it around everything that should have them.

`ContextMenu`, for a menu that opens with a right-click, takes the same items as a menu.

A key pressed in a focused text field goes to the field first, so typing a name with Delete in it does not remove the plant.

## Undo

`History` keeps a list of changes that can be undone. A change is a pair of closures, one that does it and one that takes it back:

```text
history.apply("Remove plant", redo, undo)
```

`apply` runs `redo` straight away, and keeps both. Undo runs the last change's `undo`, and Redo runs its `redo` again. `history.add_commands(commands)` adds `edit.undo` and `edit.redo`, with the usual shortcuts on each system, enabled only when there is something to undo or redo.

The simplest way to write the two closures is to keep the whole list from before and after the change:

<!-- sample: src/bin/chapter-05.rs#change -->
```rust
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
```

Every change to the plants goes through `change_plants`: adding, duplicating and removing, and every edit in the editor:

<!-- sample: src/bin/chapter-05.rs#editor -->
```rust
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
                checked: plant.perennial,
                label: "Comes back each year",
                on_change: move |on| edit("Change perennial", None, &|p| p.perennial = on),
            }
        }
    }
}
```

### Changes that undo together

Typing a name sends a change for each letter. Undoing them one letter at a time would be tiresome, so the name's changes are joined: `apply_joined` adds a change to the last one when both have the same key and nothing else happened between them. Each plant's name has its own key, `name 7` for the plant with id 7, so typing "Tomatoes" undoes in one step, back to whatever was there before.

The key keeps changes apart that should be apart: typing in one plant's name, then another's, gives two steps.

### Keeping it simple

Keeping a copy of the whole list for each change is simple and always right. It is fine for lists of thousands of plants. For very large data, write `redo` and `undo` to change only what changed, as the [drawing example](../../examples/drawing/src/main.rs) does when it adds one shape.

In the next chapter the plants move into a `Document`, which keeps its history for you.

## What you have

Commands for adding, duplicating and removing plants, in a menu bar, a toolbar and command search, with shortcuts, and Undo and Redo for every change. The program is [`chapter-05.rs`](../../examples/guide/src/bin/chapter-05.rs).

Next: [Documents](06-documents.md), where gardens are saved to files and opened again.
