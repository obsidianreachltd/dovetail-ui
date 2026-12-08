//! Garden Planner at the end of chapter 3, "Layout, text and theming": the
//! plants in a panel on the left, the chosen plant's details on the right,
//! and a choice of light, dark or the system's theme, made from the
//! planner's own green and shared through context.
//!
//! - `cargo run -p example-guide --bin chapter-03` opens it.
//! - `cargo run -p example-guide --bin chapter-03 -- --self-test` adds,
//!   chooses and removes plants, and changes the theme, in a real window.

use dovetail::prelude::*;
// guide: imports
use dovetail::controls::Select;
use dovetail::theme::{Brightness, Theme, ThemeData, ThemeMode, theme};
use dovetail::{Edges, Element, ElementKind, Length, Role, Style};
use dovetail::{provide_context, use_context};
// guide: end

/// A plant in the garden.
#[derive(Clone, Debug, PartialEq)]
struct Plant {
    name: String,
}

/// How many plants there are, in words.
fn count_text(count: usize) -> String {
    match count {
        0 => "No plants yet".to_string(),
        1 => "1 plant".to_string(),
        n => format!("{n} plants"),
    }
}

// guide: modes
/// The theme modes, in the order the menu shows them.
const MODES: [(&str, ThemeMode); 3] = [
    ("System", ThemeMode::System),
    ("Light", ThemeMode::Light),
    ("Dark", ThemeMode::Dark),
];
// guide: end

// guide: leaf
/// Garden Planner's own green, which its themes are made from.
const LEAF: Color = Color::hex(0x3a7d44);
// guide: end

// guide: choice
/// The theme the user chose, as an index into `MODES`. `App` provides it,
/// and the components inside it read it with `use_context`.
#[derive(Clone, Copy)]
struct ThemeChoice(Signal<usize>);
// guide: end

// guide: panel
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
            radius: t.shapes.large.into(),
            ..Style::default()
        })
        .children(std::iter::once(heading).chain(children))
        .into()
}
// guide: end

// guide: danger
/// The theme around the component that is building, with its error
/// colours in place of its primary ones, for a button that destroys
/// something.
fn danger() -> ThemeData {
    let mut t = theme();
    t.colors.primary = t.colors.error;
    t.colors.on_primary = t.colors.on_error;
    t
}
// guide: end

// guide: row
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
// guide: end

#[component]
fn Planner() -> View {
    // guide: use-choice
    let ThemeChoice(mode) = use_context().expect("App provides the theme choice");
    // guide: end
    let plants = use_state(Vec::<Plant>::new);
    let name = use_state(String::new);
    // guide: chosen
    let chosen = use_state(|| None::<usize>);
    // guide: end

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
                chosen: chosen.get() == Some(i),
                on_choose: move |()| chosen.set(Some(i)),
            }
        }
    });
    let list = panel(
        "Plants",
        Length::Fixed(260.0),
        vec![
            ui! {
                Row {
                    TextField {
                        value: name.get(),
                        label: "Plant name",
                        width: 150.0,
                        on_change: move |text| name.set(text),
                    }
                    Button { text: "Add", kind: ButtonKind::Filled, on_click: add }
                }
            },
            ui! { Text { value: count_text(plants.get().len()) } },
            // guide: scroll
            // The rows fill the rest of the panel, and scroll when there
            // are more than it can show.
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
                .into(),
            // guide: end
        ],
    );

    // guide: details
    let t = theme();
    let details = match chosen.get().and_then(|i| plants.get().get(i).cloned()) {
        Some(plant) => vec![
            ui! { Text { value: plant.name, size: Some(t.text.headline.size) } },
            ui! {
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
            },
        ],
        None => vec![ui! {
            Text {
                value: "Choose a plant to see it here.",
                color: Some(t.colors.on_surface_variant),
            }
        }],
    };
    // guide: end

    // guide: layout
    let body: View = Element::new(ElementKind::Row)
        .style(Style {
            width: Length::Fill,
            grow: 1.0,
            padding: Edges::all(t.spacing.of(4.0)),
            gap: t.spacing.of(4.0),
            ..Style::default()
        })
        .children([list, panel("Details", Length::Fill, details)])
        .into();
    // guide: end

    // guide: menu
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
    // guide: end
}

// guide: theme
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
// guide: end

/// The row along the top: the application's name, and `menu` at the end.
fn toolbar(menu: View) -> View {
    let t = theme();
    Element::new(ElementKind::Row)
        .style(Style {
            width: Length::Fill,
            padding: Edges::xy(t.spacing.of(4.0), t.spacing.of(2.0)),
            gap: t.spacing.of(2.0),
            ..Style::default()
        })
        .children([
            ui! { Text { value: "Garden Planner", size: Some(t.text.title.size) } },
            Element::new(ElementKind::Box)
                .style(Style {
                    grow: 1.0,
                    ..Style::default()
                })
                .into(),
            menu,
        ])
        .into()
}

fn main() {
    if std::env::args().any(|a| a == "--self-test") {
        self_test::run();
        return;
    }
    dovetail::set_identity(dovetail::identity!());
    if let Err(error) = dovetail::run("Garden Planner", ui! { App {} }) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

mod self_test {
    use dovetail::Role;
    use dovetail::prelude::*;
    use dovetail_testing::windows::{TestWindow, TestWindows};
    use dovetail_testing::{role, text};

    fn add(t: &mut TestWindows, w: TestWindow, name: &str) {
        t.click(w, role(Role::TextInput).label("Plant name"));
        t.type_text(w, name);
        t.click(w, role(Role::Button).label("Add"));
    }

    pub fn run() {
        let mut t = TestWindows::new();
        let w = t.open("Garden Planner", (720.0, 480.0), ui! { super::App {} });
        t.find(w, text("Choose a plant to see it here."));
        add(&mut t, w, "Tomato");
        add(&mut t, w, "Basil");
        t.find(w, text("2 plants"));
        t.click(w, role(Role::ListBoxOption).label("Basil"));
        assert!(
            t.find(w, role(Role::ListBoxOption).label("Basil")).is_on() == Some(true),
            "Basil is shown as chosen"
        );
        t.find(w, role(Role::Button).label("Remove"));
        println!("PASS  pressing a plant chooses it and shows its details");
        t.click(w, role(Role::Button).label("Remove"));
        t.find(w, text("1 plant"));
        t.find(w, text("Choose a plant to see it here."));
        println!("PASS  Remove takes away the chosen plant");
        t.click(w, role(Role::ComboBox).label("Theme"));
        t.click(w, role(Role::ListBoxOption).label("Dark"));
        t.wait_until("the theme menu shows Dark", |t| {
            t.find(w, role(Role::ComboBox).label("Theme")).value() == Some("Dark")
        });
        println!("PASS  the theme can be made dark");
        for i in 1..=14 {
            add(&mut t, w, &format!("Plant {i}"));
        }
        let list = t.find(w, role(Role::ListBox).label("Plants")).rect();
        let last = || role(Role::ListBoxOption).label("Plant 14");
        assert!(
            t.find(w, last()).rect().y > list.y + list.height,
            "the last row is out of sight"
        );
        t.scroll(w, role(Role::ListBox).label("Plants"), 0.0, 2000.0);
        t.wait_until("the last row scrolls into sight", |t| {
            let r = t.find(w, last()).rect();
            r.y + r.height <= list.y + list.height + 0.5
        });
        println!("PASS  the list scrolls when it is longer than its panel");
        t.close(w);
    }
}
