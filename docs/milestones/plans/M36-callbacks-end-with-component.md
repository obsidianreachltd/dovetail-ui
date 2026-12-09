# M36 plan — Callbacks that end with their component

| Field | Value |
|---|---|
| ID | M36 |
| Status | Planned |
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

1. [ ] **Settle D0046, then accept it.** [D0046](../../decisions/D0046-callbacks-belong-to-a-component.md) proposes owners for callbacks, timers and tasks, and a logged warning for a late `update` or `set` on state that has gone. The user agrees it, or changes it, and it is set to Accepted, with its row in the decision list.
2. [ ] **Owners in `dovetail-core`:**
   - one thread-local owner, set while a component builds (in `reactive::building`) and while a callback runs, and put back afterwards, even after a panic;
   - `Callback` keeps the owner it was made under, and `call` runs as that owner. A callback made with no owner runs with none;
   - `owner()` gives the owner now, and `with_owner(owner, f)` runs `f` as another owner or as none. Both are exported from core and the facade;
   - unit tests: a callback made in a build runs as its component; one passed to a child runs as the parent; nested calls put the owner back; a panic in a callback puts it back.
3. [ ] **Timers and tasks end with their owner** (criteria 1 to 3):
   - each entry in `TASKS` keeps the owner it started under;
   - `reactive::dispose` ends the owner's timers and tasks after it releases the runtime: a task is marked cancelled, both are taken out of the list, and their callbacks are dropped without being called. The UI thread is woken, so `tasks_running` and the desktop see it;
   - the documentation of `Task::after`, `spawn_task` and `Task::is_running` says who owns the callbacks, with an example of each, and of starting work that must go on with `with_owner(None, ..)`;
   - tests with `TestUi` and its clock (criterion 5): a timer whose component is removed before it is due never runs; a task's progress and end never run once its component is removed, and its work sees `cx.check()` fail; a timer started from a click belongs to the component that wrote the handler; timers and tasks started outside any component still run.
4. [ ] **A late change to state that has gone:** `update` and `set` with `#[track_caller]` write `warning!("state", ..)` with the file and line, and drop the change, as D0046 decides. `try_update`, `map`, `get` and `InUse` stay as they are. Tests check the warning with `TestUi::logged`, and that a test can still find it.
5. [ ] **The framework's own timers and tasks:** for each user listed in the starting point, decide whether ending with its owner is right, and change those that must go on:
   - **`Settings`:** its write timer must not be lost, and a cancelled timer must not leave `pending` set, which would stop later writes. It takes `owner()` when made;
   - **a `Document`'s recovery copy:** the timer belongs to the component that made the document, not the panel that edited it;
   - **image decoding** in `media.rs`: the cache is shared, and other images wait on the same decode, so it must not end with the first image that asked;
   - **the tooltip, the palette, media animation, the file dialogs and printing:** check each, and test the ones that change;
   - **docking:** check whether moving a panel removes its content's components, and so ends their work. If it does, record it in the documentation and decide here whether it must change;
   - **menus and the tray:** look for the same bug in other callbacks the system holds. Record what is found under Follow-up, or as a bug.
6. [ ] **The guide** (criterion 4): chapters 8 to 10 use `update` again in `check_spacing`. Chapter 8's note says that late callbacks end with their component, and that `try_update` is still needed only for state the code reaches some other way, such as a handle kept outside its component. Copy the samples again, and add a line to B0023's notes.
7. [ ] **A window that closes while a timer waits** (criterion 5): a `TestWindows` test that opens a window, starts a timer and a task from a click, closes the window, and advances past the timer. Nothing runs, nothing is logged, and nothing panics. Then the guide's chapters 8, 9 and 10 self-tests pass 20 runs in a row on Windows, and a CI step, "Guide late callbacks (M36)", runs each 20 times on all three systems.
8. [ ] **Writing it down:** `docs/architecture/` (the reactive design and tasks), the glossary (owner), and a line in `AGENTS.md` if a rule holds across milestones.
9. [ ] **The report,** then the status in the overview, this plan and the matrix.

Every step ends with `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and every example's `--self-test`.

## Prototypes and open decisions

- **D0046** decides the owner of a callback, a timer and a task, and what a late `update` does. It is Proposed, and step 1 settles it. No prototype is needed: the change is in core and can be tested headless.
- **Warning or panic:** D0046 proposes a warning. If the user prefers a panic with a clearer message, step 4 does that instead, and D0046 says so.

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
