# M36 plan — Callbacks that end with their component

| Field | Value |
|---|---|
| ID | M36 |
| Status | Done |
| Overview | [M36 overview](../overviews/M36-callbacks-end-with-component.md) |
| Last updated | 2026-12-09 |

## Goal

A timer from `Task::after`, and a task's progress and end from `spawn_task`, stop when the component that started them is removed, so a late callback can no longer change state that has gone.

## Starting point

- **Timers and tasks** (`dovetail-core/src/task.rs`): one thread-local list, `TASKS`, holds every timer and task, with its callbacks. `run_task_messages`, which the desktop calls in `new_events`, fires the timers that are due and gives tasks' progress and ends to their callbacks. Nothing records who started them.
- **State** (`dovetail-core/src/reactive.rs`): each component has a scope that owns its signals. `dispose(id)`, called from `Tree::remove`, bumps the generation of each slot it owned, so its handles fail with `StateError::Disposed`. `update` and `set` panic on that error, and `try_update` returns it. `reactive::current()` is the component that is building, and is `None` while an event handler runs.
- **Callbacks** (`view.rs`): `Callback<T>` is an `Rc<dyn Fn(T)>`, compared by pointer. `ui!` turns a closure into one while the component that wrote it builds.
- **Users of timers and tasks in the framework:** `Settings`' write (`kept.rs`), a `Document`'s recovery copy (`document.rs`), image decoding and animation in `media.rs`, the tooltip's delay, the command palette, the file dialogs on Linux (`dovetail-desktop/src/dialogs.rs`), printing (`printing.rs`) and the installer (`dovetail-cli`).
- **The guide:** since B0023's fix, chapters 8 to 10's `check_spacing` uses `try_update` in three late callbacks, and chapter 8 explains why.
- **M29's log:** `warning!` with a part, and `TestUi::logged` and `TestWindows::logged` for tests.
- **Docking** builds a panel's content again when the panel moves (`dovetail-docking/src/views.rs`).

## Steps

1. [x] **Settle D0046, then accept it.** [D0046](../../decisions/D0046-callbacks-belong-to-a-component.md) proposes owners for callbacks, timers and tasks, and a logged warning for a late `update` or `set` on state that has gone. The user agrees it, or changes it, and it is set to Accepted, with its row in the decision list.
   - **Done on 2026-12-09:** the user accepted D0046 as written, with the logged warning rather than a panic. It is Accepted in the record and in the decision list, and M36 is now In progress. No code changed in this step.
2. [x] **Owners in `dovetail-core`:**
   - one thread-local owner, set while a component builds (in `reactive::building`) and while a callback runs, and put back afterwards, even after a panic;
   - `Callback` keeps the owner it was made under, and `call` runs as that owner. A callback made with no owner runs with none;
   - `owner()` gives the owner now, and `with_owner(owner, f)` runs `f` as another owner or as none. Both are exported from core and the facade;
   - unit tests: a callback made in a build runs as its component; one passed to a child runs as the parent; nested calls put the owner back; a panic in a callback puts it back.
   - **Done on 2026-12-09:**
     - **the owner:** a thread-local `OWNER` in `reactive.rs`, apart from the building component the runtime keeps for subscriptions, so a callback that runs as its owner does not make its reads subscribe anyone. `owner()` reads it, and `with_owner(owner, f)` sets it and puts it back with a guard's `Drop`, so a panic puts it back too. `reactive::building` runs the build inside `with_owner(Some(id), ..)`;
     - **`Callback`:** keeps the owner from when it was made, and `call` runs the handler inside `with_owner`. `Callback::owner()` gives it. A callback made with no owner runs with none, even inside a build;
     - **done differently from D0046's consequences:** the owner is kept with the handler behind the same `Rc`, as `Rc<Handler<dyn Fn(T)>>`, so a `Callback` is still one pointer and no bigger. A first try with the owner beside the pointer made `Callback` 16 bytes bigger, and clippy's `result_large_err` then failed on the desktop's `DragState`;
     - **exported:** `owner` and `with_owner` from `dovetail-core`'s root, so the facade has them as `dovetail::owner` and `dovetail::with_owner`. Both have examples that run as doctests;
     - **tests:** `dovetail-core/tests/owners.rs` has 7: a callback made in a build runs as its component; a callback passed to a child runs as the parent, inside the child's own wrapper; a callback made while another runs takes its owner; a callback with no owner runs with none inside a build; `with_owner` nests and puts each owner back; and a panic in a callback, or in a build, puts the owner back;
     - **checked:** `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass on Windows. The self-tests of all 20 examples and the guide's 10 chapters pass.
3. [x] **Timers and tasks end with their owner** (criteria 1 to 3):
   - each entry in `TASKS` keeps the owner it started under;
   - `reactive::dispose` ends the owner's timers and tasks after it releases the runtime: a task is marked cancelled, both are taken out of the list, and their callbacks are dropped without being called. The UI thread is woken, so `tasks_running` and the desktop see it;
   - the documentation of `Task::after`, `spawn_task` and `Task::is_running` says who owns the callbacks, with an example of each, and of starting work that must go on with `with_owner(None, ..)`;
   - tests with `TestUi` and its clock (criterion 5): a timer whose component is removed before it is due never runs; a task's progress and end never run once its component is removed, and its work sees `cx.check()` fail; a timer started from a click belongs to the component that wrote the handler; timers and tasks started outside any component still run.
   - **Done on 2026-12-09:**
     - **the owner:** each entry in `TASKS` keeps `owner()` from when `Task::after` or `spawn_task` was called;
     - **ending with it:** `task::end_owned_by(id)` takes the component's timers and tasks out of the list, marks each cancelled, and drops their callbacks without calling them, after the list is released. `reactive::dispose` calls it last, after the state has dropped. It costs nothing when no task is running;
     - **done differently:** the UI thread is not woken. The removal happens on the UI thread, during a tree update, and ending a timer only makes the next wake later. A wake that finds nothing due does no harm;
     - **documentation:** the module, `Task::after`, `spawn_task` and `Task::is_running` say who owns the callbacks. `Task::after` has an example of a timer that ends with its component, and one started with `with_owner(None, ..)`; `spawn_task` has one of work that checks `cx.check()`. All run as doctests;
     - **tests:** `dovetail-testing/tests/late_callbacks.rs` has 7 with `TestUi` and its clock. A component's buttons start a timer, a timer that starts a second one, a timer with no owner, and a task, and their callbacks change its state with `update`, as the guide's check does. When the component is removed, its timer never fires, the second timer of the chain never fires, and its task's progress and end never come, while its work sees it was cancelled and stops. Nothing is logged and nothing panics. A timer while the component lives, a timer with no owner, and a timer and a task started outside any component all still run. A unit test in `task.rs` checks that removing a component ends only its own timers and tasks;
     - **the tests test the change:** with the call in `dispose` taken out, the three tests of removal fail and the other four pass;
     - **checked:** `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass on Windows. The self-tests of all 20 examples and the guide's 10 chapters pass. The framework's own timers, such as `Settings`' write, now end with their owner too, which step 5 checks.
4. [x] **A late change to state that has gone:** `update` and `set` with `#[track_caller]` write `warning!("state", ..)` with the file and line, and drop the change, as D0046 decides. `try_update`, `map`, `get` and `InUse` stay as they are. Tests check the warning with `TestUi::logged`, and that a test can still find it.
   - **Done on 2026-12-09:**
     - **`update` and `set`** are `#[track_caller]`. On `StateError::Disposed` they write `warning!("state", "a change at <file>:<line> was dropped: this state belonged to a component that has been removed")` and return. `set` passes its caller on, so the line is the application's. On `StateError::InUse` they still panic;
     - **unchanged:** `try_update` returns `Disposed` and logs nothing; `map` and `get` still panic on state that has gone, as they have no value to give;
     - **documentation:** `update` and `set` say what happens to a late change, and `update` has an example of a handle kept past its component, which runs as a doctest;
     - **tests:** 3 unit tests in `reactive.rs`: a late `update` and `set` each log one warning with the part `state` and the line of the call, and `try_update` logs nothing; a late read still panics; a change inside its own `update` still panics. `a_late_change_to_state_that_has_gone_is_logged_not_a_panic` in `dovetail-testing/tests/late_callbacks.rs` keeps a handle past its component, as a menu might, and finds the warning with `TestUi::logged`;
     - **checked:** `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass on Windows. The self-tests of all 20 examples and the guide's 10 chapters pass.
5. [x] **The framework's own timers and tasks:** for each user listed in the starting point, decide whether ending with its owner is right, and change those that must go on:
   - **`Settings`:** its write timer must not be lost, and a cancelled timer must not leave `pending` set, which would stop later writes. It takes `owner()` when made;
   - **a `Document`'s recovery copy:** the timer belongs to the component that made the document, not the panel that edited it;
   - **image decoding** in `media.rs`: the cache is shared, and other images wait on the same decode, so it must not end with the first image that asked;
   - **the tooltip, the palette, media animation, the file dialogs and printing:** check each, and test the ones that change;
   - **docking:** check whether moving a panel removes its content's components, and so ends their work. If it does, record it in the documentation and decide here whether it must change;
   - **menus and the tray:** look for the same bug in other callbacks the system holds. Record what is found under Follow-up, or as a bug.
   - **Done on 2026-12-09:**
     - **`Settings`:** its write timer starts with no owner. It holds only a weak pointer, so it does nothing once the settings go. Without this, a change made from a component that was then removed was not written, and `pending` stayed set, so no later change was written either. Test: `a_change_from_a_component_that_goes_is_still_written` in `dovetail-core/tests/kept_settings.rs`;
     - **a `Document`:** keeps `owner()` from when it was made. Its recovery timer starts as that owner, and so does `choose`, which shows the file dialog for Open and Save As: the question whose button got there closes at once, and on Linux the dialog answers through a task. Tests in `dovetail-documents/tests/documents.rs`: `a_recovery_copy_is_written_when_the_editing_panel_goes`, and `save_as_from_a_question_that_closes_still_saves`, with a stand-in dialog that answers through a task;
     - **image decoding:** the shared decoding starts with no owner, and each waiting image's callback still runs as that image. An image that went while it waited is not told: `finish` checks that its state is still there. Tests in `dovetail-controls/tests/media.rs`: `an_image_still_loads_when_the_one_that_started_its_decoding_goes`, and `an_image_that_went_while_it_waited_is_not_told`, where the tree keeps the first image's component for the second;
     - **printing:** `Printing` keeps `owner()` from when it was made, and its PDF and `lp` tasks start as that owner. Dovetail's own print dialog calls `print_with_lp` from its button and then closes, which would have cancelled the print. Test: `a_save_started_from_a_dialog_that_closes_still_ends` in `dovetail-print/tests/print.rs`;
     - **found on the way, and fixed: element handlers had no owner.** `KeyHandler`, `PointerHandler` and `DropHandler` now keep their owner as `Callback` does, in a shared `reactive::Owned` behind one `Rc`, and run as it. The palette's long press starts its timer from a `PointerHandler`, and so may an application's canvas. `CursorHandler` only reads, so it has none. Test: `element_handlers_run_as_the_component_that_made_them` in `dovetail-core/tests/owners.rs`;
     - **found on the way, and fixed: commands ran as whoever ran them.** A command run from a menu that closes, or from the palette, would start work owned by that menu. `Commands` now runs each command as the component that was the owner when it was defined. Test: `a_command_runs_as_the_component_that_defined_it` in `dovetail-commands`;
     - **left as they are, and right:** the tooltip's delay and the palette's long press end with their control, and keep their `try_update` guards from B0009, which do no harm. An animation's frame timer starts in the `Image`'s build and ends with it. The installer's task belongs to its window's component. A file dialog's task on Linux belongs to whoever showed it, so a dialog shown by a component that goes is dropped with it, which is right when no one waits for its answer;
     - **docking:** moving a panel does remove its content's components, as `Dock`'s documentation said, so the timers and tasks they started end. That is what D0046 means, and matches the rule to keep state outside a panel. `Dock`'s documentation now says so, and to start work that must go on from the application's components, a command, or `with_owner`;
     - **menus, the tray and notifications:** their events reach the application through `Callback`s, so they carry owners. A late one, such as a notification clicked after its component has gone, no longer panics: a change it makes is logged and dropped (step 4). Skipping such a callback altogether is D0046's rejected alternative, kept for later;
     - **not changed: closures inside `dovetail-data`** (a property grid's setters, and others) run as the data view's own components, not the application's. None starts a timer or task today. If one is ever started from them, it ends with the view's row. Recorded for the report;
     - **checked:** each new test fails without its fix and passes with it. `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` pass on Windows. The self-tests of all 20 examples and the guide's 10 chapters pass.
6. [x] **The guide** (criterion 4): chapters 8 to 10 use `update` again in `check_spacing`. Chapter 8's note says that late callbacks end with their component, and that `try_update` is still needed only for state the code reaches some other way, such as a handle kept outside its component. Copy the samples again, and add a line to B0023's notes. Done on 2026-12-09: in chapters 8, 9 and 10, `check_spacing` uses `update` again in its three later callbacks, with a comment saying they belong to the component that started the check. That is the component that defined the command, because commands run as the component that defined them (step 5), and it also holds `p.check`. Chapter 8's note now says later callbacks end with their component and when `try_update` is still needed. The samples were copied again, and B0023's notes have a line on the framework fix. fmt, clippy, the workspace tests and all 30 self-tests passed on Windows.
7. [x] **A window that closes while a timer waits** (criterion 5): a `TestWindows` test that opens a window, starts a timer and a task from a click, closes the window, and advances past the timer. Nothing runs, nothing is logged, and nothing panics. Then the guide's chapters 8, 9 and 10 self-tests pass 20 runs in a row on Windows, and a CI step, "Guide late callbacks (M36)", runs each 20 times on all three systems. Done on 2026-12-09: `a_window_that_closes_while_a_timer_waits_is_not_called_back` in `dovetail-testing/tests/windows.rs` opens a real window, starts a 200 ms timer and a task from a click, closes the window and waits 500 ms. No callback runs, the task's work is told to stop, no task is left running, and nothing is logged at warning or above. With `end_owned_by` taken out of `dispose`, it fails because a callback ran. On Windows, chapters 9 and 10 passed 20 runs of 20. Chapter 8 failed 1 of 20 at its plant drag, which no timer or task reaches, then passed 20 of 20; that is recorded as [B0026](../../bugs/B0026-guide-chapter-8-drag-step-flaky.md). The CI step "Guide late callbacks (M36)" runs each chapter 20 times on all three systems, with one display a chapter on Linux, and the window self-test job's time limit went from 30 to 45 minutes to fit it. The first CI run failed the new test on macOS: it checked for no warnings at all, but the log holds the whole program's, and an earlier test had logged a slow frame. It now looks only for warnings with the part `state`, which a late change writes, and still fails without the fix. fmt, clippy, the workspace tests, the 14 window tests and all 30 self-tests passed on Windows. On 2026-12-09 CI passed on all three systems, at `623474a`, with the step's 60 runs on each. The step was then taken out of CI at the user's request, and the job's time limit went back to 30 minutes: the real-window test and the tests with `TestUi` cover the cause, and the guide self-test step still runs each chapter once.
8. [x] **Writing it down:** `docs/architecture/` (the reactive design and tasks), the glossary (owner), and a line in `AGENTS.md` if a rule holds across milestones. Done on 2026-12-09: the architecture overview's state model has an "Owners" section, saying who owns a callback, timer and task, that commands run as the component that defined them, what removing a component ends, how work that must go on starts, and what a late change does. Its "Removing" line now says timers and tasks end too. There is no separate design document for tasks, so the section covers both. The glossary has "Owner". `AGENTS.md` has one line under "Writing framework code", because the rule holds for all framework code: timers and tasks end with their component, and work that must outlive it starts with `with_owner(None, ..)` or its object's owner. fmt, clippy, the workspace tests and all 30 self-tests passed on Windows.
9. [x] **The report,** then the status in the overview, this plan and the matrix. Done on 2026-12-09: the [report](../reports/M36-callbacks-end-with-component.md) is written from its template. Criteria 1, 2, 3 and 5 were met then, and criterion 4 waited for Linux and macOS. CI passed on all three systems on 2026-12-09, at `623474a`, so all five are met. The report, the overview, this plan and the matrix say Done, 5/5.

Every step ends with `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and every example's `--self-test`.

## Prototypes and open decisions

- **D0046** decides the owner of a callback, a timer and a task, and what a late `update` does. Accepted on 2026-12-09, in step 1. No prototype is needed: the change is in core and can be tested headless.
- **Warning or panic:** settled in step 1. A late `update` or `set` logs a warning, as D0046 says.

## Risks

- **Work that must go on is cancelled:** a save or a print started from a dialog that then closes. Step 5 checks each framework user, and the documentation shows `with_owner(None, ..)`. An application that meets it sees its task end as if it never finished, so the tests in step 5 cover each case found.
- **A stuck flag:** code that keeps a `Task` and checks `is_running` or a "waiting" flag, as `Settings` does, may wait for an end that never comes. Step 5 looks for every `Task` kept in state.
- **Docking moves end work:** if moving a panel removes its content's components, a drag could cancel a running task. Step 5 checks it before the guide or applications depend on it.
- **The wrong owner:** a callback made in one component and called for another. Callbacks passed down as properties belong to the parent that wrote them, which is the one whose state they use. Step 2's tests cover passing down and nesting.
- **Hidden bugs:** a warning in place of a panic could hide a mistake. The warning names the file and line, and tests can read it with `logged`.
- **A panic while a callback runs** must not leave the wrong owner set, or later work would belong to a component that has gone. The owner is put back by a guard's `Drop`.

## Testing

- **Unit tests in core** for owners, callbacks, timers, tasks and `dispose`, with `TestClock` and no threads left waiting.
- **`TestUi` tests** for a component removed while its timer or task waits, and for work started outside any component.
- **`TestWindows` test** for a window closed while a timer and a task wait.
- **Self-tests:** every example after each step, and the guide's chapters 8 to 10 20 times in a row on Windows by hand, and on Linux and macOS through the new CI step.
- **Checks by hand:** none beyond the self-tests, as nothing here depends on the system.

## Done when

1. A `Task::after` timer started by a component never runs after the component is removed.
2. A task's progress and end callbacks never run after their component is removed, and its work is cancelled.
3. Timers and tasks started outside any component still run as before.
4. The guide's chapters 8 to 10 use `update` again, and their self-tests pass 20 runs in a row on each system.
5. Tests cover each case with `TestUi` and `TestWindows`.
