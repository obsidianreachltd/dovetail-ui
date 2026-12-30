# Examples

Each folder here is a small program that shows one part of Dovetail UI. Each is its own package in the workspace, named `example-<folder>`.

## Running an example

Run an example from the repository root:

```sh
cargo run -p example-counter
```

Most examples also take options after `--`:

| Option | What it does |
|---|---|
| `--self-test` | Drives the example's window by itself, checks what it shows, and exits with a failure code if a check fails. Every example has one. |
| `--bench` | Measures speed. Use it with `--release`. Only `example-data`, `example-gpu-canvas` and `example-document-editor` have it. The editor's also starts its window, to time start-up and read the memory in use. |

```sh
cargo run -p example-counter -- --self-test
cargo run --release -p example-data -- --bench
```

### Running every self-test

Run every example's self-test after a change to windows, layout or painting (see [CONTRIBUTING.md](../CONTRIBUTING.md#other-tests-and-tools)). The guide has a program for each chapter, so they are run apart. `cargo run -p example-guide` runs only the last, chapter 10.

In a POSIX shell, from the repository root:

```sh
export DOVETAIL_LOCALE=en-US
for d in examples/*/; do
  n=$(basename "$d")
  [ "$n" = guide ] || cargo run -p "example-$n" -- --self-test || echo "FAILED: $n"
done
for n in 01 02 03 04 05 06 07 08 09 10; do
  cargo run -p example-guide --bin "chapter-$n" -- --self-test || echo "FAILED: chapter-$n"
done
```

In PowerShell:

```powershell
$env:DOVETAIL_LOCALE = "en-US"
Get-ChildItem examples -Directory -Exclude guide | ForEach-Object { cargo run -p "example-$($_.Name)" -- --self-test; if ($LASTEXITCODE) { "FAILED: $($_.Name)" } }
1..10 | ForEach-Object { $n = "chapter-{0:00}" -f $_; cargo run -p example-guide --bin $n -- --self-test; if ($LASTEXITCODE) { "FAILED: $n" } }
Remove-Item Env:DOVETAIL_LOCALE
```

A self-test opens real windows and sends its clicks and keys to them through Dovetail, not through the system, so the mouse and keyboard stay free. Its windows can still come to the front while it runs.

### The locale

Run the self-tests in English, as the loops above do with `DOVETAIL_LOCALE=en-US`. Many look for English words, such as "Undo", which Dovetail shows in the system's language, so they fail in another. Only a self-test that says so, such as the controls one, passes in any locale.

### On Linux

The examples need the libraries for windows and the keyboard, a Vulkan driver and a font. On Debian and Ubuntu:

```sh
sudo apt install build-essential libxkbcommon-x11-0 libx11-xcb1 libxcursor1 libxi6 libxrandr2 libvulkan1 mesa-vulkan-drivers fonts-dejavu-core
```

Without a display, as in CI, install a display server and a small window manager too:

```sh
sudo apt install xvfb openbox
```

Then run each self-test under both. The window manager is needed to maximise a window, and by the examples with several windows:

```sh
DOVETAIL_LOCALE=en-US xvfb-run -a sh -c 'openbox & sleep 1; cargo run -p example-multi-window -- --self-test'
```

To run them all, put the two loops above in place of the `cargo run` command. They hold no single quotes, so they fit inside the quotes as they are.

## The examples

In rough order, from the simplest:

| Example | Milestone | What it shows |
|---|---|---|
| [`example-window`](window/src/main.rs) | M01 | The smallest program: windows cleared to a colour with wgpu. |
| [`example-counter`](counter/src/main.rs) | M04 | A button and a count, written with `#[component]` and `ui!`. |
| [`example-text-field`](text-field/src/main.rs) | M06, M13 | Text fields on one line and on several, with English and Arabic. |
| [`example-form`](form/src/main.rs) | — | A contact form: labelled fields, a toggle, buttons and checks on what is typed. |
| [`example-controls`](controls/src/main.rs) | M15, M25 | Every everyday control in one window, in light and dark, with toggle buttons, button groups and date, time and colour pickers. |
| [`example-themes`](themes/src/main.rs) | M14 | One window in the light, dark, a custom and the system's theme. |
| [`example-commands`](commands/src/main.rs) | M08 | Commands in menus, a toolbar, shortcuts and command search, with undo. |
| [`example-data`](data/src/main.rs) | M16 | A list, a tree and a table of 100,000 rows each, and a property grid. |
| [`example-images`](images/src/main.rs) | M17 | Images, icons in every control that takes them, and animations. |
| [`example-motion`](motion/src/main.rs) | M18 | The system's settings as they change, and controls that move unless less motion is set. |
| [`example-gpu-canvas`](gpu-canvas/src/main.rs) | M09 | A PCB-like scene drawn with its own wgpu pipeline, with pan, zoom and selection. |
| [`example-docking`](docking/src/main.rs) | M10 | An editor-like window with panels that dock, resize and float. |
| [`example-documents`](documents/src/main.rs) | M11 | A small board of parts kept as a document, with saving, undo and recovery. |
| [`example-multi-window`](multi-window/src/main.rs) | M19 | Several windows that keep their places, a modal settings window, and full screen. |
| [`example-drawing`](drawing/src/main.rs) | M25 | A small drawing tool with a tool palette in a dock panel, toggle commands and menus with ticks. |
| [`example-rich-text`](rich-text/src/main.rs) | M26 | Release notes in a rich text view, and an editor with its formatting toolbar, reading and writing Markdown. |
| [`example-printing`](printing/src/main.rs) | M24 | A short report in a print preview, printed through the system's dialog and saved as PDF. |
| [`example-files`](files/src/main.rs) | M21 | A text viewer that opens files dropped on it, given on its command line, sent by a second copy, or picked from its recent files. |
| [`example-guide`](guide/src/bin/) | M28 | Garden Planner, the [guide](../docs/guide/README.md)'s worked example: a program for each chapter, from an empty window to a packaged application. |
| [`example-tray`](tray/src/main.rs) | M23 | A timer that runs from its tray icon, shows its progress on the taskbar or dock icon, and notifies when it ends. |
| [`example-languages`](languages/src/main.rs) | M22 | A small seed shop in English, German and Arabic, with a menu to change language while it runs. |
| [`example-document-editor`](document-editor/src/main.rs) | R01 | The validation editor, made with `dovetail new`: a small circuit board on a GPU canvas, with a docked inspector, undo, the keyboard, saving, printing and PDF, a long check with taskbar progress and a notification, settings, and recovery after a panic. |

### window

`cargo run -p example-window`

| Key | What it does |
|---|---|
| `N` | Opens another window. |
| `C` | Changes this window's colour. |
| `L` | Destroys the GPU device on purpose, to test recovery. |
| `Esc` | Closes this window. The example stops when the last one closes. |

Each window prints its size and display scale whenever they change.

### counter

`cargo run -p example-counter`

Click "Increment", or press Tab to reach it, then Enter or Space. This is the Counter from [the syntax notes](../docs/architecture/syntax.md).

### text-field

`cargo run -p example-text-field`

Click a field and type. Try selecting, undo, copy and paste, and an input method. The self-test also moves the caret through text that mixes English and Arabic.

### form

`cargo run -p example-form`

Fill it in with the mouse or the keyboard, where Tab moves between the parts, and press Submit. The fields check what is typed.

### controls

`cargo run -p example-controls`

The buttons at the top choose the light or dark theme. The list on the right scrolls. Right-click it, or press Shift+F10 on its button, for a context menu. The Pickers tab has a toggle button, button groups, and date, time and colour pickers. The Cursors tab has a tile for every pointer shape, named as in CSS: move the pointer over one to see that shape. The status bar shows what changed last.

### themes

`cargo run -p example-themes`

The buttons at the top choose the theme. "System" follows the system's light or dark mode, and its high-contrast setting, while the example runs. One section overrides part of the theme, and a badge uses a theme extension.

### commands

`cargo run -p example-commands`

A list editor. Ctrl+I adds an item, Ctrl+Z undoes, F10 opens the menus, and Ctrl+Shift+P searches for a command. On macOS use Command instead of Ctrl, and the menus are in the system's menu bar. Shortcuts can be changed.

### data

`cargo run -p example-data`

- **Left:** a tree of 100 layers with 1,000 shapes each. A layer's shapes are made only when it opens.
- **Middle:** a table of 100,000 parts. Drag a header's edge to resize its column, and press a header to sort by it.
- **Right:** the inspector edits the part the keyboard is on, and Ctrl+Z undoes. Parts dragged from the table can be dropped in the Picked list. The log has 100,000 entries of different heights.

`cargo run --release -p example-data -- --bench` measures how long each view takes to build and to scroll a frame.

### images

`cargo run -p example-images`

A PNG and a JPEG show at their own size, fitted into a square, and filling one. "Load a large image" makes a 4096 × 4096 picture and loads it while the window keeps drawing. Icons show in the menus, the toolbar, a button, the tabs, a tree and a dialog. An animated GIF and an APNG play, and "Pause" stops them.

### motion

`cargo run -p example-motion`

Change less motion, the text size, the caret blink or the double-click time in the system's settings, then come back to the window. The values at the top follow, and so do the controls. The self-test sets each setting inside the program, so it does not touch the system's own.

### gpu-canvas

`cargo run -p example-gpu-canvas`

Click and drag to select, drag with the right button to pan, and turn the wheel to zoom. `cargo run --release -p example-gpu-canvas -- --bench` measures frame times with 10,000 shapes, without a window.

### docking

`cargo run -p example-docking`

Drag tabs to dock panels beside others, into other stacks, or along the edges. A tab dragged out of its tab bar floats in a window that follows the pointer, and docks again where it is let go: over a panel it joins that panel's tabs, and near a panel's edge it goes beside it. Outside the window it stays floating, and Escape puts it back. Right-click a tab, or press Shift+F10 on it, to float or dock it from its menu. When a stack has more tabs than fit, the button at the end of its bar lists the hidden ones. Drag the lines between panels to resize them. F6 moves between panels. The layout is saved in the user's settings folder, or in the file named by `DOVETAIL_DOCK_FILE`, and comes back the next time.

### documents

`cargo run -p example-documents`

Add, move, rename and delete parts. Every edit can be undone. Save, Save As and Open use the system's file dialogs. The title shows `*` while there are unsaved changes, and closing asks first. Unsaved work is kept in the user's settings folder, or in the folder named by `DOVETAIL_RECOVERY_DIR`, and is offered back if the program stops without saving. A panic saves it too, and writes a report beside the log. "Check board" is a long task with progress and Cancel.

### multi-window

`cargo run -p example-multi-window`

"New document" opens a window for each document. "Settings" opens a modal window, which blocks the main window until it closes. F11, or Control+Command+F on macOS, or the Full Screen button makes the main window full screen. The list shows the open windows, and a click brings one to the front.

Every window keeps its place, size and state between runs, in `windows.txt` in the application's settings folder. Closing the main window ends the program on Windows and Linux. On macOS it keeps running, and a click on its Dock icon opens the main window again.

### drawing

`cargo run -p example-drawing`

Choose a tool from the palette on the left, then drag on the canvas to draw. Each tool's letter key is in its tooltip: V, R, L, P and H. Shift with a letter goes through the tools behind one button, and a long press, a right-click or Alt+Down opens them. The View menu and the toolbar turn the grid, snapping and the dark theme on and off. Every drawing can be undone. Drag the Tools tab out to make the palette float. A narrow window puts toolbar buttons behind a More button.

### rich-text

`cargo run -p example-rich-text`

On the left, release notes in a read-only view: select and copy them, click a link, or press Tab to reach the links and Enter to follow one. On the right, an editor with its formatting toolbar. Mod+B, Mod+I and Mod+U turn styles on and off, Enter starts a list item, and Tab and Shift+Tab nest it. Copy and paste keep styles, within the window and with other applications; Mod+Shift+V pastes plain text. Below the editor is its Markdown, kept up to date: type in it and press "Read Markdown" to read it back.

### printing

`cargo run -p example-printing`

A short report, with styled text, a link, an image, a table and a chart, in a print preview. Page Up and Page Down move between pages, and Mod++ and Mod+- zoom. File > Print (Mod+P) and Page Setup show the system's dialogs; Save as PDF asks where to save.

| Option | What it does |
|---|---|
| `--pictures DIR` | Writes the report as a PDF, and each page as a picture of the preview, in `DIR`, for checks by hand. |
| `--print-to NAME --output FILE` | Windows only: prints on the printer `NAME` without the dialog. With "Microsoft Print to PDF", `--output` names the file. |
| `--measure` | Writes a report of about a hundred pages, and says how long it took and how large it is. Use it with `--release`. |

### files

`cargo run -p example-files -- notes.txt`

A text viewer. Drop text files on the page from the file manager: it is highlighted while it would take them, its border turns to the theme's error colour while it would not, and it opens the first text file. Start it again with a file while it runs, and the file opens in the running copy, which comes to the front, while the new copy ends. File > Open uses the system's dialog. File > Open Folder uses its dialog for choosing a folder, and lists the folder's text files beside the page. The recent files in File > Open Recent are kept between runs in `recent.txt` in the application's settings folder. They also go on the system's recent list: the jump list on Windows, once the file type is registered, the Dock menu on macOS, and a file manager's Recent on Linux.

Dropping files works on Windows, macOS and X11. Wayland has no file drops yet (D0032).

### tray

`cargo run -p example-tray`

A ten-second timer with an icon in the system tray, or the menu bar on macOS. The icon's menu starts and stops the timer, shows its window and quits. While the timer runs, its progress shows on the taskbar button or dock icon. When it ends, a notification says so, and a count of timers that ended unseen shows on the button or icon. A click on the notification opens the window, and its Start again button starts the timer again. Closing the window does not end the application: it runs on from its tray icon until Quit.

Some systems need more before they show it all (D0033):

- **Windows:** toasts need a Start menu shortcut with the application's ID. The installer makes one, and so does `dovetail dev`. Without it, a click on a toast may do nothing. When toasts cannot be shown at all, the tray icon shows a balloon instead.
- **macOS:** notifications need an application bundle, signed at least ad hoc. Without one they are only written to the log. `dovetail build --package` signs the bundle ad hoc unless it is given `--no-sign`. macOS refuses notifications from an unsigned bundle, and only the system log says so.
- **Linux:** GNOME shows tray icons only with the AppIndicator extension. The progress and count show in docks that read them, such as Ubuntu's.

### languages

`cargo run -p example-languages`

A small seed shop whose words are messages in [`messages/`](languages/messages/), with a placeholder and a plural. It opens in the system's language, and the Language menu changes it to English, German or Arabic while it runs. Numbers and dates are written as each language writes them. In Arabic the window is mirrored: the menu and the form run from the right. To open it in a language without changing the system's, set `DOVETAIL_LOCALE`, such as `DOVETAIL_LOCALE=ar`. The German and Arabic are drafts until readers of those languages check them.

### guide

`cargo run -p example-guide` runs Garden Planner as the guide leaves it. `cargo run -p example-guide --bin chapter-NN`, with `NN` from `01` to `10`, runs it as it is at the end of that chapter, and each takes `--self-test`. Chapter 11 packages the finished program and has no program of its own.

The [guide](../docs/guide/README.md) explains each one. Its samples are copied from regions of these programs marked `// guide: name` and `// guide: end`, and a test checks that they match (see [CONTRIBUTING.md](../CONTRIBUTING.md#other-tests-and-tools)).

## Environment variables

| Variable | Used by | What it does |
|---|---|---|
| `DOVETAIL_DOCK_FILE` | docking | The file the dock layout is kept in. |
| `DOVETAIL_RECOVERY_DIR` | documents | The folder unsaved work is kept in. |
| `DOVETAIL_LOG` | all | Chooses what the log keeps, such as `warning` or `info,gpu=detail`, and writes it to stderr too ([D0045](../docs/milestones/M29-diagnostics.md)). |
| `DOVETAIL_LOG_INPUT=1` | all | Logs every key, input-method and focus event, the same as `DOVETAIL_LOG=input=detail`. |

## Adding an example

A new example is a folder here with its own `Cargo.toml`, named `example-<folder>`. It needs a `--self-test` that drives its own window with `TestWindows` from `dovetail-testing` ([testing](../docs/architecture/testing.md)). Add it to the tables in this file and in the [root README](../README.md#examples).
