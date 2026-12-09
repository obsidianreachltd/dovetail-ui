# 10. Testing

Every chapter's program has been checked by its `--self-test`, which drives the program in a real window. In this chapter Garden Planner gains the other kind of test: ordinary Rust tests that run without a window, in a fraction of a second, with `cargo test`.

The program is the same as chapter 9's, with a test module added at the end of the file.

## Two kinds of test

- **Tests without a window**, with `TestUi`, are the most. They build the user interface in memory, lay it out, and let the test click, type and press keys as a user would. They need no screen and no GPU, and the clock moves only when the test says so, so they give the same result every time and on every system.
- **Self-tests**, with `TestWindows`, open real windows. They are few, and check what only a real window shows: that the GPU draws, that a dialog opens, that a drag across the screen works.

Write a test without a window first. Write a self-test only for what one cannot check.

## Tests without a window

The tests go in a module at the end of the file, built only for tests. `dovetail_testing` gives `TestUi`, and the functions that find elements:

<!-- sample: src/bin/chapter-10.rs#tests -->
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use dovetail::{KeyEvent, Modifiers};
    use dovetail_testing::{Options, TestUi, role, text};
```

### Plain functions first

Not everything needs a user interface. The file format is plain functions, so test it as such, including the old version and a file that is not a garden at all:

<!-- sample: src/bin/chapter-10.rs#format -->
```rust
#[test]
fn a_garden_reads_back_what_it_saved() {
    let mut garden = Garden::new();
    garden.plants.push(Plant {
        id: 1,
        name: "Sweet pea".to_string(),
        kind: 1,
        spacing: 15.0,
        perennial: false,
        x: 120.0,
        y: 80.0,
    });
    garden.next_id = 2;
    assert_eq!(Garden::from_text(&garden.to_text()), Ok(garden));
}

#[test]
fn version_1_files_still_open_with_the_plants_in_rows() {
    let text = "dovetail-garden 1\nplant 4 0 30 0 Tomato\nplant 5 2 20 1 Basil\n";
    let garden = Garden::from_text(text).expect("a garden");
    let places: Vec<_> = garden.plants.iter().map(|p| (p.x, p.y)).collect();
    assert_eq!(places, [(50.0, 50.0), (150.0, 50.0)]);
    assert_eq!(garden.next_id, 6);
}

#[test]
fn a_file_that_is_not_a_garden_is_refused() {
    let refused = Garden::from_text("plant 1 0 30 0 Tomato");
    assert_eq!(refused, Err("this is not a garden file".to_string()));
}
```

### The user interface

A small function opens Garden Planner in a `TestUi`, and another adds a plant the way a user does:

<!-- sample: src/bin/chapter-10.rs#planner -->
```rust
/// Garden Planner in a test window. With no settings folder, nothing
/// is read or saved.
fn planner() -> TestUi {
    let options = Options {
        size: (1100.0, 600.0).into(),
        ..Options::default()
    };
    TestUi::with_options(ui! { App {} }, options)
}

/// Adds a plant as a user would: types its name and presses the button.
fn add(ui: &mut TestUi, name: &str) {
    ui.click(role(Role::TextInput).label("Plant name"));
    ui.type_text(name);
    ui.click(role(Role::Button).label("Add plant"));
}
```

A test then reads as what a user does and sees:

<!-- sample: src/bin/chapter-10.rs#add -->
```rust
#[test]
fn adding_a_plant_lists_it_and_undo_takes_it_away() {
    let mut ui = planner();
    ui.find(text("No plants yet"));
    add(&mut ui, "Tomato");
    ui.find(role(Role::Cell).label("Tomato"));
    ui.find(text("1 plant"));
    ui.click(role(Role::Button).label("Undo"));
    ui.find(text("No plants yet"));
    assert!(!ui.has(role(Role::Cell).label("Tomato")));
}
```

- **Find elements by role and label**, as `role(Role::Button).label("Add plant")` does, not by where they are or how they are built. A screen reader finds them the same way, so a test that can find a control shows that a screen reader can too. `text(..)` finds text shown in a label.
- **`find` fails the test**, with a description of the whole window, when nothing matches or more than one thing does. `has` says whether anything matches, for a test that something has gone.
- **Every action builds and lays out** what changed before it returns, so the next line sees the result.

Keys go to whatever has focus, as in a real window:

<!-- sample: src/bin/chapter-10.rs#keys -->
```rust
#[test]
fn the_arrow_keys_move_the_chosen_plant() {
    let mut ui = planner();
    add(&mut ui, "Basil");
    ui.focus(role(Role::Canvas));
    ui.key(NamedKey::ArrowRight);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    ui.press(KeyEvent::named(NamedKey::ArrowDown).with_modifiers(shift));
    let plan = ui.find(role(Role::Canvas));
    assert_eq!(
        plan.label(),
        Some("Plan of the garden: 1 plant. Basil chosen, 60 across and 51 down")
    );
}
```

### Time

A `TestUi`'s clock stands still. `ui.advance(duration)` moves it: timers fire as they fall due, and animations run a frame at a time, as at 60 frames a second. Never sleep in a test. Code that runs on the user interface's thread reads the time with `dovetail_core::now()`, which follows the test's clock, so a tooltip's wait or an animation can be tested in no time at all.

Work started with `spawn_task` runs on other threads, in real time. `ui.run_tasks()` waits for it to end and gives its results to its callbacks. Timers from `Task::after` follow the test's clock instead, so they fire only when `advance` reaches them.

`Options` also sets the system's settings for a test, such as less motion and the text size, so a test can check what happens with them.

### Running them

```sh
cargo test -p example-guide --bin chapter-10
```

In your own project, created by `dovetail new`, plain `cargo test` runs them.

## Self-tests

A self-test is a function in the program, run by its `--self-test` argument:

<!-- sample: src/bin/chapter-10.rs#main -->
```rust
/// Garden Planner's main window, at a size of its own, and where it was
/// last time.
#[component]
fn MainWindow(settings: Option<PathBuf>) -> View {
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

fn main() {
    if std::env::args().any(|a| a == "--self-test") {
        self_test::run();
        return;
    }
```

`TestWindows` is in `dovetail-testing`, like `TestUi`, but it opens real windows, and the self-test is part of the program rather than a test. So the project needs `dovetail-testing` under `[dependencies]`, not only `[dev-dependencies]`, with its `windows` feature turned on: `features = ["windows"]`. A project made by `dovetail new` has this already, with a small self-test to extend. The self-test is then built into the program, but it runs only when asked for. To leave it out of the program you ship, put it behind a Cargo feature of your own.

It opens the application's root in a real window with `TestWindows`, and drives it much as `TestUi` does. Two helpers that find places on the plan are left out here:

<!-- sample: src/bin/chapter-10.rs#self-test -->
```rust
mod self_test {
    use dovetail::NamedKey;
    use dovetail::Role;
    use dovetail::controls::Camera;
    use dovetail::locale::Locale;
    use dovetail::prelude::*;
    use dovetail_testing::windows::{TestWindow, TestWindows};
    use dovetail_testing::{role, text};

    fn add(t: &mut TestWindows, w: TestWindow, name: &str) {
        t.click(w, role(Role::TextInput).label("Plant name"));
        t.type_text(w, name);
        t.click(w, role(Role::Button).label("Add plant"));
    }

    pub fn run() {
        let dir = std::env::temp_dir().join(format!("garden-guide-10-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder for the test");
        let mut t = TestWindows::new();
        let settings = Some(dir.clone());
        let w = t.open(
            "Garden Planner",
            (1100.0, 600.0),
            ui! { super::App { settings: settings } },
        );
        add(&mut t, w, "Tomato");
        add(&mut t, w, "Basil");
        let description = t
            .find(w, role(Role::Canvas))
            .description()
            .map(str::to_string);
        assert!(description.is_some_and(|d| d.starts_with("Arrow keys")));
        println!("PASS  the plan says how to use it from the keyboard");
```

- **Input goes through the window**, not through the system, so a self-test does not move your mouse or type into other programs, and it can run while you work.
- **`wait_until`** waits for something that takes real time, such as a frame drawn by the GPU, and fails with what the window received if it does not happen in time.
- **Use a folder of your own** for anything saved, here a fresh one in the system's temporary folder, so a self-test never touches the user's settings.

Run it with:

```sh
cargo run -p example-guide --bin chapter-10 -- --self-test
```

On Linux in CI, where there is no screen, run it under a virtual one with `xvfb-run`. Dovetail's own CI runs every chapter's self-test, and several examples', on Windows, Linux and macOS.

## What you have

Tests of the file format and of the user interface that run in a fraction of a second, and a self-test for what needs a real window. The program is [`chapter-10.rs`](../../examples/guide/src/bin/chapter-10.rs). There is more on testing, including pictures of what is drawn, in [Testing](../architecture/testing.md).

Next: [Packaging](11-packaging.md), where Garden Planner becomes something people can install.
