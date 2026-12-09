//! Garden Planner at the end of chapter 1, "Getting started": the project
//! that `dovetail new garden` makes, as it makes it. A test in
//! `dovetail-cli` checks that the two stay the same.
//!
//! - `cargo run -p example-guide --bin chapter-01` opens it.
//! - `cargo run -p example-guide --bin chapter-01 -- --self-test` clicks
//!   through it in a real window and checks what it shows.

// guide: whole
use dovetail::locale::tr;
use dovetail::prelude::*;

// The window's words, from the files in `messages/`: `en.ftl` in English,
// and one for each other language, such as `de.ftl` for German. Windows
// show them in the user's language.
dovetail::locale::messages!();

/// The application's window. Edit it while `dovetail dev` runs: each save
/// rebuilds and restarts it.
#[component]
fn App() -> View {
    let count = use_state(|| 0);

    ui! {
        Column {
            Text {
                value: tr!("clicked", count = count.get()),
                size: Some(24.0),
            }

            Button {
                text: tr!("click-me"),
                kind: ButtonKind::Filled,
                on_click: move |_| count.update(|count| *count += 1),
            }
        }
    }
}

fn main() {
    // `--self-test` drives the program in a real window instead, below.
    if std::env::args().any(|a| a == "--self-test") {
        self_test::run();
        return;
    }
    // The name and id in Cargo.toml's [package.metadata.dovetail].
    dovetail::set_identity(dovetail::identity!());
    if let Err(error) = dovetail::run("garden", ui! { App {} }) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

/// Run these with `cargo test`. They run the window's components with no
/// window, find what is shown as a screen reader would, and click through
/// the window's own input.
#[cfg(test)]
mod tests {
    use super::*;
    use dovetail_testing::{TestUi, label, text};

    #[test]
    fn clicking_the_button_counts() {
        let mut ui = TestUi::new(ui! { App {} });
        ui.find(text("Clicked 0 times"));
        ui.click(label("Click me"));
        ui.find(text("Clicked 1 time"));
    }
}

/// Run this with `cargo run -- --self-test`. It opens the window for real,
/// as the program does, and clicks through the window's own input. Check
/// here only what a test without a window cannot.
mod self_test {
    use dovetail::prelude::*;
    use dovetail_testing::windows::TestWindows;
    use dovetail_testing::{label, text};

    pub fn run() {
        let mut t = TestWindows::new();
        let w = t.open("garden", (400.0, 300.0), ui! { super::App {} });
        t.find(w, text("Clicked 0 times"));
        t.click(w, label("Click me"));
        t.find(w, text("Clicked 1 time"));
        println!("PASS  the button counts its clicks");
        t.close(w);
    }
}
// guide: end
