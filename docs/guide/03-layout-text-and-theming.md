# 3. Layout, text and theming

In this chapter Garden Planner gets a shape: a bar along the top, the plants in a panel on the left, and the chosen plant's details on the right. You choose a plant by pressing it. A menu in the top bar switches between the light theme, the dark one, and whichever the system uses.

## Elements and styles

`Column` and `Row` are enough for simple layouts. When you need more control, build an `Element` yourself. An element has a *kind*, which says how it places its children, and a `Style`, which says how big it is and how it looks:

| Kind | Places its children |
|---|---|
| `ElementKind::Column` | one below another |
| `ElementKind::Row` | side by side |
| `ElementKind::Stack` | on top of each other, the last in front |
| `ElementKind::Box` | stacked, as one box around them; often used with no children, as a space or a background |

These are the `Style` fields you will use most:

| Field | What it does |
|---|---|
| `width`, `height` | `Length::Fit` to fit what is inside, `Length::Fixed(n)` for `n` logical pixels, or `Length::Fill` to fill the space the parent gives. |
| `grow` | How much of the space left over this child takes, as a share. A child with `grow: 1.0` takes all of it. |
| `padding` | Space inside the edge: `Edges::all(n)`, or `Edges::xy(across, down)`. |
| `gap` | Space between children. |
| `align` | Where children go across the element: `Align::Start`, `Center`, `End` or `Stretch`. |
| `background`, `radius`, `border` | How the element looks. |
| `font_size`, `text_color`, `font_weight` | Text inside, unless the text says otherwise. |

Sizes are in *logical pixels*, which Dovetail scales by the display's scale. A 260-pixel panel is 260 pixels on an ordinary display and 520 on a display at 200%.

The parts the elements need come from `dovetail`:

<!-- sample: src/bin/chapter-03.rs#imports -->
```rust
use dovetail::controls::Select;
use dovetail::theme::{Theme, ThemeData, ThemeMode, theme};
use dovetail::{Edges, Element, ElementKind, Length, Role, Style};
```

### A panel

Both sides of the window are panels: a title above some content, on a background with rounded corners. A plain function makes one:

<!-- sample: src/bin/chapter-03.rs#panel -->
```rust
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
```

`Element::new(kind).style(...).children(...)` builds the element, and `.into()` turns it into a `View`. Write `..Style::default()` at the end of a style, so only the fields you name change.

### Side by side

The body puts the two panels in a row. The list has a fixed width, and the details fill what is left:

<!-- sample: src/bin/chapter-03.rs#layout -->
```rust
let body: View = Element::new(ElementKind::Row)
    .style(Style {
        width: Length::Fill,
        height: Length::Fill,
        padding: Edges::all(t.spacing.of(4.0)),
        gap: t.spacing.of(4.0),
        ..Style::default()
    })
    .children([list, panel("Details", Length::Fill, details)])
    .into();
```

Layout happens again whenever the window changes size, so the details panel always fills the window's width.

## Text

`Text` shows one line. It takes its size and colour from the elements around it, unless you give them with its `size` and `color` properties, as the panel's title and the hint below do.

To wrap long text over several lines, put it in an element with `wrap: Some(true)` and a width. Dovetail shapes text in any script, and lays out right-to-left text such as Arabic and Hebrew the right way round; [chapter 9](09-accessibility-and-localisation.md) says more.

## The theme

Every colour, text size and corner radius in Garden Planner comes from the *theme*. `theme()` gives the theme of the component that is building:

| Part | What it holds |
|---|---|
| `t.colors` | Colours by role: `surface` behind everything, `on_surface` for text on it, `primary` for what stands out, `surface_container_low` for panels, and others. Each background colour has an `on_` colour for text on it. |
| `t.text` | Text styles: `headline`, `title`, `body`, `body_small` and `label`, each with a size and weight. |
| `t.spacing` | `t.spacing.of(n)` is `n` steps of space, 4 logical pixels each by default. |
| `t.shapes` | Corner radii: `small`, `medium` and `large`. |
| `t.motion` | How long things take to move ([chapter 9](09-accessibility-and-localisation.md)). |

Take colours from the theme, never as fixed values. A fixed white looks wrong in the dark theme and in high contrast, and you will not notice until someone uses them.

A plant's row shows whether it is chosen with the theme's colours for that:

<!-- sample: src/bin/chapter-03.rs#row -->
```rust
/// One plant in the list. Pressing it chooses it.
#[component]
fn PlantRow(#[prop(into)] name: String, chosen: bool, on_choose: Callback<()>) -> View {
    let t = theme();
    let (background, color) = if chosen {
        (t.colors.primary_container, t.colors.on_primary_container)
    } else {
        (Color::TRANSPARENT, t.colors.on_surface)
    };
    Element::new(ElementKind::Row)
        .style(Style {
            width: Length::Fill,
            padding: Edges::xy(t.spacing.of(2.0), t.spacing.of(1.0)),
            background,
            radius: t.shapes.small,
            text_color: Some(color),
            ..Style::default()
        })
        .role(Role::ListBoxOption)
        .toggled(chosen)
        .focusable(true)
        .on_press(on_choose)
        .children([View::text(name)])
        .into()
}
```

The row has the role of an option in a list, says whether it is chosen, can take the keyboard's focus, and is chosen when pressed. Screen readers use these, and [chapter 9](09-accessibility-and-localisation.md) explains them.

### Choosing a theme

`Theme` gives a theme to everything inside it. Give it a light theme, a dark one, and a *mode*. Garden Planner's menu chooses the mode:

<!-- sample: src/bin/chapter-03.rs#modes -->
```rust
/// The theme modes, in the order the menu shows them.
const MODES: [(&str, ThemeMode); 3] = [
    ("System", ThemeMode::System),
    ("Light", ThemeMode::Light),
    ("Dark", ThemeMode::Dark),
];
```

<!-- sample: src/bin/chapter-03.rs#theme -->
```rust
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
```

- **`ThemeMode::System`**, the default, follows the system: dark while the system is dark, and high contrast when the system asks for it.
- **`ThemeMode::Light`** and **`ThemeMode::Dark`** always use one theme.

The outermost `Theme` also fills the window with the theme's background, and fades the colours when the theme changes. The menu's choice is state, so changing it builds `App` again with the new mode.

`theme()` reads the nearest `Theme` *around* the component that is building, not one the component itself returns. That is why `App` does nothing but hold the theme, and everything else is in `Planner`, inside it. Had `Planner`'s code been in `App`, its `theme()` calls would have found no `Theme` around it, and given the light theme even when the dark one is chosen. The menu changes `App`'s state, so `Planner` takes it as a property, `mode: Signal<usize>`. Passing a `Signal` down like this lets a child change its parent's state.

To make a theme of your own, start from `ThemeData::light()` or `ThemeData::dark()` and change its fields. The [themes example](../../examples/themes/src/main.rs) has one.

## The chosen plant

Which plant is chosen is state too, as an index into the list:

<!-- sample: src/bin/chapter-03.rs#chosen -->
```rust
let chosen = use_state(|| None::<usize>);
```

The details panel shows the chosen plant's name and a button to remove it, or a hint when nothing is chosen:

<!-- sample: src/bin/chapter-03.rs#details -->
```rust
let t = theme();
let details = match chosen.get().and_then(|i| plants.get().get(i).cloned()) {
    Some(plant) => vec![
        ui! { Text { value: plant.name, size: Some(t.text.headline.size) } },
        ui! {
            Button {
                text: "Remove",
                on_click: move |_| {
                    if let Some(i) = chosen.get() {
                        plants.update(|plants| {
                            plants.remove(i);
                        });
                        chosen.set(None);
                    }
                },
            }
        },
    ],
    None => vec![ui! {
        Text {
            value: "Choose a plant to see it here.",
            color: Some(t.colors.on_surface_variant),
        }
    }],
};
```

## What you have

A window with a top bar, a list and a details panel, laid out to fill the window, that follows the system's light or dark appearance. The program is [`chapter-03.rs`](../../examples/guide/src/bin/chapter-03.rs).

Next: [Controls and data views](04-controls-and-data-views.md), where the list becomes a table, and the details become an editor.
