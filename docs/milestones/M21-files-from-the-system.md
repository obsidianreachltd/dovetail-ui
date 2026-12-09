# M21 — Files from the system

| Field | Value |
|---|---|
| ID | M21 |
| Status | Done |
| Depends on | M11, M19 |
| Last updated | 2026-12-09 |

## Summary

Let files reach an application from outside it: dragged onto a window, given on the command line, opened from the system's file manager, sent by a second copy, and listed as recent files. Users expect dropping and double-clicking a file to open it, and a File menu that lists recent files.

## Scope

- **In:** files dropped from the system onto any element with a drop handler, with a hover state.
- **In:** dragging files out to the file manager and other applications, where the system allows.
- **In:** files on the command line.
- **In:** macOS open-file events, and one running copy that takes a second copy's files.
- **In:** recent files, kept between runs, fed to the system's list, with a section for the File menu.
- **In:** `examples/files`, with a `--self-test`.
- **Out:** registering file types and icons; part of packaging, [M27](M27-packaging.md).
- **Out:** watching files for changes made by other programs.
- **Out:** dragging content other than files to and from the system.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A file dragged from the system onto an element with a drop handler reaches it with its path, on Windows, Linux and macOS. | Met | `files_dropped_through_a_real_window_reach_the_target` (one and two windows); by hand on Windows, macOS, X11. Wayland has no drops in winit 0.30 (known gap). |
| 2 | A file given on the command line, or opened from the file manager on macOS, opens in the application. | Met | `args()` unit tests; by hand on every system; a double-clicked `.board` opened the packaged Board Editor on macOS before and while running. |
| 3 | Starting a second copy with a file opens it in the first copy, and the second copy closes. | Met | Two-copy tests on each system, stale-socket test on Unix; self-test; by hand everywhere. |
| 4 | Opened files appear in the application's recent list and in the system's list where there is one, and the list is kept between runs. | Met | `recent_files_are_kept_in_order_and_between_runs`, the `.xbel` tests, `dovetail-commands/tests/menu_lists.rs`; by hand in each system's list. |
| 5 | The example's self-test checks dropped files, a second copy and the recent list. | Met | `cargo run -p example-files -- --self-test` (9 checks), CI step "Files self-test (M21)" on all three. |

## Decisions

### D0032 — Files from the system: our own drop target on Windows, one copy through a pipe or socket, macOS open-file events, and our own recent list (Accepted, 2026-12-01)

- **Decision:** files from the system become a Dovetail drag of `DroppedFiles`, offered to the drop targets under the pointer. Each system gives the pointer's place its own way. A second copy reaches the first through a named pipe or Unix socket. No new dependency.
- **Dropping in:**
  - Windows: our own `IDropTarget` COM object in `platform/`, registered in place of winit's (`with_drag_and_drop(false)`). It gets the exact point in `DragEnter`, `DragOver`, `Drop`, and answers copy or nothing, so a target can refuse part of a window. The window's thread uses OLE in a single-threaded apartment.
  - macOS: `draggingUpdated:` added to winit's window delegate class (`class_addMethod`), giving the point on each move and answering copy or nothing. winit's events still give enter, drop and leave.
  - X11: winit's events, with the pointer read by `XQueryPointer` every 16 ms while files are over the window. A drop cannot be refused at the system's level.
  - Wayland: none until winit has file drops. The self-test skips it.
- **Dragging out:**
  - Windows: the shell's data object (`SHCreateDataObject`) and loop (`SHDoDragDrop`), which show the files' picture. The data object needs one folder, so only the files in the first file's folder go out. `DragEnd` is `Dropped`, or `Cancelled` when given up or refused (another program's refusal reports as given up).
  - macOS and X11: not done (Follow-up).
- **Command line:** `dovetail::args()` gives `Args { folder, options, files }`, without `--self-test` and macOS's `-psn_…`. Words starting with `-` are options; every word after `--` is a file; relative paths are made whole against the start folder. File types registered by M27 start the application with the file on its command line on Windows and Linux.
- **Opening files:** `application:openURLs:` is added to winit's application delegate before the loop runs. Files are delivered to the handler set from a component with `on_open_files`; files that come before a handler is set are kept. An application queues its own command-line files the same way.
- **One running copy:**
  - `single_instance(name)`, called at the start of `main`, returns `Instance::First` or `Instance::HandedOver` (end). With no name it uses the id from `dovetail::identity()` ([D0035](M27-packaging.md)).
  - Windows: a named pipe made with `FILE_FLAG_FIRST_PIPE_INSTANCE`; its name includes the user's name, since every session sees pipes; default rights let only the user, system and administrators write.
  - Linux and macOS: a Unix socket in `XDG_RUNTIME_DIR` or the temporary folder, user-only. A copy that cannot connect removes a stale socket and takes its place.
  - Message: `dovetail-open 1`, the folder, then each argument, each ending in a zero byte.
  - A second copy that gets no answer in time runs as a copy of its own.
  - The first copy brings its front window forward.
- **Recent files:** our own list in `settings_dir` (`recent.txt`), text with header `dovetail-recent 1`. The system's lists are fed but never read back: `SHAddToRecentDocs` (jump list), `NSDocumentController` recent documents (Dock menu, Open Recent), and freedesktop `recently-used.xbel`, replaced whole by a new file renamed over it, as GLib does (GLib takes no lock).
- **A menu that changes:** `MenuItem::List`, made each time the menu opens, and `MenuItem::Action`, an item that is not a command. Command search finds neither, so it stays free of file names. Menus have no submenus, so recent files are a section of the File menu, not an Open Recent submenu.
- **Why:** winit 0.30.13 gives file drops with no pointer place, stops `CursorMoved` during the system's drag, has no Wayland drops, does not pass on `application:openURLs:`, cannot drag out, and has no single copy.
- **Consequences:**
  - a target refuses part of a window on Windows and macOS, and takes files and Dovetail's own drags the same way;
  - on X11 a drop cannot be refused; on Wayland files cannot be dropped;
  - replacing winit's drop target and adding methods to its macOS classes may break on a winit upgrade; the upgrade checks in CONTRIBUTING.md include the files self-test;
  - an application gets files from the command line, a second copy or the Finder through one handler.
- **Rejected:**
  - winit's events with the pointer read later on Windows and macOS: cannot refuse part of a window, and the place was up to 35 px off.
  - our own XDND target on X11: winit does not let the messages be taken.
  - OLE `DoDragDrop` with our own drop source: no picture, nothing more reported.
  - our own macOS delegate handing on to winit's: more code, and winit expects its own.
  - a single-instance library or D-Bus: a new dependency or thread.
  - reading recent files from the system's lists: they hold every application's files.
  - a command per recent file: file names in command search.

## Built

- `crates/dovetail-core/src/files.rs`: `DroppedFiles`, `Args` (`parse`, `has`), `args()`, `settings_dir` (moved from the desktop, re-exported there), `on_open_files`, `clear_open_files_handler`, `queue_open_files`, `deliver_open_files`, `set_system_recent`, `add_to_system_recent`.
- `dovetail-session`: `Drag::new` (a drag not started in a pointer handler), `taken_here`, `finish`; a drop target with files over it says so in its description (message `files-over` in `crates/dovetail-session/messages/en.ftl`).
- `crates/dovetail-desktop/src/files.rs`: system drops, dragging out, the copies' message, `single_instance`, `Instance`. `app/system_drop.rs`: queues what the system says while winit's loop runs and answers with the window's last result. `xbel.rs`: the Linux recent list.
- Platform: `platform/windows_files.rs`, `platform/macos_files.rs`, `XQueryPointer` in `platform/x11_windows.rs`.
- `dovetail_desktop::prototype_files`: hidden, only with the `prototypes` feature, for `prototypes/file-drop`.
- `crates/dovetail-commands/src/views.rs`: `MenuItem::Action`, `MenuItem::List`; tests in `tests/menu_lists.rs`.
- `crates/dovetail-documents/src/recent.rs`: `RecentFiles` (`new(app, limit)`, `kept_in(file, limit)`, `files`, `add`, `remove`, `remove_missing`, `clear`, `menu(on_open)`), `MENU_FILES` (10). Missing files are kept and shown as missing.
- `crates/dovetail-documents/src/document.rs`: `DocumentFile::use_recent`, `open_file(path)` (asks about unsaved changes first), `After::OpenFile(path)`; `After` is no longer `Copy`.
- Facade: `dovetail::single_instance`, `Instance`.
- `dovetail-testing`: `drag_files_over`, `files_left`, `drop_files` on `TestUi` and `TestWindows`; `Found::description`. Tests register no system drop targets.
- `examples/files`: a text-file viewer opened by drop, command line, second copy or the recent section; self-test in CI on all three systems.
- `example-documents` (Board Editor) opens the boards it is given and keeps one running copy.
- Prototype: `prototypes/file-drop` (`--target own|winit`, `--drag shell|ole`, `--check`; declares a `.filedrop` type when packaged; logs to `dovetail-file-drop.log` in the temporary folder).

## Left to do

Nothing.

## Notes

- **The shell's data object needs the files' folder:** made with full paths and no folder, the shell accepts it but no drop target can read `CF_HDROP` from it.
- **A refusal by a target in the same process** is reported as copied by both `SHDoDragDrop` and `DoDragDrop`. That case is a Dovetail drag, which never goes through the system.
- **Reading the pointer later** was up to 35 px off when the pointer moved; only the system's own drag messages give the true point.
- **A drag must start from the press event:** started before the window has seen the button go down, it drops at once. Matters only for tests.
- **Pipe race:** a second copy that writes and closes before the first waits makes the first see `ERROR_NO_DATA`; the message must still be read.
- **The system asks during winit's loop, not ours,** so answers lag a turn; Windows and macOS ask again as the pointer moves, so they catch up at once. macOS sends one winit event per file, gathered for each turn.
- **System recent lists** may not show files until their types are registered by packaging; `example-files` has no package identity, so double-click checks use the packaged Board Editor.
- Timings: a second copy's files reach the first in 87 ms (Windows, prototype); the self-test with a second copy takes 1.7 s (Windows, debug).

## Follow-up

- Dragging files out on macOS and X11 (D0032).
- Files dropped on Wayland, once winit supports them.
- Submenus in Dovetail's menus and macOS's menu bar, so recent files can be an Open Recent submenu.
- Dragging out files from more than one folder.
- A drag source of files in `examples/files`, so dragging out can be checked without the prototype.
