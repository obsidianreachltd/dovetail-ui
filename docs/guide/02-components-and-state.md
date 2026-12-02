# 2. Components and state

In this chapter the counter becomes Garden Planner's first form: a list of plants, a field to type a new one's name, and a button on each plant to take it away. On the way you meet the four ideas the rest of Dovetail is built on: components, `ui!`, state and events.

## Components

A *component* is a function that returns a `View`, marked with `#[component]`. A `View` is a description of what to show: some text, a button, a column of other views. Dovetail calls the function to *build* the component, and shows the view it returns.

Here is a component that shows one plant, with a button to take it away:

<!-- sample: src/bin/chapter-02.rs#row -->
```rust
/// One plant in the list, with a button that takes it away.
#[component]
fn PlantRow(#[prop(into)] name: String, on_remove: Callback<()>) -> View {
    ui! {
        Row {
            Text { value: name }
            Button { text: "Remove", on_click: move |_| on_remove.call(()) }
        }
    }
}
```

The function's parameters are the component's *properties*, which whoever uses it must give:

- **`name`** is the plant's name. `#[prop(into)]` lets the caller give anything that turns into a `String`, such as a `&str`.
- **`on_remove`** is a `Callback<()>`, an event the component sends. The caller gives a closure, and the component calls it with `on_remove.call(())`.

A property can also have a default, with `#[prop(default)]` or `#[prop(default = ...)]`, and then the caller may leave it out.

Component names start with a capital letter, as types do, because `ui!` uses them like types.

## Describing views with `ui!`

`ui!` describes a tree of components:

<!-- sample: src/bin/chapter-02.rs#view -->
```rust
ui! {
    Column {
        Text {
            value: plants.map(|plants| count_text(plants.len())),
            size: Some(24.0),
        }

        Row {
            TextField {
                value: name.get(),
                label: "Plant name",
                on_change: move |text| name.set(text),
            }
            Button { text: "Add", on_click: add }
        }

        { View::fragment(rows) }
    }
}
```

- **A component** is its name and braces: `Text { ... }`.
- **Inside the braces**, `name: value` gives a property. The other entries are its *children*, which `Column` and `Row` place one after another.
- **`{ ... }`** puts any Rust expression that makes a `View` among the children. Here `View::fragment(rows)` puts in every row at once.

`Column`, `Row`, `Text`, `Button` and `TextField` come from `dovetail::prelude`. They are components too, written in the same way as `PlantRow`.

## State

A component's function runs again each time it is built, so its local variables do not last. Anything that must last goes in *state*, made with `use_state`:

<!-- sample: src/bin/chapter-02.rs#state -->
```rust
let plants = use_state(Vec::<Plant>::new);
let name = use_state(String::new);
```

The first time `App` builds, `use_state` runs the closure to make the first value. On every later build, it gives back the same state, with whatever is in it now. What it gives is a `Signal`, a handle to the value:

| Call | What it does |
|---|---|
| `plants.get()` | A copy of the value. |
| `plants.map(\|p\| ...)` | Reads the value without copying it, and gives what the closure returns. |
| `plants.set(value)` | Replaces the value. |
| `plants.update(\|p\| ...)` | Changes the value where it is. |

A `Signal` is `Copy`, so it can be moved into as many closures as need it.

Two rules keep state working:

- **Call `use_state` the same way on every build:** at the top of the component, not inside an `if` or a loop. Dovetail matches each call to its state by its order.
- **Make state while the component builds,** with `use_state`, not elsewhere. That includes Dovetail's own objects, such as the `Commands` and `Document` of later chapters.

### Plants

A plant is an ordinary Rust type:

<!-- sample: src/bin/chapter-02.rs#plant -->
```rust
/// A plant in the garden.
#[derive(Clone, Debug, PartialEq)]
struct Plant {
    name: String,
}
```

State can hold any type. Values that `get` gives must be `Clone`, and values a component compares, such as properties, must be `PartialEq`.

## Events

Buttons, fields and your own components send events through callbacks. Here, pressing "Add" adds the name in the field to the list, then empties the field:

<!-- sample: src/bin/chapter-02.rs#add -->
```rust
let add = move |_| {
    let new = name.get().trim().to_string();
    if !new.is_empty() {
        plants.update(|plants| plants.push(Plant { name: new }));
        name.set(String::new());
    }
};
```

The closure takes the event's value, which is `()` for a button, and changes state. It does not change what is shown itself. Instead:

1. **The state changes.** `plants.update` adds a plant, and `name.set` empties the field.
2. **Dovetail notices** which components read that state while they were building. `App` read both.
3. **It builds them again.** `App` runs again, reads the new list, and returns a view with one more row. Dovetail compares it with the last one and changes only what is different.

The text field works the same way. Its `value` comes from the `name` state, and its `on_change` sets `name` as you type.

The rows come from the list. Each row's `on_remove` takes away its own plant:

<!-- sample: src/bin/chapter-02.rs#rows -->
```rust
let rows = plants.get().into_iter().enumerate().map(|(i, plant)| {
    ui! {
        PlantRow {
            name: plant.name,
            on_remove: move |()| {
                plants.update(|plants| {
                    plants.remove(i);
                })
            },
        }
    }
});
```

## When a component builds again

A component builds again when:

- state it read while building changes, or
- the component that uses it gives it different properties.

Otherwise Dovetail keeps what it built. A `Callback` is equal only to itself, so a parent that makes a new closure on each build also builds its child again. That is cheap for small components like these.

This is also why state is kept in signals, not in views. Views are made again often, and anything kept only in a view is lost when it is.

## The whole program

<!-- sample: src/bin/chapter-02.rs#app -->
```rust
#[component]
fn App() -> View {
    let plants = use_state(Vec::<Plant>::new);
    let name = use_state(String::new);

    let add = move |_| {
        let new = name.get().trim().to_string();
        if !new.is_empty() {
            plants.update(|plants| plants.push(Plant { name: new }));
            name.set(String::new());
        }
    };

    let rows = plants.get().into_iter().enumerate().map(|(i, plant)| {
        ui! {
            PlantRow {
                name: plant.name,
                on_remove: move |()| {
                    plants.update(|plants| {
                        plants.remove(i);
                    })
                },
            }
        }
    });

    ui! {
        Column {
            Text {
                value: plants.map(|plants| count_text(plants.len())),
                size: Some(24.0),
            }

            Row {
                TextField {
                    value: name.get(),
                    label: "Plant name",
                    on_change: move |text| name.set(text),
                }
                Button { text: "Add", on_click: add }
            }

            { View::fragment(rows) }
        }
    }
}
```

The program is [`chapter-02.rs`](../../examples/guide/src/bin/chapter-02.rs). Its `main` is the one from chapter 1, with the window's title changed to "Garden Planner".

## What you have

A list of plants that you can add to and take from, built from your own component, state and events.

Next: [Layout, text and theming](03-layout-text-and-theming.md), where the list and the chosen plant go side by side, in light or dark.
