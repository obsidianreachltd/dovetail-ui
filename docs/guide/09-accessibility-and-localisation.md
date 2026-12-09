# 9. Accessibility and localisation

An application is accessible when people can use it however they work: with a screen reader, with the keyboard alone, with larger text, or with less motion on the screen. Most of this comes from Dovetail's controls without any work from you. In this chapter Garden Planner fixes the one part that does not: its own canvas. It also moves Garden Planner's words into message files, so it can be used in other languages.

## What the controls already do

Every control in the earlier chapters already:

- **has a role and a label** for screen readers, which is also how tests find it. This is why every `TextField` in Garden Planner has a `label`, even where a heading says what it is.
- **takes focus with Tab**, in the order it is shown, and works from the keyboard: Space presses a button, the arrows move through a list or a table, and Enter opens a select.
- **follows the system's text size**, read from the system's settings as the application runs.
- **eases its changes only when motion is wanted.** With the system's *less motion* setting on, controls jump to their new state instead.
- **takes its colours from the theme**, so a high-contrast theme, made with `ThemeData::high_contrast`, reaches all of them.

Commands, menus, dock panels and windows are reachable from the keyboard too: F10 opens the menus, Mod+Shift+P searches the commands, and F6 moves between panels.

## The canvas

A canvas is different, because Dovetail cannot know what is drawn on it. The chapter 8 plan works only with a mouse, and a screen reader hears only "Plan of the garden: 2 plants". Three changes fix that.

### Say what is shown

The label says what the plan shows now, including the chosen plant and where it is. It is made again on every build, so it is never stale. Its words come from Garden Planner's message files, which [Text in other languages](#text-in-other-languages) explains:

<!-- sample: src/bin/chapter-09.rs#label -->
```rust
// The label says what is shown, and changes with it.
let plan = tr!("plan", count = doc.read(|g| g.plants.len()));
let chosen = chosen.and_then(|id| doc.read(|g| g.plants.iter().find(|p| p.id == id).cloned()));
let label = match chosen {
    Some(p) => tr!("plan-chosen", plan = plan, name = p.name, x = p.x, y = p.y),
    None => plan,
};
```

### Work from the keyboard

The plan takes focus, from Tab or a click, and its keys do what the pointer does. A `KeyHandler` is given each key pressed while the element has focus, and these names come from `dovetail`:

<!-- sample: src/bin/chapter-09.rs#key-imports -->
```rust
use dovetail::{KeyCode, KeyHandler, NamedKey};
```

<!-- sample: src/bin/chapter-09.rs#keys -->
```rust
let keys = KeyHandler::new(move |e| {
    // The arrows move the chosen plant 10 cm, or 1 cm with Shift.
    let step = if e.modifiers.shift { 1.0 } else { 10.0 };
    let by = match &e.key {
        KeyCode::Named(NamedKey::ArrowLeft) => (-step, 0.0),
        KeyCode::Named(NamedKey::ArrowRight) => (step, 0.0),
        KeyCode::Named(NamedKey::ArrowUp) => (0.0, -step),
        KeyCode::Named(NamedKey::ArrowDown) => (0.0, step),
        KeyCode::Named(NamedKey::Escape) => {
            parts.selection.clear();
            return true;
        }
        // + and - zoom about the middle, and 0 shows the whole bed.
        KeyCode::Character(c) if c == "+" || c == "=" || c == "-" => {
            let factor = if c == "-" { 0.8 } else { 1.25 };
            let Size {
                width: w,
                height: h,
            } = size.get();
            zoomed.set(Some(camera.zoom_at((w / 2.0, h / 2.0), factor)));
            return true;
        }
        KeyCode::Character(c) if c == "0" => {
            zoomed.set(None);
            return true;
        }
        _ => return false,
    };
    let Some(id) = parts.chosen() else {
        return false;
    };
    // Presses in a row join one step, as typing in a field does.
    doc.edit_joined(&tr!("step-move"), &format!("keys {id}"), |g| {
        if let Some(p) = g.plants.iter_mut().find(|p| p.id == id) {
            p.x = (p.x + by.0).clamp(0.0, BED.0);
            p.y = (p.y + by.1).clamp(0.0, BED.1);
        }
    });
    true
});
```

- **The handler returns `true`** for a key it used, and `false` for any other, so Tab, shortcuts and commands still work while the plan has focus.
- **A run of key presses joins one step**, keyed by the plant, the same way typing in a field does. One Undo takes back the whole run.

The element takes focus, receives the keys, and says how to use them in its description, which screen readers read after the label:

<!-- sample: src/bin/chapter-09.rs#element -->
```rust
.role(Role::Canvas)
.label(label)
.description(tr!("plan-help"))
.focusable(true)
.on_key(keys)
```

### Move only when motion is wanted

The ring round the chosen plant now grows in, with `use_animated` and the theme's motion:

<!-- sample: src/bin/chapter-09.rs#ring -->
```rust
// How far the ring round the chosen plant has grown, from 0 to 1. With
// less motion set, it jumps.
let grown = use_animated(
    if chosen.is_some() { 1.0f32 } else { 0.0 },
    t.motion.short(),
);
```

The ring's width follows it:

<!-- sample: src/bin/chapter-09.rs#draw-ring -->
```rust
// A ring round the chosen plant, four pixels wide when grown.
shapes.push(Shape::Circle {
    centre: (plant.x, plant.y),
    radius: radius + 4.0 * grown / camera.zoom,
    colour: t.colors.on_surface,
});
```

Always animate this way, not with timers of your own. `use_animated` jumps straight to its target when less motion is set, and tests can move its clock. Animate how far a change has gone, from 0 to 1, as `grown` does here, and work out sizes and colours from it.

## Checking it

Tests find elements by role and label, as a screen reader does, so a control a test cannot find is often one a screen reader cannot name. Beyond the tests, try the application by hand:

- **With the keyboard alone.** Put the mouse away, and check that Tab reaches everything, in a sensible order, and that focus is always visible.
- **With a screen reader:** Narrator on Windows (Ctrl+Win+Enter), VoiceOver on macOS (Cmd+F5), and Orca on Linux.
- **With an inspector**, which shows the tree screen readers see: Accessibility Insights on Windows, or Accessibility Inspector in Xcode.
- **With larger text, less motion, and a dark and a high-contrast theme.**

## Text in other languages

Text in any script is shown properly. Dovetail shapes Arabic, Hebrew, Indic scripts and emoji, and lays out text that mixes directions, so a plant named in Arabic is shown right to left, inside a table that is still left to right. Typing works through each system's input methods, for Chinese, Japanese and Korean as well.

Try it: add a plant called ريحان (basil in Arabic). The table, the details and the plan's label all show it as written.

Garden Planner's own words, such as "Add plant" and "Choose a plant to see it here.", can be translated too. In this chapter they move out of the code into message files, one for each language, and the code looks them up by name.

### Message files

The messages are in a folder called `messages`, beside `Cargo.toml`. There is a file for each language, named by its locale: `en.ftl`, `de.ftl` and `ar.ftl` for English, German and Arabic. English must be there. It is the base: the build checks the code against it, and a message that another language lacks is shown in English.

The files are written in [Fluent](https://projectfluent.org), a simple format for messages. Each message has a name, then `=`, then its text. A comment above it tells translators where it is shown:

<!-- sample: messages/en.ftl#kinds -->
```ftl
# The kinds of plant, in the Kind menu and the table.
vegetable = Vegetable
herb = Herb
fruit = Fruit
flower = Flower
```

A message can depend on a number. It chooses one of its variants by the number: `[0]` matches only 0, and `[one]` and `[other]` are plural forms. Which numbers are "one" depends on the language, by the rules of the Unicode CLDR. The variant marked `*` is used when no other matches. `{ $count }` is a placeholder, which the code fills in:

<!-- sample: messages/en.ftl#count -->
```ftl
# How many plants the garden has, shown in the status bar.
plant-count = { $count ->
    [0] No plants yet
    [one] { $count } plant
   *[other] { $count } plants
}
```

German has the same two forms as English:

<!-- sample: messages/de.ftl#count -->
```ftl
plant-count = { $count ->
    [0] Noch keine Pflanzen
    [one] { $count } Pflanze
   *[other] { $count } Pflanzen
}
```

Arabic has six, and uses them all:

<!-- sample: messages/ar.ftl#count -->
```ftl
plant-count = { $count ->
    [0] لا نباتات بعد
    [one] نبتة واحدة
    [two] نبتتان
    [few] { $count } نباتات
    [many] { $count } نبتة
   *[other] { $count } نبتة
}
```

Dovetail reads a subset of Fluent: messages, attributes, placeholders, and variants chosen by a number or by text. It does not read Fluent's terms or functions, or variants inside variants.

The translations in `de.ftl` and `ar.ftl` are drafts. Before an application is released, someone who reads each language should check its file.

### Looking messages up

At the root of the crate, `messages!` builds the files into the program, so an installed application needs no files beside it:

<!-- sample: src/bin/chapter-09.rs#messages -->
```rust
// Garden Planner's words, from the files in `messages`.
dovetail::locale::messages!();
```

It also adds a test, which fails when a file cannot be read, or has a message or a placeholder that English lacks. Each program in `examples/guide` is a crate of its own, so chapters 9 and 10 each call it.

Then `tr!` gives a message in the user's language. It, and the other names this chapter uses for languages, come from `dovetail::locale`:

<!-- sample: src/bin/chapter-09.rs#locale-imports -->
```rust
use dovetail::locale::{Locale, Localised, NumberFormat, tr};
```

The kinds of plant were a constant array of names, but the language is known only while the program runs, so they are now a function. `KINDS` is now only how many kinds there are, which the array's type needs:

<!-- sample: src/bin/chapter-09.rs#kinds -->
```rust
/// How many kinds of plant there are.
const KINDS: usize = 4;

/// The names of the kinds of plant, in the order the menu shows them, in
/// the language of the component that is building.
fn kinds() -> [String; KINDS] {
    [tr!("vegetable"), tr!("herb"), tr!("fruit"), tr!("flower")]
}
```

The theme menu's names change in the same way. In chapter 8, `MODES` held each mode with its English name. Now it holds only the modes, and the settings window takes their names from the messages `theme-system`, `theme-light` and `theme-dark`:

<!-- sample: src/bin/chapter-09.rs#modes -->
```rust
/// The theme modes, in the order the menu shows them.
const MODES: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];
```

A placeholder's value follows the message's name. A number chooses the variant, and is written in the user's way:

<!-- sample: src/bin/chapter-09.rs#count -->
```rust
/// How many plants there are, in words: "No plants yet", "1 plant" or
/// "2 plants" in English.
fn count_text(count: usize) -> String {
    tr!("plant-count", count = count)
}
```

The build checks each `tr!`. It fails when `en.ftl` has no message of that name, or when the names given are not the message's placeholders, so a mistyped name is found before the program runs.

`tr!` reads the language while a component builds, as `theme()` reads the theme. When the language changes, the components that read it are built again.

A message can use several placeholders, and put them in its own order. The plan's label, earlier in this chapter, joins two messages: `plan` says how many plants there are, and `plan-chosen` adds the chosen one:

<!-- sample: messages/en.ftl#plan -->
```ftl
# The plan, as assistive tools name it: what it shows.
plan = { $count ->
    [0] Plan of the garden: no plants yet
    [one] Plan of the garden: { $count } plant
   *[other] Plan of the garden: { $count } plants
}
# The plan's name when a plant is chosen. $plan is what `plan` says; $x
# and $y are how far the plant is across and down the bed, in centimetres.
plan-chosen = { $plan }. { $name } chosen, { $x } across and { $y } down
```

Give each sentence a message of its own, with placeholders for what changes, rather than joining words in the code. Other languages put words in other orders, and a translator can move a placeholder but not the code.

### The spacing check's words

The spacing check from chapter 8 has messages of its own:

<!-- sample: messages/en.ftl#check -->
```ftl
# The spacing check.
check-spacing = Check spacing
checking-spacing = Checking spacing
spacing-title = Spacing
spacing-fine = No plants are too close.
spacing-pair = { $first } and { $second }
spacing-crowded = Too close: { $pairs }.
spacing-failed = The check stopped with an error.
ok = OK
```

The check runs on another thread, and its callback runs outside any component. So the task keeps what it found as data, the pairs of plants that are too close, and `check_view` puts it into words while it builds, when `tr!` knows the language:

<!-- sample: src/bin/chapter-09.rs#check-view -->
```rust
/// The check's progress while it runs, then what it found.
fn check_view(p: Parts) -> View {
    match p.check.get() {
        Check::Running {
            task,
            progress,
            shown: true,
        } => ui! {
            TaskProgress {
                title: tr!("checking-spacing"),
                progress: progress,
                on_cancel: move |()| task.cancel(),
            }
        },
        Check::Found(crowded) if crowded.is_empty() => answer(p, tr!("spacing-fine")),
        Check::Found(crowded) => {
            let pairs: Vec<String> = crowded
                .iter()
                .map(|(a, b)| tr!("spacing-pair", first = a, second = b))
                .collect();
            answer(p, tr!("spacing-crowded", pairs = pairs.join(", ")))
        }
        Check::Failed => answer(p, tr!("spacing-failed")),
        _ => View::Empty,
    }
}
```

### Numbers and dates

A number given to a placeholder is written as the user writes numbers: 1,234.5 in English, 1.234,5 in German. For a number the code writes itself, `NumberFormat::current()` gives the user's format. The table reads it while it builds:

<!-- sample: src/bin/chapter-09.rs#spacing -->
```rust
// Numbers in the user's way: "12.5" in English, "12,5" in German.
let numbers = NumberFormat::current();
```

Each spacing is then shown with at most one figure after the decimal mark:

<!-- sample: src/bin/chapter-09.rs#spacing-cell -->
```rust
// At most one figure after the decimal mark.
_ => tr!("spacing-cm", spacing = numbers.decimal(plant.spacing.into(), 1)),
```

The number is given to the message as text, so it is not written again. `DateFormat::current()` does the same for dates and times, with the order, the names of the months and days, and the clock of the user's region. Dovetail's number and date fields already read and write them this way.

### Choosing the language

`Localised` gives a locale to everything inside it, as `Theme` gives a theme. Garden Planner puts one round the whole application:

<!-- sample: src/bin/chapter-09.rs#app -->
```rust
/// The whole application: the planner, in the theme chosen in its
/// settings, and in `locale`, or the system's language when it is `None`.
/// Recent files, unsaved work and the windows' places are kept in
/// `settings`.
#[component]
fn App(
    #[prop(default)] settings: Option<PathBuf>,
    #[prop(default)] locale: Option<Locale>,
) -> View {
    let kept = use_state(|| kept_settings(settings.as_deref())).get();
    let mode = kept.setting("theme", ThemeMode::System);
    // Everything inside `App` can read the choice with `use_context`.
    provide_context(ThemeChoice(mode));
    // Made once: a theme with extensions is the same theme only while it
    // has the same extensions, not equal ones.
    let (light, dark) = use_state(|| {
        (
            garden_theme(Brightness::Light),
            garden_theme(Brightness::Dark),
        )
    })
    .get();
    ui! {
        Localised {
            locale: locale,
            Theme {
                data: light,
                dark: Some(dark),
                mode: mode.get(),
                Planner { settings: settings, kept: kept }
            }
        }
    }
}
```

- **With no locale,** as `main` leaves it, it follows the system: the language the user reads the system in for messages, and their region's settings for numbers and dates. When the user changes them, the planner changes too.
- **With a locale,** such as `Locale::parse("de").ok()`, it uses that one for both. An application that lets its users choose a language does this. The self-test opens a second planner in German this way.

Dovetail's own words, such as Undo, the File menu's commands and the buttons of its dialogs, come from its own message files, in the same languages.

### Right to left

Arabic and Hebrew are read from right to left, and in those languages the layout is mirrored. Rows run from the right, alignment and padding are mirrored, scroll bars move to the left, and icons that point a way, such as Undo and Redo, point the other way. Keys that move across, such as Left and Right in tabs and menus, still move towards the side they name.

Garden Planner needs no change for this. The plan is not mirrored: a canvas draws by its own coordinates, and a plan of the garden looks the same in any language.

### Trying it

`DOVETAIL_LOCALE` makes a program run in a locale, whatever the system's language:

```sh
DOVETAIL_LOCALE=ar cargo run -p example-guide --bin chapter-09
```

In PowerShell, set it first with `$env:DOVETAIL_LOCALE = "ar"`. Try `de` for German, and a language with no messages, such as `fr`, to see English, with French numbers.

Tests run in English, whatever the system's language, so they give the same result on every computer. `Options::default().in_locale(..)` runs a `TestUi` in another locale. Chapter 10's program has a test that runs the planner in German.

## What is still to come

Text made outside a build, such as the name of a step for Undo, which Garden Planner makes when a command runs, is in the system's language, even when `Localised` chooses another. Most applications follow the system, and are not affected.

Garden Planner's file format writes numbers with a full stop for the decimal point, in every language. That is right: a file must open on any computer, so formats for people belong in the user interface, not in files.

## What you have

A plan that can be used from the keyboard, says what it shows and how to use it, and moves only when motion is wanted. Plant names can be in any language, and Garden Planner's own words are in English, German and Arabic, chosen by the system or by the application. The program is [`chapter-09.rs`](../../examples/guide/src/bin/chapter-09.rs).

Next: [Testing](10-testing.md), where Garden Planner's behaviour is checked by tests that run without a window.
