# M21 plan — Files from the system

| Field | Value |
|---|---|
| ID | M21 |
| Status | Done |
| Overview | [M21 overview](../overviews/M21-files-from-the-system.md) |
| Last updated | 2026-12-02 |

## Goal

Let files reach an application from outside it: dragged onto a window, given on the command line, opened from the system's file manager, and listed as recent files.

## Starting point

- **Drag and drop inside Dovetail** (M10, [D0016](../../decisions/D0016-docking-foundations.md)):
  - `dovetail_core::start_drag` starts a drag of a `DragData`, a value of any type;
  - `Element::on_drop` takes `DropEvent`s: over, left and dropped, with the point and the target's size;
  - the session's `Drag` offers the drag to the targets under the pointer, nearest first, in any Dovetail window. Its source is told how it ended, with `DragEnd::Outside` and the point on the screen when it is let go outside every window.
  - `TestUi::drag` and `TestWindows::drag` drive a drag in tests.
- **The desktop** (`dovetail-desktop`):
  - `app.rs` handles winit's window events. It ignores `HoveredFile`, `DroppedFile` and `HoveredFileCancelled`.
  - winit 0.30.13 sends those events on Windows, macOS and X11, but **without the pointer's place**. On Windows the system's drag loop also stops `CursorMoved` while a file is dragged. On Wayland winit has no file drops.
  - `run_windows` and `run` start an application. Nothing reads its command line except the self-tests' `--self-test`.
  - `settings_dir(app)` gives the folder for an application's settings on each system. `SavedWindows` (M19) keeps windows' places there as text with a header.
  - `platform/` has the clipboard, menus, file dialogs, appearance, settings and window code for Windows, macOS and X11, calling the systems directly ([D0013](../../decisions/D0013-scoped-unsafe-for-platform-code.md)). It has no COM objects of its own, no drag source, and no way to talk to another running copy.
- **Documents** (M11): `Document::open_from(path)` opens a file in place of a document, and `add_commands` defines New, Open, Save and Save As. The example `documents` opens files through the file dialogs only.
- **Menus** (M08): `MenuItem` is a command or a separator. A menu cannot yet hold a list that changes, such as recent files. On macOS the menu bar is the system's.

## Steps

1. [x] **Settle the open questions** below, in a decision record, D0032, after the prototype.
   - The prototype, `prototypes/file-drop`, was built on 2026-11-30, with its [report](../../architecture/file-drop-prototype.md). Its automatic check passed on Windows. Its platform code is in `platform/windows_files.rs`, `platform/macos_files.rs` and `platform/x11_windows.rs`, behind the hidden `dovetail_desktop::prototype_files`. The macOS and X11 code is type-checked only. D0032 is written after the report's checks by hand.
   - On 2026-12-01 the prototype gained a package identity with its own `.filedrop` type, and a log file, so the open-file checks can be run from an installed copy.
   - Done: the checks by hand passed on Windows, Linux (X11 and Wayland) and macOS on 2026-12-01, and [D0032](../../decisions/D0032-files-from-the-system.md) decides each question. Dragging files out on macOS and X11 is a follow-up.
2. [x] **Files in core:**
   - `DragData` can carry files: `DroppedFiles(Vec<PathBuf>)`, which targets read with `DragData::get`, so a drop handler takes files and Dovetail's own drags in the same way;
   - a target's `Over` answer says whether it would take the files, and the window shows the system's "copy" or "no" cursor from it.
   - Done: `dovetail_core::DroppedFiles`, read with `e.data.get::<DroppedFiles>()`. `dovetail_session::Drag::new` makes a drag that did not start in a pointer handler, `taken_here` gives the answer, and `finish` ends it as the system said.
3. [x] **Files dropped from the system:**
   - the window turns the system's file drag into a Dovetail drag of `DroppedFiles`, offered to the targets under the pointer as the pointer moves, with the hover state of M10;
   - Windows: the window's own drop target, registered in place of winit's, which gives the pointer's place (see the prototype);
   - macOS and X11: the place from the system's drag messages, or the pointer's place read when each message comes;
   - Wayland: none in winit 0.30. Recorded as a known gap, and the self-test skips it there.
   - Done, in `dovetail-desktop`'s `files.rs` and `app/system_drop.rs`. The system asks while winit's loop runs, not ours, so what it says is queued and handled on the next turn, and the system is given the window's last answer: whether a target took the files where they last were. Windows and macOS ask again as the pointer moves, so the answer catches up at once. On macOS winit's own events give entering, dropping and leaving, gathered for each turn since winit sends one for each file; on X11 the pointer is read every 16 ms while files are over a window. Tests do not register drop targets, so nothing reaches the system.
4. [x] **Dragging files out:**
   - a drag of `DroppedFiles` that leaves every Dovetail window is handed to the system, so the file manager and other applications can take it;
   - Windows: the shell's `SHDoDragDrop` with its data object, the files grouped by folder;
   - macOS and X11: a follow-up after M21, as D0032 decides, recorded in M21's report.
   - The source is told `DragEnd::Dropped` when the files were dropped, or `Cancelled` when the drag was given up or refused.
   - Done. The shell's data object needs one folder, so the files in the first file's folder go out. Checked by the self-test only as far as the window goes: dragging out runs the system's own loop, which needs a real button held, and is a check by hand.
5. [x] **The command line:**
   - `dovetail::args()` gives the files and other words the application was started with, without `--self-test` and the arguments the system adds, such as macOS's `-psn_…`;
   - a relative path is made whole against the folder the application started in.
   - Done: `dovetail::args()` gives `Args { folder, options, files }`. Words starting with `-` are options, and every word after `--` is a file.
6. [x] **Opening files from the system:**
   - an `on_open_files` handler, given to `run_windows_with` or `Application`, is called with the files the application is asked to open, while it runs;
   - macOS: the application's open-file and open-URL events, which come before the first window as well as while it runs, so files that come early are kept until the handler is set;
   - Windows and Linux: files come through the command line and step 7.
   - Done, with one change: the handler is set with `dovetail::on_open_files(handler)`, from a component, not given to `run_windows_with` or `Application`, since applications start with `dovetail::run` and keep their state in components. Files that come before a handler is set are kept. An application queues its own command line's files the same way, with `dovetail::open_files(dovetail::args().files)`, so they open once its window is built.
7. [x] **One running copy:**
   - `SingleInstance::new(app_id)`, chosen by the application; an application that does not ask runs as many copies as it is started;
   - a second copy sends its command line and folder to the first and ends, and the first gets them through `on_open_files` and brings its front window forward with `bring_to_front`;
   - Windows: a named pipe in the user's session; Linux and macOS: a Unix socket in the user's runtime folder (`XDG_RUNTIME_DIR`, or the temporary folder), with only the user allowed to use it;
   - a first copy that ended without cleaning up is found and replaced, so a stale pipe or socket never stops the application starting.
   - Done as a function, `dovetail::single_instance(name)`, called at the start of `main`: true for the first copy, false for a later one, which should end. With no name it uses the identity's id (M27). The pipe's name includes the user's name, since pipes are seen by every session on the machine. Building it found a race in the prototype's pipe: a second copy that wrote and closed before the first waited made the first see `ERROR_NO_DATA` and lose the message. It is read now.
8. [x] **Recent files:**
   - `RecentFiles::new(app, limit)`, made with `use_state`: a list of paths, newest first, with no copies, kept as text with a header (`dovetail-recent 1`) in `settings_dir`, read at start and written when it changes;
   - files that no longer exist are kept but shown as missing, and can be cleared;
   - `Document` adds a file when it is opened or saved, if the application gives it a `RecentFiles`.
   - Done in `dovetail-documents`: `RecentFiles::new(app, limit)`, or `kept_in(file, limit)` for tests, and `DocumentFile::use_recent`. `DocumentFile::open_file(path)` opens a file, asking first about unsaved changes, with a new `After::OpenFile(path)`; `After` is no longer `Copy`. `settings_dir` moved to `dovetail-core`, which the desktop crate re-exports, so packages without a window can keep settings.
9. [x] **The system's recent list:**
   - Windows: `SHAddToRecentDocs`, which feeds the jump list's Recent section for file types the application is registered for;
   - macOS: `NSDocumentController`'s recent documents, which the Dock menu and Open Recent use;
   - Linux: the freedesktop list, `recently-used.xbel` in the user's data folder, written as other applications do, with a lock;
   - registering file types, which some of these need, is part of packaging in [M27](../overviews/M27-packaging.md). Until then the system's list may not show the files, and the checks by hand say so.
   - Done through a hook in `dovetail-core`, `set_system_recent`, which the desktop installs outside tests. On Linux the list is replaced whole through a new file renamed over it, as GLib does, rather than with a lock, which GLib does not take.
10. [x] **A menu section for recent files:**
    - `MenuItem` gains a kind that is a list made when the menu opens, so a menu can hold items that change;
    - `recent_files_menu(recent, on_open)` gives an Open Recent submenu: up to ten files, numbered, with Clear Recent at the end, and disabled when empty;
    - the same on macOS's system menu bar.
    - Done, with one change: Dovetail's menus have no submenus, drawn or in the system's menu bar, so the recent files are a section of the File menu, not a submenu. `MenuItem` gains `Action`, an item that is not a command, and `List`, made each time the menu opens; command search does not find either. With no files, the section is one greyed-out item. A submenu is a follow-up.
11. [x] **Accessibility:** a drop target over which files are dragged says so through its role's description, and the recent items have each file's name and folder as their label.
    - Done: the description ends with `FILES_OVER`, "Files are being dragged over it", while a drag of files is over the target.
12. [x] **Testing tools:** `TestUi::drop_files` and `TestWindows::drop_files` send files to an element through the window, as a system drop would, with the over, left and dropped steps.
    - Done: `drag_files_over`, `files_left` and `drop_files` on both, and `Found::description`.
13. [x] **Example:** a new `examples/files`, a viewer that opens text files dropped on it, given on its command line, sent by a second copy, or picked from Open Recent. Its `--self-test`:
    - drops files on it through the window, with `TestWindows`;
    - starts a second copy of itself with a file, and checks that the file opens in the first and the second ends;
    - checks the recent list, written and read again from a temporary settings folder.
    - Add it to `examples/README.md` and the root README.
    - Done. Its self-test passes on Windows, and CI runs it on all three systems. `example-documents` now opens the boards it is given and keeps one running copy, for M27.
14. [x] **Tests**, listed under Testing below.
    - Done: unit tests for the command line, the copies' message, the recent list, the `.xbel` entry, two copies on each system and a stale socket on Unix; menu lists in `dovetail-commands`; recent files and `After::OpenFile` in `dovetail-documents`; dropped files with `TestUi`, with the description; and with `TestWindows` in one window and two. All pass on Windows, with every example's self-test.
15. [x] **Checks by hand** on Windows, Linux (X11 and Wayland) and macOS, then the report.
    - Done: every check by hand under Testing passed on Windows, Linux (X11 and Wayland) and macOS on 2026-12-02. On Wayland files cannot be dropped, the gap D0032 records. A double-clicked file was checked with the packaged Board Editor, since `example-files` has no package identity. The [report](../reports/M21-files-from-the-system.md) is written.

## Prototypes and open decisions

Decided in [D0032](../../decisions/D0032-files-from-the-system.md). The prototype, `prototypes/file-drop`, and its [report](../../architecture/file-drop-prototype.md) answer each question below; its recommendation is in the report.

- **The pointer's place during a system drop:** winit's file events have no place, and on Windows `CursorMoved` stops while the system's drag runs. Choices: register the window's own `IDropTarget` on Windows, after turning off winit's with `with_drag_and_drop(false)`, which gives the place in each `DragOver`; or read the pointer from the system on each winit event. On macOS winit's view owns the drag messages, so the pointer would be read from the system. The prototype checks both on Windows and macOS, and what X11 gives.
  - Prototyped: our own drop target on Windows gives the exact point on every move and can refuse part of a window; reading the pointer later can be wrong if it moves. On macOS `draggingUpdated:` can be added to winit's window delegate, which does the same (not yet run). X11 can only read the pointer.
- **COM on Windows:** our own drop target and data object mean COM objects written by hand in `platform/`, with `// SAFETY:` comments. winit's drop target needs the window's thread to use OLE in a single-threaded apartment; ours must do the same, and must not clash with the clipboard code ([B0016](../../bugs/B0016-windows-clipboard-two-threads.md)).
  - Prototyped: the drop target and a small drop source work; the shell makes the data object, if it is given the files' folder. Neither drag loop reports a refused drop: both say the files were copied.
- **Dragging out on X11:** the XDND source protocol is large: it grabs the pointer and talks to each window it passes. Decide whether it is part of M21 or a follow-up.
- **macOS open-file events:** winit 0.30 owns the application's delegate and does not pass on `application:openURLs:`. Choices: add the method to winit's delegate class at start, or set our own delegate that hands everything else to winit's. The prototype checks that files sent before the first window are not lost.
  - Prototyped: the method is added to winit's delegate before the loop runs, and keeps early files. Not yet run on a Mac.
- **One copy, and how copies talk:** named pipes on Windows and Unix sockets elsewhere, with no new dependency. Decide the message (the folder and the arguments, as text with a header), and what happens when the first copy does not answer in time: the second starts as a copy of its own.
  - Prototyped: both work; a second copy's files reached the first in 87 ms on Windows. A Unix copy replaces a socket left by a crashed one.
- **Where recent files live:** our own file in `settings_dir`, with the system's list fed as well, not read back from it, since the system's lists hold every application's files.
- **A menu that changes:** a new `MenuItem` kind built when the menu opens, or commands defined for each recent file. The first keeps command search free of file names.

## Risks

- **winit's file drops differ on each system**, and on Wayland there are none. We test what each system gives in the prototype, keep our own code behind one `DroppedFiles` drag, and record what is missing.
- **Replacing winit's drop target on Windows** could break when winit is upgraded. The upgrade checks in CONTRIBUTING.md gain the self-test's drop check.
- **COM objects by hand** are easy to get wrong: reference counts, threads and the apartment. Each is kept small, with a test that drags a file out and back in on Windows through `DoDragDrop`'s own loop, run by hand.
- **A stale pipe or socket** from a crashed copy could stop the application starting. The second copy checks that the first answers, and replaces it if not.
- **The system's recent lists** may ignore files until their types are registered in R01. The checks by hand say what each system shows before and after.
- **Tests that start a second copy** could leave a process running. The self-test waits for it with a time limit and ends it if it is still there.

## Testing

- **Unit tests:**
  - `RecentFiles`: order, no copies, the limit, missing files, and reading back what was written, including a damaged file;
  - `args()`: relative paths, the words the systems add, and paths with spaces and non-Latin letters;
  - the single-copy message, written and read;
  - the freedesktop `recently-used.xbel` entry, written next to other applications' entries without losing them.
- **Tests without a window** (`TestUi`): a drop of files on a target, its hover state, a target that refuses, the recent menu section and Clear Recent.
- **Tests with real windows** (`TestWindows`): a file drop through the window, and two windows where the drop goes to the one under the pointer.
- **Platform tests**, ignored by default and run in CI where they can be: two copies on each system, the first getting the second's files; a stale socket or pipe replaced.
- **The example's self-test**, run in CI on all three systems: dropped files, a second copy, and the recent list.
- **Checks by hand**, on Windows, Linux (X11 and Wayland) and macOS:
  - drag a file from the file manager onto the example, and onto a part that does not take it;
  - drag a file from the example to the file manager and to another application;
  - double-click a file whose type opens with the example on macOS, before and while it runs;
  - start the example twice from a terminal with files;
  - open files and see them in the system's recent list: the jump list on Windows, the Dock menu on macOS, and a file manager's Recent on Linux;
  - a screen reader reads the recent menu and the drop target.

## Done when

Copied from the overview.

1. A file dragged from the system onto an element with a drop handler reaches it with its path, on Windows, Linux and macOS.
2. A file given on the command line, or opened from the file manager on macOS, opens in the application.
3. Starting a second copy with a file opens it in the first copy, and the second copy closes.
4. Opened files appear in the application's recent list and in the system's list where there is one, and the list is kept between runs.
5. The example's self-test checks dropped files, a second copy and the recent list.
