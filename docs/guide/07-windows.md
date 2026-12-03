# 7. Windows

In this chapter Garden Planner's two halves become *dock panels*. You can resize them, put them in tabs, move them to another side, or float them in windows of their own. The theme moves into a Settings window, which opens from the File menu and keeps the main window waiting until it closes. Both the panels' layout and the Settings window's place are kept between runs.

## Dock panels

Docking comes from `dovetail::docking`:

<!-- sample: src/bin/chapter-07.rs#imports -->
```rust
use dovetail::docking::{Axis, Dock, DockArea, DockLayout, Node, PanelInfo, TabStack};
```

A `Dock` holds the panels and their layout. Make it with `use_state`:

<!-- sample: src/bin/chapter-07.rs#dock -->
```rust
let dock = use_state(|| {
    let dock = Dock::new(
        vec![
            PanelInfo::new("plants", "Plants"),
            PanelInfo::new("details", "Details"),
        ],
        DockLayout::new(Node::split(
            Axis::Horizontal,
            vec![
                (0.45, Node::Tabs(TabStack::one("plants"))),
                (0.55, Node::Tabs(TabStack::one("details"))),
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
```

- **`PanelInfo::new(id, title)`** names each panel. The title is on its tab.
- **The layout** is plain data: here, a row split 45 to 55 between two tab stacks of one panel each. `Node::split` takes the shares and the nodes; `Node::Tabs` is a stack of tabs.
- **The last argument** makes a panel's content from its id.
- **`keep_in_file`** reads the layout from a file, if one was saved, and saves it whenever it changes, so the panels are where the user left them.

`DockArea` shows the panels. Give it the space to fill:

<!-- sample: src/bin/chapter-07.rs#area -->
```rust
let area: View = Element::new(ElementKind::Box)
    .style(Style {
        grow: 1.0,
        width: Length::Fill,
        height: Length::Fill,
        ..Style::default()
    })
    .children([ui! { DockArea { dock: dock } }])
    .into();
```

With the mouse, drag a tab to another stack, to a panel's side, or out of the window to float it. Drag the line between panels to resize them. With the keyboard, F6 and Shift+F6 move between panels, and Ctrl+Page Down and Ctrl+Page Up between tabs.

### Panels are built again

Dovetail builds a panel's content again whenever the panel moves, such as when it floats into a window of its own. Anything kept only in the content would be lost. So each panel is a component that reads all it needs from state it is given:

<!-- sample: src/bin/chapter-07.rs#parts -->
```rust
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
```

<!-- sample: src/bin/chapter-07.rs#panels -->
```rust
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
```

This is the rule from chapter 2 again: keep state in signals, not in views. Here it matters more, because views are built again more often. `Parts` holds handles, not data, so copying it into each panel is cheap, and both panels see the same document and selection.

## A window of its own

A `Window` is a component that opens a top-level window while it is shown, and closes it when it goes. Its children are what the window shows. Here, the Settings window is shown while `settings_open` is true:

<!-- sample: src/bin/chapter-07.rs#window -->
```rust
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
```

- **`modal: true`** blocks the main window until the Settings window closes, as a dialog does.
- **`on_close`** is called when the user closes the window from its title bar. The window stays until the component stops being shown, so set the state that shows it.
- **`resizable: false`** keeps it the size it is given.
- Its children see the components around the `Window`, so the settings take the same theme as the main window, and change it.

A command opens it, so it is in the File menu and command search, with the shortcut most applications use for settings:

<!-- sample: src/bin/chapter-07.rs#open -->
```rust
let settings_open = use_state(|| false);
```

<!-- sample: src/bin/chapter-07.rs#command -->
```rust
.define("app.settings", "Settings...", Some("Mod+,"), move || {
    p.settings_open.set(true)
})
```

The window's content is an ordinary component:

<!-- sample: src/bin/chapter-07.rs#settings -->
```rust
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
```

### Keeping a window's place

`SavedWindows` keeps windows' places, sizes and states, by name, in a file. A window given a `name` and the `saved` windows opens where it was last, fitted onto the monitors there are now, and saves its place when it moves:

<!-- sample: src/bin/chapter-07.rs#saved -->
```rust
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
```

Keep windows' places in `SavedWindows`, not in a file of your own: it knows about monitors that have gone, and about maximised and full-screen windows.

### Several main windows

Garden Planner has one main window, opened by `dovetail::run`. An application with several main windows, such as one window for each open document, uses `dovetail::run_windows` instead. Its root component returns a `Window` for each window, and the application ends when it returns none. The [multi-window example](../../examples/multi-window/src/main.rs) shows how, including full screen and bringing a window to the front with `bring_to_front`.

## What you have

Dock panels that can be resized, moved and floated, a Settings window that blocks the main window while it is open, and both kept between runs. The program is [`chapter-07.rs`](../../examples/guide/src/bin/chapter-07.rs).

Next: [A canvas](08-canvas.md), where Garden Planner draws a plan of the garden on the GPU.
