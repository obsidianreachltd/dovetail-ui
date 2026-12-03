# 9. Accessibility and localisation

An application is accessible when people can use it however they work: with a screen reader, with the keyboard alone, with larger text, or with less motion on the screen. Most of this comes from Dovetail's controls without any work from you. In this chapter Garden Planner fixes the one part that does not: its own canvas. It also looks at text in other languages, and at what is still to come.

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

The label says what the plan shows now, including the chosen plant and where it is. It is made again on every build, so it is never stale:

<!-- sample: src/bin/chapter-09.rs#label -->
```rust
// The label says what is shown, and changes with it.
let count = count_text(doc.read(|g| g.plants.len())).to_lowercase();
let chosen = chosen.and_then(|id| doc.read(|g| g.plants.iter().find(|p| p.id == id).cloned()));
let label = match chosen {
    Some(p) => format!(
        "Plan of the garden: {count}. {} chosen, {} across and {} down",
        p.name, p.x, p.y
    ),
    None => format!("Plan of the garden: {count}"),
};
```

### Work from the keyboard

The plan takes focus, from Tab or a click, and its keys do what the pointer does:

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
    doc.edit_joined("Move plant", &format!("keys {id}"), |g| {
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
.description(
    "Arrow keys move the chosen plant; Shift moves it less. \
     Plus and minus zoom, 0 shows the whole bed, Escape chooses nothing.",
)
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

## What is still to come

Garden Planner's own text, such as "Add plant" and "Choose a plant to see it here.", is written in English in its code, and so is Dovetail's text in its controls, such as "OK" and "Search commands". Numbers are written one way, with a full stop for the decimal point.

Translating an application is the work of milestone [M22, Localisation](../milestones/overviews/M22-localisation.md), which is not built yet. It will add:

- messages looked up by key, with placeholders and plural forms, in a file for each language;
- Dovetail's own text, translated;
- numbers and dates in the user's format;
- right-to-left layout, which mirrors rows and alignment for Arabic and Hebrew.

Until then, keeping your own text in one place, as `count_text` does, makes it easier to translate later. This chapter will show how once M22 is done.

## What you have

A plan that can be used from the keyboard, says what it shows and how to use it, and moves only when motion is wanted, and plant names in any language. The program is [`chapter-09.rs`](../../examples/guide/src/bin/chapter-09.rs).

Next: [Testing](10-testing.md), where Garden Planner's behaviour is checked by tests that run without a window.
