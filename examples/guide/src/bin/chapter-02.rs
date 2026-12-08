//! Garden Planner at the end of chapter 2, "Components and state": a list
//! of plants, with a field and a button to add one, and a button on each
//! to take it away.
//!
//! - `cargo run -p example-guide --bin chapter-02` opens it.
//! - `cargo run -p example-guide --bin chapter-02 -- --self-test` adds
//!   and removes plants in a real window and checks what it shows.

use dovetail::prelude::*;

// guide: plant
/// A plant in the garden.
#[derive(Clone, Debug, PartialEq)]
struct Plant {
    name: String,
}
// guide: end

// guide: count
/// How many plants there are, in words.
fn count_text(count: usize) -> String {
    match count {
        0 => "No plants yet".to_string(),
        1 => "1 plant".to_string(),
        n => format!("{n} plants"),
    }
}
// guide: end

// guide: row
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
// guide: end

// guide: app
#[component]
fn App() -> View {
    // guide: state
    let plants = use_state(Vec::<Plant>::new);
    let name = use_state(String::new);
    // guide: end

    // guide: add
    let add = move |_| {
        let new = name.get().trim().to_string();
        if !new.is_empty() {
            plants.update(|plants| plants.push(Plant { name: new }));
            name.set(String::new());
        }
    };
    // guide: end

    // guide: view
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

            // guide: rows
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
            // guide: end
        }
    }
    // guide: end
}
// guide: end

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
    use dovetail_testing::{label, role, text};

    fn add(t: &mut TestWindows, w: TestWindow, name: &str) {
        t.click(w, role(Role::TextInput).label("Plant name"));
        t.type_text(w, name);
        t.click(w, role(Role::Button).label("Add"));
    }

    pub fn run() {
        let mut t = TestWindows::new();
        let w = t.open("Garden Planner", (480.0, 360.0), ui! { super::App {} });
        t.find(w, text("No plants yet"));
        t.find(w, text("Type a name, then press Add."));
        add(&mut t, w, "Tomato");
        assert!(!t.has(w, text("Type a name")), "the hint has gone");
        t.find(w, text("1 plant"));
        t.find(w, text("Tomato"));
        println!("PASS  a plant typed in the field is added");
        add(&mut t, w, "Basil");
        t.find(w, text("2 plants"));
        assert_eq!(
            t.find(w, label("Plant name")).value(),
            Some(""),
            "the field is emptied"
        );
        println!("PASS  a second plant is added, and the field is emptied");
        let first = t.find_all(w, role(Role::Button).label("Remove"))[0].centre();
        t.click_at(w, first);
        t.find(w, text("1 plant"));
        assert!(!t.has(w, text("Tomato")), "Tomato has gone");
        t.find(w, text("Basil"));
        println!("PASS  Remove takes away its own plant");
        t.close(w);
    }
}
