# Files from the system: prototype report

This report answers the open questions in the [M21 plan](../milestones/plans/M21-files-from-the-system.md):

- where is the pointer while files from another program are dragged over a window?
- can a window refuse files on part of it?
- can files be dragged out to other programs, and is the source told how the drag ended?
- how does a second copy of an application hand its files to the first?
- do macOS's open-file events reach the application, including the files it was opened with?

[D0032](../decisions/D0032-files-from-the-system.md) decides them, with this report as its evidence.

The code is in `prototypes/file-drop`. It is throw-away code, but it stays in the repository so these results can be checked again. Its `unsafe` code lives in `dovetail-desktop`'s platform modules, as [D0013](../decisions/D0013-scoped-unsafe-for-platform-code.md) requires: `platform/windows_files.rs`, `platform/macos_files.rs` and `XQueryPointer` in `platform/x11_windows.rs`. The prototype reaches them through `dovetail_desktop::prototype_files`, which is hidden from the documentation and, since M30, there only with the `prototypes` feature and will be replaced by M21's real interface.

Run it by hand:

```sh
cargo run -p prototype-file-drop -- --target own
cargo run -p prototype-file-drop -- --target winit
cargo run -p prototype-file-drop -- --target own --drag ole
cargo run -p prototype-file-drop -- some-file.txt
```

The left half of each window takes files, and turns green while they are over it. The right half refuses them, and turns red. A drop flashes blue. Press and drag inside a window to drag a file out. Every event is logged to stderr, and also added to `dovetail-file-drop.log` in the temporary folder (`$TMPDIR` on macOS, `%TEMP%` on Windows, `/tmp` on Linux), with each copy's process id.

For the checks of files opened from the file manager, package the prototype with M27's command. It declares its own file type, `.filedrop`, so no other application's files are touched:

```sh
cd prototypes/file-drop
cargo run -p dovetail-cli --bin dovetail -- build --package
```

Install the package from `target/dovetail/package`, make an empty file such as `test.filedrop`, and open it from the file manager. Then read the log file.

Run it without a person with `--check`. On Windows it moves the pointer and presses the primary button inside its own windows, so leave the mouse alone for about 15 seconds. It checks that its window is in front before it moves the pointer, and always lets the button go.

## The question

winit 0.30.13 gives three file events: `HoveredFile` when files come over a window, `DroppedFile` when they are let go, and `HoveredFileCancelled` when they leave. It never says where the pointer is:

- **Windows:** its drop target's `DragOver` ignores the point it is given.
- **X11:** it reads `XdndPosition`, but the code that would decode the point is commented out, and `HoveredFile` is sent only the first time.
- **macOS:** its window delegate has `draggingEntered:` and `performDragOperation:`, but no `draggingUpdated:`.
- **Wayland:** it has no file drops at all.

While another program's drag is running, the window gets no `CursorMoved` either: the system's drag loop holds the pointer. So a Dovetail drop target cannot be found under the pointer from winit alone, and no part of a window can refuse a drop.

winit also does not pass on macOS's `application:openURLs:`, has no way to drag files out, and has nothing for a single running copy.

## The design tried

Two ways of finding the pointer, chosen with `--target`:

- **`winit`:** keep winit's file events, and read the pointer from the system when each one comes, and 60 times a second while files are over the window. `GetCursorPos` on Windows, `mouseLocationOutsideOfEventStream` on macOS, and `XQueryPointer` on X11. This works on all three, but the window cannot refuse a drop on part of it.
- **`own`:** take the point from the system's own drag messages.
  - On Windows, the window is made without winit's drop target (`with_drag_and_drop(false)`), and a drop target of our own is registered: a COM object written by hand with `IDropTarget`'s seven methods. It reads the paths from the data object's `CF_HDROP`, gets the point in `DragEnter`, `DragOver` and `Drop`, and answers copy or nothing for that point.
  - On macOS, `draggingUpdated:` is added to winit's window delegate class with `class_addMethod`. AppKit then asks it on every move where the files are, and it answers copy or nothing. winit's own methods still send its file events for entering, dropping and leaving.

Dragging out, on Windows:

- the shell makes a data object for the files with `SHCreateDataObject`;
- `--drag shell` runs the drag with `SHDoDragDrop`, which has its own drop source and shows the files' picture;
- `--drag ole` runs it with OLE's `DoDragDrop` and a small drop source of our own, with no picture.

One running copy:

- **Windows:** the first copy makes the named pipe `\\.\pipe\NAME` with `FILE_FLAG_FIRST_PIPE_INSTANCE`, so only one copy can own it. A later copy opens the pipe as a file, writes its folder and arguments, and ends.
- **Linux and macOS:** a Unix socket in `$XDG_RUNTIME_DIR`, or the temporary folder, readable only by the user. This needs no `unsafe`. A later copy that cannot connect removes the socket and takes its place, so a socket left by a crashed copy never stops the application starting.
- **The message:** `dovetail-open 1`, the folder, then each argument, each ending in a zero byte.

macOS open-file events: `application:openURLs:` is added to winit's application delegate after the event loop is made and before it runs. Files that come before the application asks for them are kept.

## Results

Run on 2026-11-30, on Windows 11 with one monitor at a scale of 1. `--check` passed:

| Check | Result |
|---|---|
| A second copy with a file | It reached the first copy through the pipe in 87 ms from starting, with the whole path, and ended with code 0. |
| Our drop target, files let go on the left half | `Enter` and `Drop` with the file's path, both at exactly the point the pointer was moved to. The drag out reported a copy. |
| Our drop target, files let go on the right half | `Enter` at the exact point, answered "no", then `Leave`. `Drop` was not called. |
| The same, with the button held through the drag | `Enter`, `Over` while the button was held, then `Drop` or `Leave` when it was let go. |
| winit's events, both halves | `HoveredFile` and `DroppedFile` with the path. The pointer read from the system matched the point. winit took the drop on both halves: it cannot refuse one. |
| `CursorMoved` while files were over a window | None, with either drop target. |
| The prototype's unit tests (the copies' message) | Passed. |
| Type-checked for Linux and macOS (arm64) | Passed. |

### The data object needs the files' folder

At first the data object was made with no folder and each file's full path. The shell made it without complaint, but neither drop target could read `CF_HDROP` from it. winit's target answered "no" to every drop as a result. Made with the files' folder and each file as an item of that folder, it works. So the files dragged out together must be in one folder, or a data object of our own is needed.

### A refused drop is reported as copied

When our drop target refused files, OLE called `DragLeave` and not `Drop`, as it should. But both `SHDoDragDrop` and `DoDragDrop` still returned `DRAGDROP_S_DROP` with the copy effect. This happened with the button held through a real drag as well as with a drop let go at once.

So a target in the same process cannot tell the source it refused the files. With another program as the target it is different: in the checks by hand on 2026-12-01, a place that refused the file made the log say "given up". So only a refusal by a target in the same process is reported as copied. That case is a Dovetail drag, which never goes through the system. A drag out on Windows can say "dropped" or "given up", and a refusal is "given up".

### Reading the pointer later is wrong when the pointer moves

With winit's events, the pointer is read when the event is handled, not when the drop happened. In two runs where the mouse was moved by hand during the check, the place read was up to 35 pixels from where the files were let go. Our own drop target was given the right place every time, since it comes with OLE's message. Events from the system's drag messages are handled at once, so the gap is short in real use, but it is there.

### Starting a drag needs the press to have arrived

A drag started while the window has not yet seen the button go down sees no button. It then drops at once, where the pointer is. A drag started from the press event itself works. Applications start drags from pointer events, so this matters only for tests. The check starts its held drags from the press, as an application would.

### Checks by hand

| Check | Windows | Linux (X11) | Linux (Wayland) | macOS |
|---|---|---|---|---|
| Drag a file from the file manager over both halves: green and red, the "no" cursor on the right, and a drop only on the left (`--target own`) | Passed, 2026-12-01 | n/a | n/a | Passed, 2026-12-01 |
| The same with `--target winit`: the colour follows the pointer from the readings, and a drop on either half | Passed, 2026-12-01 | Passed, 2026-12-01 | n/a | Passed, 2026-12-01 |
| The pointer readings while dragging match where the pointer is, at a display scale of 1.5 too | Passed, 2026-12-01 | Passed, 2026-12-01 | n/a | Passed, 2026-12-01 |
| Drag a file out to the file manager, the desktop, a text editor, and a place that refuses it: what the log says | Passed, 2026-12-01: copied where taken, "given up" where refused | n/a | n/a | n/a |
| Drag a file out with `--drag ole`: the same, with no picture | Passed, 2026-12-01 | n/a | n/a | n/a |
| Start the prototype, then start it again with a file from another terminal: the first logs the file, the second ends | Passed, 2026-12-01 | Passed, 2026-12-01 | Passed, 2026-12-01 | Passed, 2026-12-01 |
| Kill the first copy, then start again: the new copy becomes the first | Passed, 2026-12-01 | Passed, 2026-12-01 | Passed, 2026-12-01 | Passed, 2026-12-01 |
| Open a file with the prototype from the Finder, before and while it runs: the log shows the file (needs an application bundle) | n/a | n/a | n/a | Passed, 2026-12-01 |
| Wayland: winit gives no file events; check what the system shows when files are dragged over the window | n/a | n/a | Passed, 2026-12-01 | n/a |

## Measurements

- A second copy reached the first and ended in 87 ms on Windows, in a debug build, counting from when the first started it.
- winit's events, read with the pointer 60 times a second, cost one read of the pointer each frame while files are over a window, and nothing otherwise.

## What decides

- **Refusing part of a window** is part of M21's drop targets: a target says whether it takes the files at a point. Only the system's own drag messages can answer that, and they also give the place without the gap. They are our own drop target on Windows and `draggingUpdated:` on macOS.
- **X11** has neither in winit. Reading the pointer while files are over the window works there, but a drop cannot be refused. Answering XDND ourselves would mean taking those messages away from winit, which it does not allow.
- **Wayland** has no file drops in winit 0.30, and Dovetail does not have its own Wayland connection.
- **Dragging out:** the shell's loop gives the files' picture, and OLE's gives nothing more, since neither reports a refusal.
- **One copy:** named pipes and Unix sockets both work and need no new dependency.

## Recommendation

For D0032:

1. **Dropping files in:**
   - Windows: our own drop target, in place of winit's;
   - macOS: `draggingUpdated:` added to winit's window delegate, with winit's own events for entering, dropping and leaving;
   - X11: winit's events, with the pointer read with `XQueryPointer` while files are over the window. A target there cannot refuse part of a window: the drop goes to the target under the pointer, which may still ignore it.
   - Wayland: none, until winit or Dovetail has it. A known gap, recorded in M21's report.
2. **Dragging out:**
   - Windows: the shell's loop (`SHDoDragDrop`), with the files grouped by folder, and `DragEnd` saying only whether the files were dropped or the drag was given up;
   - macOS and X11: a follow-up after M21, unless the checks by hand on macOS are quick to add to.
3. **One copy:** a named pipe on Windows and a Unix socket elsewhere, with the message format above. The pipe's default rights let only the user, the system and administrators write to it.
4. **Opening files on macOS:** `application:openURLs:` added before the loop runs, with early files kept, if the check by hand shows that launch files arrive.
5. **Tests:** dropping files is tested through the window (`TestUi`, `TestWindows`), not through the system. The system's part is tested by this prototype's `--check` and by hand.
