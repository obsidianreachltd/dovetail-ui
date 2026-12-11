# 3. Layout, text and theming

In this chapter Garden Planner gets a shape: a bar along the top, the plants in a panel on the left, and the chosen plant's details on the right. You choose a plant by pressing it. A menu in the top bar switches between the light theme, the dark one, and whichever the system uses. Both themes are made from Garden Planner's own green, and the menu's choice reaches the components that need it through *context*.

## Rows, columns and panels

`Row` and `Column` place their children side by side or one below another. Besides `gap`, they take the properties most layouts need:

| Property | What it does |
|---|---|
| `padding` | Space inside the edge: a number for every side, or `Edges::xy(across, down)`. |
| `align` | Where children go across it: `Align::Start`, `Center`, `End` or `Stretch`. |
| `justify` | Where children go along it when they do not fill it: at the start, the centre or the end, or spread out. |
| `width`, `height` | `Length::Fit` to fit what is inside, the default; a number of logical pixels; or `Length::Fill` to fill the parent. Along a row or column, `Fill` takes what the other children leave; across it, the whole inside. |
| `grow` | How much of the space left over in its parent's row or column it takes, as a share. `grow: 1.0` takes all of it. |
| `scroll` | Hide what does not fit, and let it scroll. |

Sizes are in *logical pixels*, which Dovetail scales by the display's scale. A 260-pixel panel is 260 pixels on an ordinary display and 520 on a display at 200%.

A few small components fill in the rest:

- **`Panel`** groups its children in a column under a `title`, on the theme's panel colour with rounded corners. It takes `width`, `height` and `grow` too.
- **`Heading`** shows a title in the theme's title text, and tells a screen reader it is a heading.
- **`Spacer`** takes what is left in its row or column, so it pushes what comes after it to the end. With `size`, it is that many pixels instead.
- **`Field`** puts a small label above a control.

### A panel

Both sides of the window are panels. The Plants panel holds chapter 2's field and button, the count, and the rows:

<!-- sample: src/bin/chapter-03.rs#panels -->
```rust
let list = ui! {
    Panel {
        title: "Plants",
        width: 260.0,
        height: Length::Fill,
        Row {
            TextField {
                value: name.get(),
                label: "Plant name",
                width: 150.0,
                on_change: move |text| name.set(text),
            }
            Button { text: "Add", kind: ButtonKind::Filled, on_click: add }
        }
        Text { value: count_text(plants.get().len()) }
        { plant_list(rows.collect()) }
    }
};
```

It has a fixed width, 260 pixels, and the window's full height.

### Side by side

The body puts the two panels in a row. The details fill what the plants leave:

<!-- sample: src/bin/chapter-03.rs#layout -->
```rust
let body = ui! {
    Row {
        width: Length::Fill,
        grow: 1.0,
        padding: t.spacing.of(4.0),
        gap: t.spacing.of(4.0),
        { list }
        Panel { title: "Details", width: Length::Fill, height: Length::Fill, { details } }
    }
};
```

Layout happens again whenever the window changes size, so the details panel always fills the rest of the window's width.

The body takes the window's height with `grow: 1.0`. The window's column has a top bar above the body, and `grow` gives the body only what the bar leaves. The bar is a `Row` with a `Heading`, a `Spacer` and the theme menu, so the menu sits at the right-hand end.

## Elements and styles

The components above cover most layouts. When you need more, such as a row that can be pressed or a list a screen reader knows as a list, build an `Element` yourself. An element has a *kind*, which says how it places its children, and a `Style`, which says how big it is and how it looks:

| Kind | Places its children |
|---|---|
| `ElementKind::Column` | one below another |
| `ElementKind::Row` | side by side |
| `ElementKind::Stack` | on top of each other, the last in front |
| `ElementKind::Box` | stacked, as one box around them; often used with no children, as a space or a background |

These are the `Style` fields you will use most:

| Field | What it does |
|---|---|
| `width`, `height` | `Length::Fit` to fit what is inside, `Length::Fixed(n)` for `n` logical pixels, or `Length::Fill` to fill the parent. Along a row or column, `Fill` takes what the other children leave; across it, the whole inside. |
| `grow` | How much of the space left over in a row or column this child takes, as a share. A child with `grow: 1.0` takes all of it, and so does one that fills along the line. |
| `min_width`, `max_width`, `min_height`, `max_height` | Limits on the size, whatever `width` and `height` ask for. |
| `padding` | Space inside the edge: `Edges::all(n)`, or `Edges::xy(across, down)`. |
| `gap` | Space between children. |
| `align` | Where children go across the element: `Align::Start`, `Center`, `End` or `Stretch`. |
| `justify` | Where children go along the element when they do not fill it: at the start, the centre or the end, or spread out. |
| `background`, `radius`, `border`, `shadow` | How the element looks. `radius` rounds the corners: `n.into()` rounds all four by `n`, and `Corners` rounds each by its own, such as `Corners::top(n)` for a tab. `shadow` puts a soft `Shadow` under it. |
| `font_size`, `text_color`, `font_weight`, `italic`, `wrap` | Text inside, unless the text says otherwise. `wrap: Some(true)` breaks long lines to the width. |
| `clip`, `scroll` | Hide what is outside the element, and let it scroll. See [Scrolling](#scrolling). |

A few more are for special cases: `layer` shows an element above the window's content, as menus and dialogs do; `offset` moves it without moving anything else, and `opacity` fades it, both for animation.

The parts the elements need come from `dovetail`:

<!-- sample: src/bin/chapter-03.rs#imports -->
```rust
use dovetail::controls::Select;
use dovetail::theme::{Brightness, Theme, ThemeData, ThemeMode, theme};
use dovetail::{Edges, Element, ElementKind, Length, Role, Style};
use dovetail::{provide_context, use_context};
```

`Element::new(kind).style(...).children(...)` builds the element, and `.into()` turns it into a `View`. Write `..Style::default()` at the end of a style, so only the fields you name change.

### Scrolling

An element never shrinks what is inside it. When there are more plants than the panel can show, the list must scroll. `Column { scroll: true }` would do, but a screen reader should also know that the rows are the list of plants, so they go in an element of their own:

<!-- sample: src/bin/chapter-03.rs#scroll -->
```rust
/// The plants' rows. They fill the rest of the panel, and scroll when
/// there are more than it can show.
fn plant_list(rows: Vec<View>) -> View {
    Element::new(ElementKind::Column)
        .style(Style {
            width: Length::Fill,
            grow: 1.0,
            clip: true,
            scroll: true,
            ..Style::default()
        })
        .role(Role::ListBox)
        .label("Plants")
        .children(rows)
        .into()
}
```

- **`grow: 1.0`** makes the list take the panel's height left below the field and the count, as the body takes the window's.
- **`scroll: true`** lets the wheel and the scroll bar move the rows. A scroll bar shows while there is more than fits; `scrollbars: false` hides it.
- **`clip: true`** hides the rows outside the list. Always use it with `scroll`.
- **`role` and `label`** tell a screen reader that this is the list of plants.

Text fields and the table in chapter 4 scroll by themselves.

## Text

`Text` shows one line. It takes its size and colour from the elements around it, unless you give them with its `size` and `color` properties, as the chosen plant's name and the hint below do.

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
            radius: t.shapes.small.into(),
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
```

- **`ThemeMode::System`**, the default, follows the system: dark while the system is dark, and high contrast when the system asks for it.
- **`ThemeMode::Light`** and **`ThemeMode::Dark`** always use one theme.

The outermost `Theme`, here the window's root, also fills the window with the theme's background, and fades the colours when the theme changes. The menu's choice is state, so changing it builds `App` again with the new mode.

The menu is a `Select`, a control that chooses one of a list of options, which [chapter 4](04-controls-and-data-views.md) covers. `Planner` puts it above the body:

<!-- sample: src/bin/chapter-03.rs#menu -->
```rust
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
    }
}
```

`toolbar`, not shown, is the `Row` with the application's `Heading`, a `Spacer` and the menu, from [above](#side-by-side).

`theme()` reads the nearest `Theme` *around* the component that is building, not one the component itself returns. That is why `App` does nothing but hold the theme, and everything else is in `Planner`, inside it. Had `Planner`'s code been in `App`, its `theme()` calls would have found no `Theme` around it. They would have given Dovetail's own default theme, `ThemeData::light()`, not Garden Planner's green ones, whatever the menu chose.

### A theme from a colour

`ThemeData::light()` and `ThemeData::dark()` are Dovetail's own themes, in a clear blue. Garden Planner makes its own from one colour, its leaf green:

<!-- sample: src/bin/chapter-03.rs#leaf -->
```rust
/// Garden Planner's own green, which its themes are made from.
const LEAF: Color = Color::hex(0x3a7d44);
```

`ThemeData::from_seed(LEAF, Brightness::Light)` makes a whole set of colours with that colour's hue, and `Brightness::Dark` makes the dark set. Every text colour has enough contrast with the background it is for. `App`, above, gives one to `data` and the other to `dark`.

To choose each colour yourself, make a `ColorScheme`, or change the fields of one from `ColorScheme::from_seed`, and give it to `ThemeData::from_scheme`. To change more than colours, change the fields of the `ThemeData`, such as its text sizes. The [themes example](../../examples/themes/src/main.rs) does both.

### A theme for part of the window

A `Theme` inside another changes the theme only for what is inside it. Garden Planner's Remove button, shown [below](#the-chosen-plant), uses the theme's error colours, as it destroys something:

<!-- sample: src/bin/chapter-03.rs#danger -->
```rust
/// The theme around the component that is building, with its error
/// colours in place of its primary ones, for a button that destroys
/// something.
fn danger() -> ThemeData {
    let mut t = theme();
    t.colors.primary = t.colors.error;
    t.colors.on_primary = t.colors.on_error;
    t
}
```

A filled button takes its colours from the theme's `primary` and `on_primary`, so `danger` swaps those for `error` and `on_error`. The details panel puts the button inside `Theme { data: danger(), ... }`, and makes it `kind: ButtonKind::Filled`, as an outlined button shows the primary colour only in its focus ring. Build an inner theme from `theme()`, as here, so it keeps everything else, such as high contrast when the system asks for it.

## Sharing state with context

The theme menu is in `Planner`, but the mode is `App`'s state, because `App` holds the `Theme`. A child could take the signal as a property, as `PlantRow` takes `on_choose`. When many components need a value, passing it down through each one gets tedious. *Context* gives a value to every component inside the one that provides it.

Wrap the value in a type of its own, as context finds values by their type:

<!-- sample: src/bin/chapter-03.rs#choice -->
```rust
/// The theme the user chose, as an index into `MODES`. `App` provides it,
/// and the components inside it read it with `use_context`.
#[derive(Clone, Copy)]
struct ThemeChoice(Signal<usize>);
```

`App`, shown [above](#choosing-a-theme), gives it with `provide_context` while it builds, before it returns its view. Any component inside `App` reads it with `use_context`, which gives `None` when no component around it provided one:

<!-- sample: src/bin/chapter-03.rs#use-choice -->
```rust
let ThemeChoice(mode) = use_context().expect("App provides the theme choice");
```

The value is a `Signal`, so `Planner` can change `App`'s state with it, and `App` is built again with the new mode. Provide signals and other handles, not plain values: a plain value is given once each build, and components that read it are not told when it changes. `theme()` is built the same way: `Theme` provides the theme as context.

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
    Some(plant) => ui! {
        Column {
            Text { value: plant.name, size: Some(t.text.headline.size) }
            Theme {
                data: danger(),
                Button {
                    text: "Remove",
                    kind: ButtonKind::Filled,
                    on_click: move |_| {
                        if let Some(i) = chosen.get() {
                            plants.update(|plants| {
                                plants.remove(i);
                            });
                            chosen.set(None);
                        }
                    },
                }
            }
        }
    },
    None => ui! {
        Text {
            value: "Choose a plant to see it here.",
            color: Some(t.colors.on_surface_variant),
        }
    },
};
```

## What you have

A window with a top bar, a list and a details panel, laid out to fill the window, in green themes of its own that follow the system's light or dark appearance, with a Remove button in the theme's error colours. The program is [`chapter-03.rs`](../../examples/guide/src/bin/chapter-03.rs).

Next: [Controls and data views](04-controls-and-data-views.md), where the list becomes a table, and the details become an editor.
