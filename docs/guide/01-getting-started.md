# 1. Getting started

In this chapter you install Rust and the `dovetail` command, make a new application, and run it. At the end you have a window with a button that counts its clicks, and you know what each file in the project is for.

## What you need

- **Rust**, installed with [rustup](https://rustup.rs). A new project names the Rust version it builds with, and rustup installs that version the first time you build.
- **A graphics driver** that supports Vulkan, DirectX 12 or Metal. Almost every computer made in the last ten years has one.
- **Your system's build tools:**
  - **Windows:** the Microsoft C++ build tools, which rustup offers to install. Rust must build for MSVC, which is rustup's default on Windows. If you changed it, set it back with `rustup set default-host x86_64-pc-windows-msvc`.
  - **macOS:** Apple's command-line tools. Install them with `xcode-select --install`.
  - **Linux:** a C compiler and the libraries for windows and the keyboard. On Debian and Ubuntu, install them with:

    ```sh
    sudo apt install build-essential libxkbcommon-x11-0 libx11-xcb1 libxcursor1 libxi6 libxrandr2 mesa-vulkan-drivers
    ```

## Install the `dovetail` command

Dovetail has not been released yet. Until it is, install the command from a copy of its repository:

```sh
git clone https://github.com/obsidianreachltd/dovetail-ui.git
cd dovetail-ui
cargo install --path crates/dovetail-cli
```

Projects that this command makes use that copy by path. To move to newer work, pull the latest changes in the copy and run `cargo install` again.

Check that it works:

```sh
dovetail --help
```

`--help` after a command, such as `dovetail new --help`, shows that command's options.

### Once there is a release

From the first release, one line installs the command. It installs it for you alone, with no administrator, and adds it to your `PATH`.

On macOS and Linux:

```sh
curl -fsSL https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://github.com/obsidianreachltd/dovetail-ui/releases/latest/download/install.ps1 | iex
```

Open a new terminal afterwards, so it finds `dovetail`. If you would rather read the script first, download it from the same address, read it, and run it.

A command installed this way updates itself:

- **`dovetail update`** installs the latest release over it.
- **`dovetail update <version>`**, such as `dovetail update 0.2.0`, installs that release instead, newer or older.
- **`dovetail update --check`** only says whether there is a newer release, and installs nothing.

A command installed from a copy of the repository does not update itself, and `dovetail update` says so. Your projects keep the version of Dovetail they name in their `Cargo.toml` until you change it, whichever way you update the command. To use a copy of the repository with a released command, `dovetail new --path <the copy>` makes a project that uses that copy.

## Make an application

Go to the folder where you keep your projects, and make one called `garden`:

```sh
dovetail new garden
cd garden
```

To make it in a folder you already have, such as an empty repository, go into the folder and run `dovetail new .`. The project takes the folder's name.

Now run it:

```sh
dovetail dev
```

A window opens with "Clicked 0 times" and a button. Click the button, and the count goes up.

`dovetail dev` builds and runs the application, then builds and starts it again whenever you save a file in `src/`, `messages/` or `assets/`, or `Cargo.toml`. Try it: leave the window open, change `Click me` to `Count` in `messages/en.ftl`, and save. The window closes and opens again with the new text. Stop `dovetail dev` with Ctrl+C.

## What is in the project

`dovetail new` made nine files:

| File | What it is for |
|---|---|
| `Cargo.toml` | The Rust package: its name, its version, and what it depends on. |
| `src/main.rs` | The application. |
| `messages/en.ftl` | The words the window shows, in English. |
| `icon.svg` | The application's icon, used when it is packaged. |
| `.gitignore` | Keeps the build folder, `target`, out of version control. |
| `rust-toolchain.toml` | The Rust version the project builds with. |
| `rustfmt.toml` | How `cargo fmt` lays out the code: rustfmt's own style, as in this guide. |
| `AGENTS.md` | Instructions for coding agents, such as Claude Code, Codex and Cursor: the framework's rules, how to test, and the commands to run. |
| `CLAUDE.md` | Points Claude Code, which reads this file rather than `AGENTS.md`, to `AGENTS.md`. |

### Cargo.toml

`Cargo.toml` is an ordinary Cargo manifest, with three parts that matter here:

- **`[dependencies]`** has `dovetail`, which is the `dovetail-ui` package, used in code as `dovetail`. It names the Dovetail your `dovetail` command came from. For a command installed from a copy of the repository, that is the copy, by path. For a released command, it is that release: until the crates are published, the Dovetail repository at the release's tag, which the first build downloads.
- **`dovetail-testing`**, also in `[dependencies]`, is for the tests and the self-test. Its `windows` feature opens real windows for the self-test. Because the self-test is part of the program, it is not a dev-dependency.
- **`[package.metadata.dovetail]`** says who the application is: its name, its id, its publisher and its icon. The system uses these while the application runs and when it is installed. [Chapter 11](11-packaging.md) covers them.

The project ends with an empty `[workspace]` table, so it builds on its own even inside another Cargo workspace.

### src/main.rs

This is the whole application. It starts with a comment that links to this guide, left out here:

<!-- sample: src/bin/chapter-01.rs#whole -->
```rust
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
```

Read it from the bottom up:

- **`messages!()`** reads the files in `messages/` into the program, and `tr!` finds a message in them by its name, such as `tr!("click-me")`.
- **`main`** sets the application's identity from `Cargo.toml`, then calls `dovetail::run`, which opens one window titled `garden` showing the `App` component. It returns when the window closes.
- **`App`** is a *component*: a function, marked with `#[component]`, that returns a `View`, which is what to show.
- **`use_state(|| 0)`** makes a piece of state, the count, that starts at 0 and is kept while the window is open.
- **`ui! { ... }`** describes what to show: a `Column` with a `Text` and a `Button` in it, one below the other.
- **`count.get()`** reads the count, which `tr!` puts in the message. Because `App` reads the count, Dovetail builds `App` again whenever the count changes.
- **`kind: ButtonKind::Filled`** fills the button with the theme's accent colour, as for the main thing to do. Other buttons are outlined, unless you say otherwise.
- **`on_click`** runs when the button is pressed, with the mouse or the keyboard, and adds 1 to the count.
- **The test** runs `App` with no window, finds the text as a screen reader would, and clicks the button.
- **The self-test** at the end does the same in a real window. `main` runs it instead of the application when the program is started with `--self-test`.

[Chapter 2](02-components-and-state.md) explains each of these in more detail.

### messages/en.ftl

The window's words are kept apart from the code, so they can be translated without changing it:

<!-- sample: messages/en.ftl#first -->
```ftl
# How many times the button was clicked: one or more.
clicked = { $count ->
    [one] Clicked { $count } time
   *[other] Clicked { $count } times
}

click-me = Click me
```

A message is a name, `=`, and its text. `clicked` takes the count and chooses its words by it, so one click reads "Clicked 1 time". The file is in [Fluent](https://projectfluent.org), and [chapter 9](09-accessibility-and-localisation.md) adds German and Arabic. To keep their samples short, chapters 2 to 8 write their words straight into the code, and chapter 9 moves them back into these files. You can work the same way: write plain strings, such as `text: "Save"`, while the application takes shape. To move one into the file, give it a name in `en.ftl`, such as `save = Save`, and write `tr!("save")` in its place. The build checks each name.

### rust-toolchain.toml

This file names the Rust version the project builds with: the one Dovetail was tested with when the project was made. rustup installs it the first time you build. Change it when you want a newer Rust, and fix any new warnings that clippy then gives.

## Run the tests

```sh
cargo test
```

The test opens no window, so it runs anywhere, including on a build server.

The self-test opens a real window, clicks the button, and closes the window again:

```sh
cargo run -- --self-test
```

[Chapter 10](10-testing.md) explains when to write each kind.

## Build it for others

```sh
dovetail build --release
```

This makes an optimised build and prints where the program is. To make an installer instead, use `dovetail build --package`, which [chapter 11](11-packaging.md) explains.

## What you have

A window with a button that counts its clicks. The program, as `dovetail new` made it, is [`chapter-01.rs`](../../examples/guide/src/bin/chapter-01.rs).

Next: [Components and state](02-components-and-state.md), where the counter becomes a list of plants.
