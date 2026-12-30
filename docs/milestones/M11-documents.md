# M11 — Documents

| Field | Value |
|---|---|
| ID | M11 |
| Status | In progress |
| Depends on | M08 |
| Last updated | 2026-12-30 |

## Summary

Builds the document lifecycle in `dovetail-documents`: saving and reopening, tracking unsaved changes, recovery after a crash, and long-running work with progress and cancel. Document-based editors are the hardest applications Dovetail aims at ([goals](../vision/goals.md)); applications without documents leave this package out.

## Scope

- **In:** document state outside widget state, changed only through commands.
- **In:** Save, Save As and Open, with file dialogs.
- **In:** a dialog that chooses a folder, for any application.
- **In:** tracking unsaved changes, and a question before closing without saving.
- **In:** automatic snapshots and recovery after a crash.
- **In:** long-running work with progress and cancel (general, in `dovetail-core`).
- **Out:** real PCB file formats (not part of the framework).
- **Out:** files from the system, such as drops and recent files ([M21](M21-files-from-the-system.md)).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Document state lives outside widget state, and every edit goes through a command. | Met | `crates/dovetail-documents/tests/documents.rs`; `example-documents --self-test` |
| 2 | A round-trip test shows that saving and reopening gives the same document. | Met | Document model tests; self-test (Open reads back the same board) |
| 3 | Unsaved changes are shown in the window title, and closing asks first. | Met | Self-test (`*` in the title, close question) |
| 4 | A test that stops the process during editing shows the work is recovered on the next start. | Met | Self-test kills a child copy and recovers its work |
| 5 | A long operation shows progress and can be cancelled. | Met | Core task tests; self-test ("Check board" progress and Cancel) |

## Decisions

### D0017 — Documents: native file dialogs, recovery snapshots, tasks in core (Accepted, 2026-11-23)

- **Decision:** file dialogs are the system's own. `dovetail-core` has a `FileDialogs` host, which `dovetail-desktop` installs: Windows `GetOpenFileNameW` and `GetSaveFileNameW` (owned by the front window); macOS `NSOpenPanel` and `NSSavePanel`; Linux `zenity` or `kdialog` run as programs, on a task's thread. Where none exists, `dovetail-documents` shows a dialog drawn with Dovetail controls. Platform code follows [D0013](M00-workspace-foundation.md).
- **Decision:** recovery uses whole-document snapshots written with the application's own save code: 2 seconds after edits stop, and at least every 30 seconds while edits go on (`Recovery::with_delays` changes this). A lock held by the running program stops another copy taking it. On the next start a snapshot no one holds is offered back. It is removed on save, on undo back to the saved state, and on close with Don't save.
- **Decision:** long-running work is general and lives in `dovetail-core`: a task runs on another thread, reports progress, checks for cancel, and gives a result; its callbacks run on the UI thread; the desktop wakes the event loop when a task sends a message. Only standard-library threads, so core keeps no dependencies.
- **Decision:** the question before closing is drawn by Dovetail: a modal box with Save, Don't save and Cancel. Components guard a window with `Element::close_guard` and set its title with `Element::window_title`.
- **Why:** dialogs should look like the system's, any document type should be recoverable, and close questions should be testable and readable by screen readers.
- **Consequences:** edits in the last moments before a crash can be lost.
- **Consequences:** any application can use tasks, not only documents.
- **Consequences:** the close question is the same on every system and does not block the event loop.
- **Settled in the plan:** `Document::edit` keeps the data before and after each edit; it works for any `Clone` type. Big documents should share unchanged parts (for example with `Rc`) in their own data type.
- **Settled in the plan:** each `Document` is separate, so a program can have several. Tabs of documents are left to applications, using docking.
- **Settled in the plan:** `File::try_lock` holds the lock, which is why the minimum Rust is 1.89.
- **Rejected:** only a drawn dialog: does not look or behave like the system's.
- **Rejected:** the Linux desktop portal: needs D-Bus code of our own or a new dependency.
- **Rejected:** a journal of edits: every edit would have to be data, too heavy for applications.
- **Rejected:** tasks only in `dovetail-documents`: other long work would need them later.
- **Rejected:** the system's message box: more platform code, and it blocks the event loop.

### D0057 — A task may run in the background, so that it does not slow painting (Accepted, 2026-12-29)

- **Decision:** `spawn_task_with` takes a `TaskPriority`, `Normal` or `Background`. `spawn_task` stays as it was, at `Normal`, so each task chooses.
- **Decision:** `Background` is the class each system has for work that gives way to all other: the background quality of service on macOS, background mode on Windows, and the idle scheduling policy on Linux.
- **Decision:** `Task::set_priority` changes it while the task runs, for when the user starts to wait. The task's own thread makes the change when the work next uses its `TaskContext`, as macOS and Windows let a thread change only its own class.
- **Decision:** `TaskContext::priority` says what the thread really has, as the system may refuse.
- **Decision:** the desktop makes the calls, in `platform/`, and installs them in core with `set_task_priority_setter`. Without a desktop every task is `Normal`.
- **Why:** on an Apple M3, a second busy thread made frames take twice as long, though the UI thread was free. Of the classes macOS has, only the background one avoided it.
- **Consequences:** background work takes longer, the more so on a busy computer.
- **Consequences:** Linux lets a thread into the idle policy but usually not out again, so work raised there goes on in the background.
- **Consequences:** threads the work starts itself may not share its priority.
- **Rejected:** `Background` for every task: work the user waits for would be slower.
- **Rejected:** more levels, such as macOS's utility class: measured, it slowed frames as much as the default.
- **Rejected:** a low nice value on Linux: it cannot be raised again either, and gives way less.

### D0063 — A folder is chosen with a third kind of file dialog (Proposed, 2026-12-30)

- **Decision:** `FileDialogKind` gains `Folder`, made with `FileDialog::choose_folder`. It goes through `show_file_dialog` and the same `FileDialogs` host as the others (D0017), and its answer is the folder's path.
- **Decision:** the dialogs are the system's own: `NSOpenPanel` on macOS, `zenity --directory` or `kdialog --getexistingdirectory` on Linux, and `IFileOpenDialog` on Windows, called through COM. Open and Save on Windows stay as they are.
- **Decision:** the dialog that `dovetail-documents` draws chooses folders too. An application shows it with `Question::ChooseFile` when `show_file_dialog` gives `NoDialog`.
- **Decision:** a name and filters are ignored for a folder.
- **Why:** an application that writes several files, or works on a whole folder, had no way to ask where.
- **Consequences:** code that matches on every `FileDialogKind` must add the new one.
- **Consequences:** `zenity` gives a typed path even when no folder is there, so an application makes the folder if it is missing before writing in it.
- **Consequences:** an application with no `DocumentFrame` has no drawn dialog to fall back on, as with Open and Save.
- **Rejected:** a function and host of its own: the same title, start folder and answer, and every host and test would need a second one.
- **Rejected:** `SHBrowseForFolderW` on Windows: a small tree with no place to type a path, which Microsoft advises against.
- **Rejected:** moving Open and Save on Windows to `IFileOpenDialog` too: they work, and it would need checking by hand again.

### D0066 — A kind gives a copy of its document to be saved on a task (Proposed, 2026-12-30)

- **Decision:** `DocumentKind::for_task` takes a closure that copies what is to be saved and gives another that makes the bytes. With it, Save, Save As and the timed recovery copies make the bytes and write the file on a task's thread. Without it, nothing changes.
- **Decision:** a save holds the document as it was when Save was chosen. The document has unsaved changes until the save ends, and edits made meanwhile stay unsaved.
- **Decision:** closing, New and Open, asked for through the document, wait for a running save, even after Don't save. If the save fails, they do not happen.
- **Decision:** each save has a number, and an older one never replaces what a newer one wrote.
- **Decision:** `save_to`, `write_snapshot` and the copy written after a panic stay on the calling thread, with `to_bytes`.
- **Decision:** the frame shows nothing during a save. `DocumentFile::is_saving` lets an application show it.
- **Why:** a large document stopped the window at each save, and at each recovery copy, which the user did not ask for.
- **Consequences:** with `for_task`, `save` and `save_as` return before the file is written, so code that reads the file next waits for `is_saving` to be false.
- **Consequences:** the copy is still made on the UI thread, so large parts should be shared, for example with `Arc`.
- **Consequences:** a window without the document's close guard can close, and end the program, before a save ends. The old file is then left whole.
- **Rejected:** requiring documents to be `Send`: they may share parts with `Rc` (D0017).
- **Rejected:** a task for every kind that could be sent: applications that expect the file once `save` returns would break.
- **Rejected:** `TaskPriority::Background` for recovery copies: they could take much longer, and more work would be lost in a crash.

## Built

- `crates/dovetail-core/src/task.rs`: `spawn_task` with `TaskContext` (progress, is-cancelled, sleep until cancelled); `Task` (cancel; `Task::after` is a timer); `TaskEnd` (done, cancelled, failed on panic); `run_task_messages` runs callbacks on the UI thread. Only the latest progress is kept, so a busy task wakes the UI thread once.
- `spawn_task_with`, `TaskPriority`, `Task::set_priority` and `TaskContext::priority`; the system's calls are in `crates/dovetail-desktop/src/platform/thread_priority.rs`. Tests: a stand-in for the system in `task.rs`, each system's own class in `thread_priority.rs`, and a real window's task in `dovetail-testing`.
- `crates/dovetail-core/src/dialogs.rs`: `FileDialogs` host, `FileDialog` (open, save or choose a folder; title, folder, name, filters), `show_file_dialog` (says when there is no dialog).
- `dovetail-core`: `Element::window_title`, `Element::close_guard`, `CloseGuard::close_now`, `Element::value`, `Role::ProgressBar`, `Role::Dialog`.
- `crates/dovetail-desktop/src/app/lifecycle.rs`: tasks wake the event loop through its proxy; window titles follow elements after layout; close requests go to the close guard first; windows whose guard calls `close_now` close at the end of the turn; `Context::request_close` closes as the user would.
- `crates/dovetail-desktop/src/dialogs.rs` and `platform/`: the system file dialogs, with tests of the Linux arguments. `platform/windows_folder.rs` chooses folders on Windows; its tests make the system's dialog without showing it.
- `FilePicker` in `crates/dovetail-documents/src/views.rs` chooses folders when the system has no dialog: `crates/dovetail-documents/tests/choose_folder.rs`. `examples/files` has File > Open Folder, which its self-test runs with a test host.
- AccessKit: progress bars carry a value 0–100; dialogs are modal.
- `dovetail-controls`: `ProgressBar`; `Dialog` with `DialogButton`s (first button takes focus, Escape calls `on_cancel`). A long title or message wraps, and so do the reasons and progress messages that the document and print dialogs show (`crates/dovetail-controls/tests/dialog_text.rs`, `crates/dovetail-documents/tests/long_text.rs`).
- `crates/dovetail-documents/src/document.rs`: `Document<T>` (`edit`; each state numbered, so undoing to the saved state counts as saved), `DocumentFile`, `DocumentKind` (the format), `FileState`, `Question`, `After`. Saving writes `NAME.saving` and renames it over the old file.
- `DocumentKind::new` takes a `to_bytes` that gives bytes or a `Result` (`IntoSaved`). An error refuses the save with `DocumentError::Refused`: the file, the unsaved changes and the last snapshot stay, the frame shows the reason, and what was to follow does not happen. Recovered work that is refused keeps the snapshot it came from.
- `crates/dovetail-documents/src/saving.rs`: saving and timed recovery copies on a task, for a kind with `DocumentKind::for_task` ([#131](https://github.com/obsidianreachltd/dovetail-ui/issues/131), D0066), and `DocumentFile::is_saving`. Tests: `crates/dovetail-documents/tests/saving.rs`. `examples/document-editor` saves its boards this way.
- `crates/dovetail-documents/src/recovery.rs`: `Recovery`, `Recovered`; `NAME.recover` (written through a new file) and `NAME.lock` held by `File::try_lock`; `found` skips held files and removes stray locks.
- `crates/dovetail-documents/src/views.rs`: `DocumentFrame` (questions for unsaved changes, failure and recovery; the drawn file dialog), `TaskProgress`; `add_commands` defines New, Open, Save, Save As, Undo and Redo.
- `crates/dovetail-documents/tests/documents.rs`: model, saving, failures that change nothing, commands and questions, closing, recovery, refused saves.
- `examples/documents`: a board of parts in its own text format (`dovetail-board 1`); add, delete, move and rename are commands; "Check board" is a 40-step task with progress and Cancel; recovery in the settings folder or `DOVETAIL_RECOVERY_DIR`. `--self-test` runs the whole lifecycle with a test file-dialog host, including killing a child copy and recovering its work.

## Left to do

- [ ] Check by hand on Windows: the real Open and Save dialogs, both cancelled and with a file chosen (UI Automation cannot reach the dialog's name box). Then set the milestone Done.
- [ ] Check by hand on Windows and macOS (Linux passed, with `zenity`, with `kdialog` and with the drawn dialog): File > Open Folder in `examples/files`, cancelled, with a folder chosen, with a new folder made in the dialog, and a second time, when it starts in the folder chosen before.

## Notes

- The slower frames that led to D0057 were measured on macOS only. Windows and Linux have not been measured, nor how much longer background work takes.
- System file dialogs run their own loop while open; winit holds back events meanwhile. If this goes wrong on a system, show the dialog from the next turn of the event loop.
- The drawn dialog has been seen choosing a folder on a Linux system without `zenity` or `kdialog`, but not opening or saving a file there.
- The crash test kills only a child process it started, which writes only in its own temporary folder.

## Follow-up

- Opening a file and recovering work still read it and make the document on the UI thread.
- `to_bytes` cannot report progress, so a save has none to show.
