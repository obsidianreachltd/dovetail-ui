# 5. Commands, menus, shortcuts and undo

In this chapter adding, duplicating and removing plants become *commands*. Each one appears in a menu and in command search, with a keyboard shortcut, Remove has a toolbar button, and Add a button beside the name field. Plants can be copied and pasted, a View menu has a ticked item and a choice, and the table has a menu of its own on a right-click. Every change to the plants goes through an undo history, so Undo and Redo work everywhere.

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
        .enabled_when("plant.remove", move || g.chosen().is_some())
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
        .define_toggle("view.status_bar", "Status bar", None, |_| {})
        .define_choice("view.cm", "units", "Centimetres", None, || {})
        .define_choice("view.inches", "units", "Inches", None, || {});
    // A toggle starts off, but the status bar starts shown.
    commands.set_on("view.status_bar", true);
    g.history
        .add_commands(commands)
        // Dovetail's own icons for Undo and Redo, and one of the planner's own.
        .with_icon("edit.undo", icons::undo())
        .with_icon("edit.redo", icons::redo())
        .with_icon("plant.remove", remove_icon())
        .with_icon("plant.add", icons::plus())
}
```

- **`define(id, name, shortcut, action)`** adds a command. Ids are short, dotted and unique, such as `plant.remove`.
- **Shortcuts** are written as text. `Mod` is Ctrl on Windows and Linux and Command on macOS, so `Mod+D` is the shortcut each system's users expect. Named keys, such as `Delete`, `Enter` and `F2`, work too.
- **`enabled_when(id, test)`** says when a command can run. Menus grey it out, buttons are disabled, and its shortcut does nothing when the test is false. Dovetail runs the test again whenever state it reads changes.

`Garden` is a small `Copy` struct that holds the signals the commands change, so one value can be moved into every closure. `chosen` gives the id of the chosen plant, if there is one, and `add` adds a plant as a step that can be undone, with `change_plants` from [Undo](#undo) below:

<!-- sample: src/bin/chapter-05.rs#garden -->
```rust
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
```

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
            if commands.is_on("view.status_bar") == Some(true) {
                StatusBar {
                    Text { value: count_text(garden.plants.get().len()) }
                }
            }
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

A menu can hold another menu, with `submenu`: `Menu::new("View").submenu(Menu::new("Units").command("view.cm").command("view.inches"))`. It opens beside its item when the pointer rests there, or with a click. With the keyboard, Right or Enter opens it, and Left or Escape closes it. A submenu takes the same items as any menu, so it can hold others. In a context menu, use `MenuItem::Submenu`.

A key pressed in a focused text field goes to the field first, so typing a name with Delete in it does not remove the plant.

### Icons

A command can have an icon, which its toolbar buttons, menu items and search results show. Give it one with `with_icon`, after the command is defined. Undo and Redo are defined by `add_commands`, so their icons come after it:

<!-- sample: src/bin/chapter-05.rs#icons -->
```rust
// Dovetail's own icons for Undo and Redo, and one of the planner's own.
.with_icon("edit.undo", icons::undo())
.with_icon("edit.redo", icons::redo())
.with_icon("plant.remove", remove_icon())
.with_icon("plant.add", icons::plus())
```

- **Dovetail's own icons** are in `dovetail::image::icons`, such as `undo`, `save`, `search` and `plus`. `icons::ALL` lists them all by name.
- **Your own icons** are SVG files. `Icon::from_svg` reads one from its text, and `include_str!` puts the file's text in the program, so there is no file to find when it runs:

<!-- sample: src/bin/chapter-05.rs#remove-icon -->
```rust
/// The icon for Remove plant, a pot with a minus, from an SVG file beside
/// the program.
fn remove_icon() -> Icon {
    Icon::from_svg(include_str!("remove.svg")).expect("remove.svg is a valid icon")
}
```

The file is an ordinary SVG, drawn on a 24-pixel grid as Dovetail's own icons are:

<!-- sample: src/bin/remove.svg -->
```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M5 10h14l-2 10H7z"/>
  <path d="M12 10V7"/>
  <path d="M12 7c0-2.5 1.5-4 4.5-4 0 2.5-1.5 4-4.5 4z"/>
  <path d="M9.5 15h5"/>
</svg>
```

- **Colour:** `currentColor` draws the icon in the colour of the text around it, so it follows the theme and greys out with a disabled button. An icon that paints with two or more colours of its own keeps them.
- **What is read:** `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon` and `g`, with fills, strokes, opacity and `transform`. Gradients, text, filters, masks, `use` and style sheets are not. Most icon sets keep to this; `from_svg` gives an error for a file it cannot read at all.
- **Right to left:** an icon that points a way, as an arrow does, is marked with `.pointing(true)`, so it is flipped when the layout runs from the right ([chapter 9](09-accessibility-and-localisation.md)). Dovetail's own icons that point are marked already.

Icons are not only for commands. `Button` takes an `icon` to show before its text, and `IconButton` shows an icon alone, with its `label` as a tooltip. `CommandButton { icon_only: true, .. }` makes a toolbar button that shows only the command's icon.

## The clipboard

Copy plant and Paste plant put a plant on the system's clipboard and take one off it. The clipboard holds text, from `dovetail`, as do the context menu's parts, from `dovetail::commands`:

<!-- sample: src/bin/chapter-05.rs#more-imports -->
```rust
use dovetail::commands::{ContextMenu, MenuItem};
use dovetail::{clipboard_text, set_clipboard_text};
```

- **`set_clipboard_text(text)`** puts text on the clipboard. It gives an error when the clipboard cannot be used, as on a server with no desktop.
- **`clipboard_text()`** gives the text on the clipboard, or `None`.

A plant goes on the clipboard as a line of text, with its fields between tabs. Other programs can then read it: pasted into a spreadsheet, it is a row. Pasting reads any text, so a plant's name copied from a web page becomes a new plant:

<!-- sample: src/bin/chapter-05.rs#clipboard -->
```rust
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
```

The commands are like any others, with the usual shortcuts:

<!-- sample: src/bin/chapter-05.rs#clipboard-commands -->
```rust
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
```

Ctrl+C and Ctrl+V (Command on macOS) still copy and paste text in a text field. A key goes to the focused text field first, as [above](#menus-toolbars-and-search) explains, so the commands run only when the field does not use the key.

## Ticks and choices

Some commands are a setting rather than an action. `define_toggle` makes a command that is on or off, shown with a tick in a menu and as a pressed button on a toolbar. `define_choice` makes one of a group, of which one is on, shown with a dot. Running one changes its state, and then calls its closure:

<!-- sample: src/bin/chapter-05.rs#view-commands -->
```rust
    .define_toggle("view.status_bar", "Status bar", None, |_| {})
    .define_choice("view.cm", "units", "Centimetres", None, || {})
    .define_choice("view.inches", "units", "Inches", None, || {});
// A toggle starts off, but the status bar starts shown.
commands.set_on("view.status_bar", true);
```

A toggle starts off, and the first choice of a group starts on. `set_on` changes one without running it. The View menu shows them like any other command:

<!-- sample: src/bin/chapter-05.rs#view-menu -->
```rust
Menu::new("View")
    .command("view.status_bar")
    .separator()
    .command("view.cm")
    .command("view.inches"),
```

Their closures here do nothing, because the commands keep their own state, and the window reads it. `is_on(id)` says whether a toggle or choice is on, and `chosen(group)` gives the id of the choice that is on. Both are read like signals, so a view that reads them is built again when they change. The status bar shows only while it is ticked:

<!-- sample: src/bin/chapter-05.rs#status-toggle -->
```rust
if commands.is_on("view.status_bar") == Some(true) {
    StatusBar {
        Text { value: count_text(garden.plants.get().len()) }
    }
}
```

The table takes `inches: commands.chosen("units").as_deref() == Some("view.inches")`, and shows each spacing with:

<!-- sample: src/bin/chapter-05.rs#spacing-text -->
```rust
/// A spacing as the table shows it: in centimetres, or in inches when the
/// View menu says so.
fn spacing_text(cm: f32, inches: bool) -> String {
    if inches {
        format!("{:.1} in", cm / 2.54)
    } else {
        format!("{cm} cm")
    }
}
```

## A context menu

`ContextMenu` gives what is inside it a menu of commands, opened by a right-click where the pointer is, or by the Menu key or Shift+F10 below the focused element. Its items are the same as a menu bar's: commands, by id, separators, and submenus. The table has one:

<!-- sample: src/bin/chapter-05.rs#context-menu -->
```rust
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
```

The menu's commands act on the chosen plant. A right-click on a row chooses it first, unless it is chosen already, so the menu acts on the row under the pointer, or on all the rows chosen with it.

## Shortcuts the user changes

Users can give a command a shortcut of their own. `commands.set_shortcut(id, Some(shortcut))` changes one, and refuses a shortcut another command has, saying which. `reset_shortcut(id)` gives back the one it was defined with. [Chapter 7](07-windows.md#shortcuts-of-your-own) puts this in Garden Planner's settings window.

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

Every change to the plants goes through `change_plants`: adding, duplicating and removing, moving rows in the table, and every edit in the editor. The editor no longer has a Remove button of its own, as chapter 4's had: the Remove plant command does that, from the toolbar, the Edit menu and the Delete key, so `danger` from chapter 3 goes too.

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
```

### Changes that undo together

Typing a name sends a change for each letter. Undoing them one letter at a time would be tiresome, so the name's changes are joined: `apply_joined` adds a change to the last one when both have the same key and nothing else happened between them. Each plant's name has its own key, `name 7` for the plant with id 7, so typing "Tomatoes" undoes in one step, back to whatever was there before.

The key keeps changes apart that should be apart: typing in one plant's name, then another's, gives two steps.

### Keeping it simple

Keeping a copy of the whole list for each change is simple and always right. It is fine for lists of thousands of plants. For very large data, write `redo` and `undo` to change only what changed, as the [drawing example](../../examples/drawing/src/main.rs) does when it adds one shape.

In the next chapter the plants move into a `Document`, which keeps its history for you.

## What you have

Commands for adding, duplicating and removing plants, in a menu bar, a toolbar and command search, with shortcuts and icons, and Undo and Redo for every change. The program is [`chapter-05.rs`](../../examples/guide/src/bin/chapter-05.rs), with its icon in [`remove.svg`](../../examples/guide/src/bin/remove.svg).

Next: [Documents](06-documents.md), where gardens are saved to files and opened again.
