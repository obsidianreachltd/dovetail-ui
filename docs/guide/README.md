# The Dovetail UI guide

This guide takes you from an empty folder to a working desktop application with Dovetail UI. It is for developers who know some Rust and are new to Dovetail. You do not need to know how Dovetail works inside: the [architecture documents](../architecture/overview.md) explain that.

> Dovetail UI has not been released yet. Until it is, you use it from a copy of its repository, and its API may change. Every sample in this guide is checked against the current code each time CI runs, so the samples are always correct for the copy you have.

## The worked example

Through the guide you build **Garden Planner**, a small application for planning what grows where in a garden. Each chapter adds to it:

- a list of plants, then a table of them, with an editor for the chosen one;
- commands, menus, shortcuts and undo;
- gardens saved as `.garden` files;
- panels you can move, and a settings window;
- a plan of the garden, drawn on the GPU;
- tests, and an installer.

The program as it stands at the end of each chapter is in [`examples/guide`](../../examples/guide), one file for each of chapters 1 to 10. Chapter 11 packages the last one. Run any of them from the repository's folder:

```sh
cargo run -p example-guide --bin chapter-04
```

`cargo run -p example-guide` runs the finished program. Each one also takes `--self-test`, which drives its own window and checks what it shows. [Chapter 10](10-testing.md) explains how.

## Chapters

1. [Getting started](01-getting-started.md): installing, `dovetail new`, `dovetail dev` and `dovetail build`.
2. [Components and state](02-components-and-state.md): `#[component]`, `ui!`, `use_state`, signals and events.
3. [Layout, text and theming](03-layout-text-and-theming.md): rows and columns, sizes and space, text, and the theme.
4. [Controls and data views](04-controls-and-data-views.md): text fields, menus, number fields, check boxes, and a table.
5. [Commands, menus, shortcuts and undo](05-commands-and-undo.md): one action, in a menu, a toolbar and a shortcut, that can be undone.
6. [Documents](06-documents.md): saving and opening, unsaved changes, recovery after a crash, and files from the system.
7. [Windows](07-windows.md): more than one window, a settings dialog, and panels that dock.
8. [A canvas](08-canvas.md): drawing with Dovetail's wgpu, with zooming and clicking.
9. [Accessibility and localisation](09-accessibility-and-localisation.md): screen readers, the keyboard, less motion, text in any language, and translations.
10. [Testing](10-testing.md): tests without a window, and self-tests in a real one.
11. [Packaging](11-packaging.md): an installer for each system.

## How the samples stay correct

Each Rust, TOML and Fluent sample in a chapter is copied from one of the programs in `examples/guide`. A sample may leave out lines that do not matter to what the chapter explains, and the text says so; the program has them all. A comment before the sample, which GitHub does not show, says which file and which part. A test in `cargo test --workspace` fails if a sample and its source differ, so a sample cannot go out of date without the build saying so.
