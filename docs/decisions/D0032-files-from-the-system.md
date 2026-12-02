# D0032 — Files from the system: our own drop target on Windows, one copy through a pipe or socket, macOS open-file events, and our own recent list

| Field | Value |
|---|---|
| ID | D0032 |
| Status | Accepted |
| Date | 2026-12-01 |

## Context

M21 lets files reach an application from outside it: dropped on a window, given on the command line, opened from the file manager, sent by a second copy, and listed as recent files ([M21 plan](../milestones/plans/M21-files-from-the-system.md), step 1). Its plan left seven questions open:

- where the pointer is while another program's files are dragged over a window, and whether part of a window can refuse them;
- how COM objects of our own fit with winit and the clipboard on Windows;
- whether dragging files out on X11 is part of M21;
- how macOS's open-file events reach the application;
- how a second copy hands its files to the first;
- where recent files live;
- how a menu holds a list that changes.

The prototype, `prototypes/file-drop`, answered the first five. Its [report](../architecture/file-drop-prototype.md) has the results, with the checks by hand passed on Windows, Linux (X11 and Wayland) and macOS on 2026-12-01.

winit 0.30.13 gives file drops with no pointer place, and the system's drag loop stops `CursorMoved`. Wayland has no file drops in winit. winit does not pass on macOS's `application:openURLs:`, cannot drag files out, and has no single running copy.

## Decision

Files from the system become a Dovetail drag of `DroppedFiles`, offered to the drop targets under the pointer. Each system gives the pointer's place in its own way. A second copy reaches the first through a named pipe or a Unix socket, with no new dependency.

- **Dropping files in:**
  - **Windows:** our own `IDropTarget`, a COM object written by hand in `platform/`, registered in place of winit's (`with_drag_and_drop(false)`). It gets the exact point in `DragEnter`, `DragOver` and `Drop`, and answers copy or nothing for that point, so a target can refuse part of a window.
  - **macOS:** `draggingUpdated:` added to winit's window delegate class, which gives the point on every move and answers copy or nothing. winit's own events still give entering, dropping and leaving.
  - **X11:** winit's events, with the pointer read by `XQueryPointer` while files are over the window. A drop there cannot be refused at the system's level: it goes to the target under the pointer, which may ignore it.
  - **Wayland:** none, until winit has file drops or Dovetail has its own Wayland connection. A known gap, recorded in M21's report. The self-test skips it there.
- **COM on Windows:** the window's thread uses OLE in a single-threaded apartment, as winit's drop target did. Each COM object is small, with its reference counts tested, and every `unsafe` block has a `// SAFETY:` comment ([D0013](D0013-scoped-unsafe-for-platform-code.md)).
- **Dragging files out:**
  - **Windows:** the shell's data object (`SHCreateDataObject`) and drag loop (`SHDoDragDrop`), which show the files' picture. The files are grouped by folder, since the shell's data object needs one folder. `DragEnd` says `Dropped` when the files were dropped, and `Cancelled` when the drag was given up or the target refused them: the checks by hand showed that another program's refusal is reported as given up.
  - **macOS and X11:** a follow-up after M21. The XDND source protocol on X11 is large, and neither is needed by M21's criteria.
- **The command line:** `dovetail::args()` gives the words the application was started with, without `--self-test` and macOS's `-psn_…`, with relative paths made whole against the starting folder. The file types M27 registers start the application with the file on its command line on Windows and Linux.
- **macOS open-file events:** `application:openURLs:` is added to winit's application delegate before the event loop runs. Files that come before the application's handler is set are kept until it is.
- **One running copy:**
  - `SingleInstance`, which an application asks for. Its name is the application's id from `dovetail::identity()` ([D0035](D0035-packaging.md)), or one the application gives.
  - **Windows:** a named pipe in the user's session, made with `FILE_FLAG_FIRST_PIPE_INSTANCE`, so only one copy owns it. Its default rights let only the user, the system and administrators write to it.
  - **Linux and macOS:** a Unix socket in `XDG_RUNTIME_DIR`, or the temporary folder, that only the user can use. A copy that cannot connect removes a socket left by a crashed copy and takes its place.
  - **The message:** `dovetail-open 1`, the folder, then each argument, each ending in a zero byte.
  - A second copy that gets no answer in time starts as a copy of its own, so a stuck first copy never stops the application starting.
- **Recent files:** our own list in `settings_dir`, as text with a header (`dovetail-recent 1`). The system's lists are fed as well (`SHAddToRecentDocs`, `NSDocumentController`, and `recently-used.xbel`), but never read back, since they hold every application's files.
- **A menu that changes:** a new `MenuItem` kind whose items are made when the menu opens. Recent files are not commands, so command search is kept free of file names.

## Consequences

- A drop target can refuse part of a window on Windows and macOS, and takes files and Dovetail's own drags in the same way.
- On X11 a drop cannot be refused, and on Wayland files cannot be dropped at all. Both are recorded as known gaps.
- Replacing winit's drop target on Windows, and adding methods to its delegate classes on macOS, may break when winit is upgraded. The upgrade checks in CONTRIBUTING.md gain the files example's self-test.
- Dragging files out works on Windows only until the follow-up.
- An application that registers file types with M27 and asks for one copy gets its files through one handler, whether they came from the command line, a second copy or the Finder.
- No new dependency.

## Alternatives considered

- **winit's file events, with the pointer read from the system on Windows and macOS:** works everywhere winit has drops, but cannot refuse part of a window, and the place read later was up to 35 pixels off when the pointer moved.
- **Our own XDND target on X11:** would need the X messages taken away from winit, which it does not allow.
- **OLE's `DoDragDrop` with our own drop source, for dragging out:** works, but shows no picture and reports nothing more than the shell's loop.
- **Our own delegate on macOS, handing everything else to winit's:** more code, and winit expects its own delegate. Adding one method to winit's class is enough.
- **A library for single instances, or D-Bus on Linux:** a new dependency, or a D-Bus thread M21 does not otherwise need. Pipes and sockets need neither.
- **Reading recent files back from the system's lists:** those lists hold every application's files, and differ on each system.
- **A command for each recent file:** puts file names into command search, and needs commands defined while the program runs.
