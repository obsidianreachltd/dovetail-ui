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

Until the first release, Dovetail is used from a copy of its repository. Clone it, then install the `dovetail` command from it:

```sh
git clone https://github.com/obsidianreachltd/dovetail-ui.git
cd dovetail-ui
cargo install --path crates/dovetail-cli
```

New projects use the framework from this copy, so keep it where it is. To update Dovetail, pull the latest changes and run `cargo install` again.

Check that it works:

```sh
dovetail --help
```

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

`dovetail dev` builds and runs the application, then rebuilds and restarts it whenever you save a source file. Try it: leave the window open, change `"Click me"` to `"Count"` in `src/main.rs`, and save. The window closes and opens again with the new text. Stop `dovetail dev` with Ctrl+C.

## What is in the project

`dovetail new` made four files:

| File | What it is for |
|---|---|
| `Cargo.toml` | The Rust package: its name, its version, and what it depends on. |
| `src/main.rs` | The application. |
| `icon.svg` | The application's icon, used when it is packaged. |
| `.gitignore` | Keeps the build folder, `target`, out of version control. |

### Cargo.toml

`Cargo.toml` is an ordinary Cargo manifest, with three parts that matter here:

- **`[dependencies]`** has `dovetail`, which is the `dovetail-ui` package in your copy of the repository, used in code as `dovetail`.
- **`[dev-dependencies]`** has `dovetail-testing`, for tests.
- **`[package.metadata.dovetail]`** says who the application is: its name, its id, its publisher and its icon. The system uses these while the application runs and when it is installed. [Chapter 11](11-packaging.md) covers them.

The project ends with an empty `[workspace]` table, so it builds on its own even inside another Cargo workspace.

### src/main.rs

This is the whole application:

<!-- sample: src/bin/chapter-01.rs#whole -->
```rust
use dovetail::prelude::*;

/// The application's window. Edit it while `dovetail dev` runs: each save
/// rebuilds and restarts it.
#[component]
fn App() -> View {
    let count = use_state(|| 0);

    ui! {
        Column {
            Text {
                value: count.map(|count| format!("Clicked {count} times")),
                size: Some(24.0),
            }

            Button {
                text: "Click me",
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
        ui.find(text("Clicked 1 times"));
    }
}
```

Read it from the bottom up:

- **`main`** sets the application's identity from `Cargo.toml`, then calls `dovetail::run`, which opens one window titled `garden` showing the `App` component. It returns when the window closes.
- **`App`** is a *component*: a function, marked with `#[component]`, that returns a `View`, which is what to show.
- **`use_state(|| 0)`** makes a piece of state, the count, that starts at 0 and is kept while the window is open.
- **`ui! { ... }`** describes what to show: a `Column` with a `Text` and a `Button` in it, one below the other.
- **`count.map(...)`** reads the count to make the text. Because the text reads the count, Dovetail builds `App` again whenever the count changes.
- **`on_click`** runs when the button is pressed, with the mouse or the keyboard, and adds 1 to the count.
- **The test at the end** runs `App` with no window, finds the text as a screen reader would, and clicks the button.

[Chapter 2](02-components-and-state.md) explains each of these in more detail.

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
