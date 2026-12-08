# 1. Getting started

In this chapter you install Rust and the `dovetail` command, make a new application, and run it. At the end you have a window with a button that counts its clicks, and you know what each file in the project is for.

## What you need

- **Rust 1.89 or later**, installed with [rustup](https://rustup.rs).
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

Now run it:

```sh
dovetail dev
```

A window opens with "Clicked 0 times" and a button. Click the button, and the count goes up.

`dovetail dev` builds and runs the application, then builds and starts it again whenever you save a file in `src/`, `messages/` or `assets/`, or `Cargo.toml`. Try it: leave the window open, change `Click me` to `Count` in `messages/en.ftl`, and save. The window closes and opens again with the new text. Stop `dovetail dev` with Ctrl+C.

## What is in the project

`dovetail new` made five files:

| File | What it is for |
|---|---|
| `Cargo.toml` | The Rust package: its name, its version, and what it depends on. |
| `src/main.rs` | The application. |
| `messages/en.ftl` | The words the window shows, in English. |
| `icon.svg` | The application's icon, used when it is packaged. |
| `.gitignore` | Keeps the build folder, `target`, out of version control. |

### Cargo.toml

`Cargo.toml` is an ordinary Cargo manifest, with three parts that matter here:

- **`[dependencies]`** has `dovetail`, which is the `dovetail-ui` package, used in code as `dovetail`. It names the Dovetail your `dovetail` command came from. For a command installed from a copy of the repository, that is the copy, by path. For a released command, it is that release: until the crates are published, the Dovetail repository at the release's tag, which the first build downloads.
- **`[dev-dependencies]`** has `dovetail-testing`, for tests.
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
- **The test at the end** runs `App` with no window, finds the text as a screen reader would, and clicks the button.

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

A message is a name, `=`, and its text. `clicked` takes the count and chooses its words by it, so one click reads "Clicked 1 time". The file is in [Fluent](https://projectfluent.org), and [chapter 9](09-accessibility-and-localisation.md) adds German and Arabic. To keep their samples short, chapters 2 to 8 write their words straight into the code, and chapter 9 moves them back into these files.

## Run the tests

```sh
cargo test
```

The test opens no window, so it runs anywhere, including on a build server.

## Build it for others

```sh
dovetail build --release
```

This makes an optimised build and prints where the program is. To make an installer instead, use `dovetail build --package`, which [chapter 11](11-packaging.md) explains.

## What you have

A window with a button that counts its clicks. The program, as `dovetail new` made it, is [`chapter-01.rs`](../../examples/guide/src/bin/chapter-01.rs).

Next: [Components and state](02-components-and-state.md), where the counter becomes a list of plants.
