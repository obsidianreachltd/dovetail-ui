# 2. Components and state

In this chapter the counter becomes Garden Planner's first form: a list of plants, a field to type a new one's name, and a button on each plant to take it away. On the way you meet the four ideas the rest of Dovetail is built on: components, `ui!`, state and events.

## Components

A *component* is a function that returns a `View`, marked with `#[component]`. A `View` is a description of what to show: some text, a button, a column of other views. Dovetail calls the function to *build* the component, and shows the view it returns.

"Build" means two things in this guide. Cargo and `dovetail build` *build the program*: they compile it. A component *builds* while the program runs, when Dovetail calls its function to get its view. This chapter is about the second.

Here is a component that shows one plant, with a button to take it away:

<!-- sample: src/bin/chapter-02.rs#row -->
```rust
/// One plant in the list, with a button that takes it away.
#[component]
fn PlantRow(#[prop(into)] name: String, on_remove: Callback<()>) -> View {
    ui! {
        Row {
            Text { value: name }
            Button { text: "Remove", on_click: on_remove }
        }
    }
}
```

The function's parameters are the component's *properties*, which whoever uses it must give:

- **`name`** is the plant's name. `#[prop(into)]` lets the caller give anything that turns into a `String`, such as a `&str`.
- **`on_remove`** is a `Callback<()>`, an event the component sends. The caller gives a closure. The component passes it on to its button as it is, so a click calls it; code of its own would call it with `on_remove.call(())`.

A property can also have a default, with `#[prop(default)]` or `#[prop(default = ...)]`, and then the caller may leave it out.

Component names start with a capital letter, as types do, because `ui!` uses them like types.

## Describing views with `ui!`

`ui!` describes a tree of components:

The heading says how many plants there are, in words, with a function of its own:

<!-- sample: src/bin/chapter-02.rs#count -->
```rust
/// How many plants there are, in words.
fn count_text(count: usize) -> String {
    match count {
        0 => "No plants yet".to_string(),
        1 => "1 plant".to_string(),
        n => format!("{n} plants"),
    }
}
```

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
            Button { text: "Add", kind: ButtonKind::Filled, on_click: add }
        }

        if plants.map(Vec::is_empty) {
            Text { value: "Type a name, then press Add." }
        }

        for (i, plant) in plants.get().into_iter().enumerate() {
            PlantRow {
                name: plant.name,
                on_remove: move |()| {
                    plants.update(|plants| {
                        plants.remove(i);
                    })
                },
            }
        }
    }
}
```

- **A component** is its name and braces: `Text { ... }`.
- **Inside the braces**, `name: value` gives a property. The other entries are its *children*, which `Column` and `Row` place one after another.
- **`if`** shows its children only while its condition holds, here a hint while the list is empty. It can have an `else`.
- **`for`** shows its child once for each item, here a `PlantRow` for each plant.
- **`{ ... }`** puts any Rust expression that makes a `View` among the children, such as `{ format!("{count} plants") }`, or a view made earlier in the function.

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

The rows come from the list, with `for`. Each row's `on_remove` takes away its own plant, by its place in the list:

<!-- sample: src/bin/chapter-02.rs#rows -->
```rust
if plants.map(Vec::is_empty) {
    Text { value: "Type a name, then press Add." }
}

for (i, plant) in plants.get().into_iter().enumerate() {
    PlantRow {
        name: plant.name,
        on_remove: move |()| {
            plants.update(|plants| {
                plants.remove(i);
            })
        },
    }
}
```

### Keys

When the list changes, Dovetail matches the new rows to the old ones by their place: the first row with the first, and so on. That is right for these rows, which keep nothing of their own. A row that keeps state, such as whether it is open or what is typed in it, must be matched to the same item even when items are removed or move. Give such a `for` a key, a value that names each item and never changes, such as an id:

```text
for plant in plants.get(), key = plant.id {
    PlantRow { .. }
}
```

Chapter 4 gives each plant an id, for the same reason.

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
                Button { text: "Add", kind: ButtonKind::Filled, on_click: add }
            }

            if plants.map(Vec::is_empty) {
                Text { value: "Type a name, then press Add." }
            }

            for (i, plant) in plants.get().into_iter().enumerate() {
                PlantRow {
                    name: plant.name,
                    on_remove: move |()| {
                        plants.update(|plants| {
                            plants.remove(i);
                        })
                    },
                }
            }
        }
    }
}
```

The program is [`chapter-02.rs`](../../examples/guide/src/bin/chapter-02.rs). Its `main` is the one from chapter 1, with the window's title changed to "Garden Planner".

## What you have

A list of plants that you can add to and take from, built from your own component, state and events.

Next: [Layout, text and theming](03-layout-text-and-theming.md), where the list and the chosen plant go side by side, in light or dark.
