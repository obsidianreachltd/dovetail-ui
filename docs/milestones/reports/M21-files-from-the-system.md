# M21 report — Files from the system

| Field | Value |
|---|---|
| ID | M21 |
| Finished on | 2026-12-02 |
| Commit or tag | Not yet committed |
| Plan | [M21 plan](../plans/M21-files-from-the-system.md) |

## Summary

Files now reach an application from outside it. They can be dropped on a window, given on the command line, opened from the file manager, or sent by a second copy, and the application keeps a list of recent files. On Windows, files can also be dragged out to other programs.

All five criteria are met. The tests and every example's self-test passed on Windows, and CI runs the new example's self-test on all three systems. The checks by hand passed on Windows, Linux (X11 and Wayland) and macOS. On Wayland files cannot be dropped, a gap that D0032 records.

## What was delivered

- **[D0032](../../decisions/D0032-files-from-the-system.md):**
  - Windows has its own drop target, and drags files out with `SHDoDragDrop`;
  - macOS has `draggingUpdated:` and `application:openURLs:` added to winit's classes;
  - X11 reads the pointer;
  - one copy runs, through a named pipe or a Unix socket;
  - recent files are kept in a file of our own, and fed to the system's list.
- **`dovetail-core`:**
  - `DroppedFiles`, `FILES_OVER`, `Args` and `args()`;
  - `on_open_files`, `open_files` and `deliver_open_files`;
  - `settings_dir`, moved from the desktop crate;
  - the `set_system_recent` hook.
- **`dovetail-session`:**
  - `Drag::new`, `taken_here` and `finish`, for drags that start outside Dovetail;
  - the drop target that files are over, told to assistive tools.
- **`dovetail-desktop`:**
  - `files.rs` and `app/system_drop.rs`, for system drops, dragging out, and the copies' message;
  - `single_instance`;
  - the system's recent list on each system, with `xbel.rs` for Linux;
  - a fix for the race in the prototype's pipe.
- **`dovetail-commands`:** `MenuItem::Action` and `MenuItem::List`, items that are not commands and lists made when the menu opens.
- **`dovetail-documents`:**
  - `RecentFiles` and `recent_files_menu`;
  - `DocumentFile::use_recent` and `open_file`;
  - `After::OpenFile`.
- **`dovetail-testing`:** `drag_files_over`, `files_left` and `drop_files` on `TestUi` and `TestWindows`, and `Found::description`.
- **The facade:** `dovetail::single_instance`.
- **`examples/files`:** a viewer for text files, with a `--self-test` that CI runs on all three systems.
- **`example-documents`:** Board Editor opens the boards it is given and keeps one running copy.

## Results

| # | Criterion | Result | Evidence |
|---|---|---|---|
| 1 | A file dragged from the system onto an element with a drop handler reaches it with its path, on Windows, Linux and macOS | Met | `files_dropped_through_a_real_window_reach_the_target`, in one window and in two. Checked by hand on Windows, macOS and X11, including a part that refuses files. Wayland has no drops in winit 0.30, the gap D0032 records. |
| 2 | A file given on the command line, or opened from the file manager on macOS, opens in the application | Met | The `args()` unit tests. Checked by hand with the viewer on every system. On macOS a double-clicked `.board` opened the packaged Board Editor, both before and while it ran. |
| 3 | Starting a second copy with a file opens it in the first copy, and the second copy closes | Met | The two-copy tests on each system and the stale-socket test on Unix. The self-test's second copy uses a relative path. Checked by hand from a terminal on every system. |
| 4 | Opened files appear in the application's recent list and in the system's list where there is one, and the list is kept between runs | Met | `recent_files_are_kept_in_order_and_between_runs`, the `.xbel` tests and `tests/menu_lists.rs`. Checked by hand in the File menu and in each system's own list. |
| 5 | The example's self-test checks dropped files, a second copy and the recent list | Met | `cargo run -p example-files -- --self-test` passes 9 checks. It runs in CI's "Files self-test (M21)" step. |

## Changes from the plan

- **Opening files:** the handler is set from a component with `dovetail::on_open_files`, not given to `run_windows_with` or `Application`. Applications start with `dovetail::run` and keep their state in components.
- **One copy:** this is a function, `single_instance(name)`, not a `SingleInstance` value. The pipe's name includes the user's name, because every session on the machine can see pipes.
- **Recent files in the menu:** they are a section of the File menu, not an Open Recent submenu, because Dovetail's menus have no submenus.
- **The Linux recent list:** it is replaced by a new file renamed over it, as GLib does, not written under a lock.
- **`After` is no longer `Copy`,** because `After::OpenFile` carries a path.
- **Files dragged out:** only the files in the first file's folder go out, because the shell's data object needs one folder.
- **No new bugs.** One race was found in the prototype's pipe and fixed while it was being built: a second copy could write and close before the first was waiting, and the message was lost.

## Known issues

None.

## Measurements

| What | Platform | Result |
|---|---|---|
| A second copy's files reaching the first, in the prototype | Windows | 87 ms |
| The example's self-test, including a second copy, start to end | Windows, debug | 1.7 s |

## Follow-up

- Dragging files out on macOS and X11 (D0032).
- Files dropped on Wayland, once winit supports them.
- Submenus in Dovetail's menus and in macOS's menu bar, so recent files can be an Open Recent submenu.
- Dragging out files from more than one folder.
- A drag source of files in `examples/files`, so dragging out can be checked with an example rather than the prototype.
