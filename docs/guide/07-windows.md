# 7. Windows

In this chapter Garden Planner's two halves become *dock panels*. You can resize them, put them in tabs, move them to another side, or float them in windows of their own. The theme moves into a Settings window, which opens from the File menu and keeps the main window waiting until it closes. There the user can change the commands' shortcuts too. The panels' layout, the Settings window's place, the theme and the shortcuts are all kept between runs.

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
- **The layout** is plain data: here, a row split 45 to 55 between two tab stacks of one panel each. `Node::split` takes the shares and the nodes; `Node::Tabs` is a stack of tabs. When a stack has more tabs than fit, a button at the end of its bar lists the hidden ones.
- **The last argument** makes a panel's content from its id.
- **`keep_in_file`** reads the layout from a file, if one was saved, and saves it whenever it changes, so the panels are where the user left them.

`DockArea` shows the panels. Give it the space to fill:

<!-- sample: src/bin/chapter-07.rs#area -->
```rust
let area: View = Element::new(ElementKind::Box)
    .style(Style {
        grow: 1.0,
        width: Length::Fill,
        ..Style::default()
    })
    .children([ui! { DockArea { dock: dock } }])
    // Gardens dropped from the file manager open, the first of them.
    .on_drop(DropHandler::new(move |e| {
        let Some(files) = e.data.get::<DroppedFiles>() else {
            return false;
        };
        let garden = files
            .0
            .iter()
            .find(|f| f.extension().is_some_and(|x| x == "garden"))
            .cloned();
        if let (DropKind::Drop, Some(path)) = (e.kind, &garden) {
            doc.file().open_file(path.clone());
        }
        garden.is_some()
    }))
    .into();
```

`grow: 1.0` gives it the height left over once the menu bar, the toolbar and chapter 4's status bar have theirs, as the body did in chapter 3.

With the mouse, drag a tab to another stack or to a panel's side. A tab dragged out of its tab bar floats in a window of its own, which follows the pointer: let it go over a panel to add it to that panel's tabs, near a panel's edge to dock it beside it, or outside the window to leave it floating. Escape puts it back. A tab's menu, opened with a right-click or Shift+F10, floats it or docks it again. Drag the line between panels to resize them. With the keyboard, F6 and Shift+F6 move between panels, and Ctrl+Page Down and Ctrl+Page Up between tabs.

### Panels that come and go

Garden Planner's panels are always there. An application that opens a panel for each document or sheet changes them while it runs: `dock.add_panel(PanelInfo::new(id, title), place)` adds one and shows it, and `dock.remove_panel(id)` takes it out. The other panels stay where they are. Both say whether they did anything, so opening something that is already open can go to it with `dock.focus_panel(id)` instead.

To let the user close a panel from its tab, make it with `PanelInfo::new(id, title).closable(true)`, and say what closing does with `dock.on_close_panel(move |id| ..)`. Its tab then has a close button, closes with a middle click, and has Close in its menu. The dock only asks: the panel stays until your handler calls `dock.remove_panel(id)`, so you can ask about unsaved work first. Closing a floating window does not close its panels: they go back to the main window.

A saved layout gives back the places only of panels the dock has when the layout is read. To bring back what was open in the last run, keep the list of open panels in `Settings`, and give them to `Dock::new` before `keep_in_file`.

### Panels are built again

Dovetail builds a panel's content again whenever the panel moves, such as when it floats into a window of its own. Anything kept only in the content would be lost. So each panel is a component that reads all it needs from state it is given. Chapter 6's `Parts` grows to hold it all, and each panel is given a copy:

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
    /// A message for the status bar, such as where the garden was
    /// exported.
    note: Signal<Option<String>>,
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
                    doc: doc,
                    selection: selection,
                    sort: sort,
                    inches: commands.chosen("units").as_deref() == Some("view.inches"),
                }
            }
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
    })
}
```

`padded`, not shown, puts the theme's spacing round a view and fills the panel with it, as chapter 3's `panel` does without the title.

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
                if commands.is_on("view.status_bar") == Some(true) {
                    StatusBar {
                        Text { value: count_text(doc.read(|g| g.plants.len())) }
                        Text { value: parts.note.get().unwrap_or_default() }
                    }
                }
            }
            CommandSearch { commands: commands }
            { report }
        }
        if settings_open.get() {
            Window {
                title: "Settings",
                name: "settings",
                saved: saved.clone(),
                size: (420.0, 300.0),
                resizable: false,
                modal: true,
                on_close: move |()| settings_open.set(false),
                Settings {
                    commands: commands,
                    kept: kept,
                    on_done: move |()| settings_open.set(false),
                }
            }
        }
    }
}
```

- **`{ report }`** is the report of a crash from [chapter 6](06-documents.md#showing-the-report).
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
});
```

The window's content is an ordinary component:

<!-- sample: src/bin/chapter-07.rs#settings -->
```rust
/// The settings window's content: the theme, and the commands'
/// shortcuts. Each change is kept at once.
#[component]
fn Settings(commands: Commands, kept: dovetail::Settings, on_done: Callback<()>) -> View {
    let ThemeChoice(mode) = use_context().expect("App provides the theme choice");
    padded(ui! {
        Column {
            gap: 12.0,
            Select {
                options: MODES.iter().map(|(name, _)| name.to_string()).collect(),
                bind: dovetail::Binding::index_in(mode, MODES.map(|(_, m)| m)),
                label: "Theme",
                width: 160.0,
            }
            ShortcutEditor { commands: commands, kept: kept }
            Button { text: "Done", kind: ButtonKind::Filled, on_click: on_done }
        }
    })
}
```

It reads the theme choice from context, as `Planner` did in [chapter 3](03-layout-text-and-theming.md#sharing-state-with-context). The window's content is built in a window of its own, but it sees the context and the theme of the component that declares the `Window`, so the menu here changes the main window's theme too. The choice is now kept between runs, as the next section shows, so `ThemeChoice` holds a `Setting<ThemeMode>` rather than a signal of an index.

### Settings that last

Until now the theme was lost when Garden Planner closed. Dovetail keeps an application's settings with `Settings`: named values in a text file, read when the application starts and written whenever one changes. Garden Planner keeps the theme, and the shortcuts the user changed, which the next section adds. `kept_settings` keeps them in `settings.txt`, in the application's own folder that `app_settings_dir` gives, next to the recent files and the windows' places:

<!-- sample: src/bin/chapter-07.rs#kept -->
```rust
/// The settings the user chose, kept in `settings.txt` in `dir`, such as
/// `theme = dark` or `shortcut.plant.add = Mod+Shift+G`. With no folder,
/// as in a test that gives none, they last only while it runs.
fn kept_settings(dir: Option<&Path>) -> dovetail::Settings {
    let kept = dovetail::Settings::new();
    if let Some(dir) = dir
        && let Err(e) = kept.keep_in_file(dir.join("settings.txt"))
    {
        eprintln!("garden: some settings could not be read: {e}");
    }
    kept
}
```

- **The file is plain text,** so a person can read and mend it: a version line, then a line for each setting, in order of name:

  ```text
  dovetail-settings 1
  shortcut.plant.add = Mod+Shift+G
  theme = dark
  ```

- **A line that is wrong is skipped,** and the others are kept. `keep_in_file` returns an error that says which lines were wrong.
- **It is written safely:** a fresh file replaces the old one, so a crash while writing never leaves half a file. The changes made while one event is handled are written together, and a change still waiting is written when the window closes.
- **With no folder,** as in a test that gives none, the settings last only while Garden Planner runs.
- **`Settings` is a small handle,** like a signal, that can be copied into closures. Make it while a component builds, with `use_state`. A test may make one with no component, to read and set values. The settings window's component is called `Settings` too, so Garden Planner writes the type as `dovetail::Settings`.

`App` makes them once, before the theme is made, so the window opens in the theme chosen last time. It passes `kept` to `Planner`, which gives it to the settings window:

<!-- sample: src/bin/chapter-07.rs#kept-read -->
```rust
let kept = use_state(|| kept_settings(settings.as_deref())).get();
let mode = kept.setting("theme", ThemeMode::System);
```

`setting` gives a handle to one value, with a default for when nothing is kept. Its `get` gives the value, and its `set` keeps a new one. A value is kept as text, so its type needs `Display` and `FromStr`: `ThemeMode` is written as `system`, `light` or `dark`. A component that reads a setting while it builds is built again when that setting changes, and not when another does. So the theme's `Select`, in the `Settings` sample above, keeps the choice just by setting it, and the window takes the new theme.

That `Select` sets the setting itself, through `bind`. `CheckBox`, `Toggle`, `TextField` and `Select` each take a signal or a setting as `bind`, show its value, and set it when the user changes it, so they need no `value` and `on_change`. A `Select` chooses a place in its options, so `Binding::index_in(mode, values)` binds the theme mode through its place among the modes, in the options' order.

Not everything an application keeps is a document or a setting. A list of recent searches, or a cache of thumbnails, goes in a file of its own in the same folder, which `settings_dir` gives, as the recent files of [chapter 6](06-documents.md#recent-files) do. Write it with `dovetail::write_whole`, which replaces the file safely as `Settings` does, so a crash never leaves half of it.

### Shortcuts of your own

Users change shortcuts to suit their hands, or to free one for another program. The settings window has a part for it: choose a command, type a shortcut, and press **Set** or **Reset**. It needs `Shortcut`, to read what is typed, and `ShortcutConflict`. The field's `placeholder` shows an example of what to type while it is empty:

<!-- sample: src/bin/chapter-07.rs#shortcut-imports -->
```rust
use dovetail::commands::{Shortcut, ShortcutConflict};
```

<!-- sample: src/bin/chapter-07.rs#shortcuts -->
```rust
/// Chooses a command and changes its shortcut.
#[component]
fn ShortcutEditor(commands: Commands, kept: dovetail::Settings) -> View {
    let chosen = use_state(|| 0usize);
    let typed = use_state(String::new);
    let problem = use_state(|| None::<String>);
    let list = commands.list();
    let command = list.get(chosen.get()).cloned();
    let id = command.as_ref().map_or(String::new(), |c| c.id.clone());
    let now = match command.and_then(|c| c.shortcut) {
        Some(shortcut) => shortcut.to_string(),
        None => "none".to_string(),
    };
    // Says which command has a shortcut, by the name the menus show.
    let taken = move |c: ShortcutConflict| {
        let name = commands
            .info(&c.held_by)
            .map_or(c.held_by.clone(), |i| i.name);
        format!("{} is already the shortcut for {name}", c.shortcut)
    };
    let set_id = id.clone();
    let set = move |_| {
        let shortcut = match Shortcut::parse(&typed.get()) {
            Ok(shortcut) => shortcut,
            Err(e) => return problem.set(Some(e.to_string())),
        };
        // Kept as text that every system reads, however it was typed.
        let keys = shortcut.portable();
        match commands.set_shortcut(&set_id, Some(shortcut)) {
            Ok(()) => {
                kept.set(&format!("shortcut.{set_id}"), keys);
                typed.set(String::new());
                problem.set(None);
            }
            // Another command has it.
            Err(conflict) => problem.set(Some(taken(conflict))),
        }
    };
    let reset = move |_| match commands.reset_shortcut(&id) {
        Ok(()) => {
            kept.remove(&format!("shortcut.{id}"));
            problem.set(None);
        }
        Err(conflict) => problem.set(Some(taken(conflict))),
    };
    ui! {
        Column {
            gap: 8.0,
            Select {
                options: list.iter().map(|c| c.name.clone()).collect(),
                selected: Some(chosen.get()),
                label: "Command",
                width: 220.0,
                on_change: move |i| {
                    chosen.set(i);
                    typed.set(String::new());
                    problem.set(None);
                },
            }
            Text { value: format!("Shortcut: {now}") }
            Row {
                gap: 8.0,
                TextField {
                    value: typed.get(),
                    label: "New shortcut",
                    placeholder: "Mod+Shift+G",
                    width: 140.0,
                    on_change: move |text: String| typed.set(text),
                }
                Button { text: "Set", on_click: set }
                Button { text: "Reset", on_click: reset }
            }
            Text { value: problem.get().unwrap_or_default() }
        }
    }
}
```

- **`commands.list()`** gives every command, in the order they were defined, with its name and its shortcut now.
- **`Shortcut::parse`** reads text such as `Mod+Shift+G`, as `define` does. `Mod` is Command on macOS and Ctrl elsewhere, and it also reads `Ctrl`, `Cmd` and lower case.
- **`portable`** writes a shortcut back as text that every system reads, such as `Mod+Shift+G`, however it was typed. Garden Planner keeps that, as `shortcut.` and the command's id, and **Reset** takes it away with `remove`. A shortcut is *shown* the way the system writes it, such as `Ctrl+Shift+G` on Windows and `⇧⌘G` on macOS, which `parse` does not read.
- **`set_shortcut`** gives the command the shortcut. It refuses one another command has, and returns a `ShortcutConflict` naming both. Nothing changes then.
- **`reset_shortcut`** gives it back the shortcut it was defined with. That can clash too, if another command took it meanwhile.

The change works at once, and the menus and command search show the new shortcut. It is kept with the theme, and given back when Garden Planner starts again, just after the commands are defined. `names` lists the kept names that start with `shortcut.`, and `get` reads each one as a `Shortcut`:

<!-- sample: src/bin/chapter-07.rs#apply-shortcuts -->
```rust
// The shortcuts the user gave commands in an earlier run, each kept as
// `shortcut.` and the command's id.
use_state(|| {
    for name in kept.names("shortcut.") {
        let id = name.trim_start_matches("shortcut.");
        if let Some(shortcut) = kept.get::<Shortcut>(&name) {
            let _ = commands.set_shortcut(id, Some(shortcut));
        }
    }
});
```

A shortcut kept from an earlier run can clash with one a newer version defines. Then `set_shortcut` refuses it, and the command keeps its own. `commands.conflicts()` lists the opposite case: shortcuts that commands were defined with but could not have, because another command had them first.

### The main window

Until now `dovetail::run` opened Garden Planner's main window, with only a title. The system chose its size and place, and did not keep them. Now the main window is a `Window` too, at a size of its own, with a smallest size, and where it was last time. The sample leaves out the `SavedWindows` it makes, shown [below](#keeping-a-windows-place):

<!-- sample: src/bin/chapter-07.rs#main-window -->
```rust
/// Garden Planner's main window, at a size of its own, and where it was
/// last time.
#[component]
fn MainWindow(settings: Option<PathBuf>) -> View {
    // The settings window keeps its place in the same file.
    provide_context(saved.clone());
    let open = use_state(|| true);
    if !open.get() {
        return View::Empty;
    }
    ui! {
        Window {
            title: "Garden Planner",
            name: "main",
            saved: saved,
            size: (900.0, 600.0),
            min_size: (640.0, 420.0),
            on_close: move |()| open.set(false),
            App { settings: settings }
        }
    }
}
```

- **`size`** is its size when it first opens.
- **`min_size`** and **`max_size`** limit what the user can resize it to. `limits` sets both, with whether it can be resized, in one `WindowLimits`.
- **`on_close`** sets the state that shows it, as for the Settings window. `MainWindow` returns no window then, and the window goes.
- **`App`** is unchanged inside it, so a test can still show `App` in a window of the test's own.

`main` starts it with `dovetail::run_windows` in place of `run`. Its root component returns the application's windows, here just one:

<!-- sample: src/bin/chapter-07.rs#run -->
```rust
let settings = dovetail::app_settings_dir();
if let Err(error) = dovetail::run_windows(ui! { MainWindow { settings: settings } }) {
    eprintln!("{error}");
    std::process::exit(1);
}
```

`DocumentFrame` still asks about unsaved changes when the window is closed. When the user answers, it closes the window through `on_close`, as the window's close button would.

### Keeping a window's place

`SavedWindows` keeps windows' places, sizes and states, by name, in a file. A window given a `name` and the `saved` windows opens where it was last, fitted onto the monitors there are now, and saves its place when it moves. `MainWindow` makes it:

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

It gives it to the components inside with `provide_context`, so the Settings window, deep inside `Planner`, keeps its place in the same file:

<!-- sample: src/bin/chapter-07.rs#use-saved -->
```rust
// The windows' places, which `MainWindow` keeps, or none in a test that
// shows `App` on its own.
let saved = use_context::<SavedWindows>().unwrap_or_default();
```

Keep windows' places in `SavedWindows`, not in a file of your own: it knows about monitors that have gone, and about maximised and full-screen windows.

### Several main windows

An application with several main windows, such as one window for each open document, uses `run_windows` in the same way. Its root component returns a `Window` for each.

When the last window closes, what happens depends on the system, as users expect:

- **On Windows and Linux** the application ends.
- **On macOS** it keeps running until the user quits it. A click on its Dock icon builds the root component again, which opens its windows again.

`ExitPolicy` names the two. To choose one on every system, start with `dovetail::desktop::run_windows_with(root, policy)`.

Quitting on macOS, from the application's menu, from the Dock or by logging out, asks about unsaved changes in every window first. Nothing closes until every window agrees, so **Cancel** keeps them all. `DocumentFrame` does this for you.

Garden Planner keeps the default. On macOS it keeps running after its window closes, and a click on its Dock icon opens a new one.

The [multi-window example](../../examples/multi-window/src/main.rs) shows windows for documents, full screen, and bringing a window to the front with `bring_to_front`.

## What you have

Dock panels that can be resized, moved and floated, and a Settings window that blocks the main window while it is open, where the user chooses the theme and the shortcuts. All of it is kept between runs. The program is [`chapter-07.rs`](../../examples/guide/src/bin/chapter-07.rs).

Next: [A canvas](08-canvas.md), where Garden Planner draws a plan of the garden on the GPU.
