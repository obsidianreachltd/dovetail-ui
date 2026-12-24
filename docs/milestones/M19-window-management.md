# M19 — Window management

| Field | Value |
|---|---|
| ID | M19 |
| Status | In progress |
| Depends on | M10, M11 |
| Last updated | 2026-12-24 |

## Summary

Give applications full control of their top-level windows: several of them, each remembering its size, position and state between runs, and staying on screen when monitors change. Document applications need one window per document, and a desktop application is expected to open where it was last closed.

## Scope

- **In:** a `Window` component, opened while shown and closed when it goes, with title, size, limits, resizing and state.
- **In:** the application's list of windows, bringing one to the front, and ending after the last window or not (macOS keeps running by default).
- **In:** window state (normal, maximised, minimised, full screen), saved as named text and restored, fitted onto the monitors there are.
- **In:** the list of monitors, with work area and scale, and readers that rebuild when it changes.
- **In:** modal windows that block their owner.
- **In:** full screen, with a command.
- **In:** `examples/multi-window`, with a `--self-test`.
- **Out:** drawing the window's own title bar and frame; the system draws them.
- **Out:** windows that are not rectangles, and see-through windows.
- **Out:** system window tabs, such as macOS's.

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A window closed and opened again comes back at the same size, position and maximised state, on Windows, Linux and macOS. | Partly met | `multi-window` self-test in CI on all three; checks by hand passed on Linux (X11, Wayland) and macOS; Windows by hand still to do. |
| 2 | A window saved on a monitor that is no longer there opens fully on one that is. | Met | Unit tests of `SavedWindow::fit` in `screen.rs`; second-monitor check by hand on Windows still to do. |
| 3 | A window in the component tree opens when shown and closes when it goes, checked by a test. | Met | `crates/dovetail-testing/tests/toplevel.rs`. |
| 4 | A modal window blocks input to its owner until it closes. | Met | Headless test in `toplevel.rs`; `multi-window` self-test; by hand on Linux and macOS. |
| 5 | The application closes after its last window, or stays running on macOS, as it chooses. | Met | `ExitPolicy`; self-test; Dock reopen checked by hand on macOS. |
| 6 | The example's self-test checks several windows, their saved state, and full screen. | Met | `cargo run -p example-multi-window -- --self-test`, in CI on all three systems. |

## Decisions

### D0029 — Windows in the component tree, saved as text, fitted onto the monitors there are (Proposed, 2026-11-26)

Accepted once the prototype's checks by hand on Windows are done (see Left to do).

- **Decision:** windows are declared with a `Window` component in `dovetail-core`, saved as Dovetail's own text in logical pixels, and fitted onto the monitors there are by a plain function. Dovetail blocks a modal window's owner itself on every system, and also uses the system's ownership where it has one.
- **Decision, `Window`:**
  - lives in `dovetail-core` beside `WindowHost`; it draws nothing, so docking and documents use it without depending on controls or the desktop;
  - opens when first shown and closes when it goes from the tree;
  - its content is built in the new window's own tree with the declaring component as context, so it sees provided values (theme) and the declarer's `use_state` survives the window closing and opening;
  - property changes (title, limits, state) go to the host while shown; user changes come back through `on_state` and `on_place`;
  - closing from the title bar calls `on_close`, and the window stays until the component stops showing it; with no `on_close` it closes.
- **Decision, state and full screen:** `WindowState` is `Normal`, `Maximised`, `Minimised` or `FullScreen`. Full screen is borderless on the window's monitor (winit `Fullscreen::Borderless`; on macOS the system's full-screen space). Display mode changes are left out. The command is `view.full_screen`: F11 on Windows and Linux, Control+Command+F on macOS. Shortcuts and menu keys gained the other modifier, written `MacCtrl`.
- **Decision, saved state:**
  - `SavedWindows`, made with `use_state(SavedWindows::new)`, holds every named window; `keep_in_file` reads a file and rewrites it on change, like `Dock::keep_in_file`. An unreadable file gives no saved places and returns the error.
  - Format: first line `dovetail-windows 1`; one line per window with name, logical position and size, the scale saved at, state, and the monitor by name, position and size.
  - The normal place is saved, not the maximised one. A window saved minimised opens in its state from before. A window saved full screen opens full screen.
  - A saved state wins over the `state` property on opening; the component is told through `on_state`.
  - On Wayland no position is read or saved; size and state are restored and the system places the window.
- **Decision, fitting:** a plain function with no platform code, tested on every system.
  - Monitor: the saved one if one has the same name, position and size; else the one the saved rectangle overlaps most; else the primary, centred.
  - Size kept in logical pixels, shrunk to the work area but not below the minimum.
  - Position moved so the whole window, frame included (`FRAME_ROOM`), is inside the work area.
  - Work area by platform code: `GetMonitorInfoW` on Windows, `NSScreen` `visibleFrame` on macOS, `_NET_WORKAREA` on X11 (cut down to each monitor). Elsewhere, as on Wayland, the whole monitor.
- **Decision, modal windows:**
  - while open, the desktop refuses the owner's presses, wheel, keys, text and title-bar close; hover and painting go on; a press on the owner brings the modal window to the front;
  - system ownership keeps it in front: an owned window on Windows (`with_owner_window`), a child window on macOS (`addChildWindow`), the dialog type and `WM_TRANSIENT_FOR` on X11, nothing on Wayland;
  - it opens centred on its owner and fitted onto the owner's monitor;
  - fallback if the checks by hand say so: also disable the owner on Windows with `EnableWindow`, for the system's flash and sound.
- **Decision, monitor changes:** the list is read again at start, and when a window opens, moves, changes scale or comes to the front. No timer ([D0008](M01-window-and-gpu.md)). A monitor unplugged while running is handled by the system, which moves its windows.
- **Decision, ending:** `ExitPolicy` is `AfterLastWindow` or `KeepRunning`, set with `Context::set_exit_policy` or passed to `run_windows_with`. `run_windows` defaults to `KeepRunning` on macOS and `AfterLastWindow` elsewhere. Programs run with `run` end after their last window everywhere. On macOS a Dock click with no window open rebuilds the root. Under a root, the primary window no longer closes every hosted window; a window declared in another window's tree goes with that tree.
- **Why:** before M19 only docking opened windows from components, only `dovetail dev` kept a place (in physical pixels), winit 0.30.13 has no modal windows and reports no monitor changes, and every program ended with its last window.
- **Consequences:**
  - windows are components, so headless tests check them with `TestUi`;
  - saved places survive scale changes, and a window never opens off screen;
  - docking and `dovetail dev` use `Window` and `SavedWindows`;
  - `dovetail-core` still has no dependencies;
  - new platform code for work area, ownership and the Dock click carries `// SAFETY:` comments;
  - `bring_to_front` must ignore the Alt press winit's `focus_window` sends on Windows.
- **Rejected:**
  - `Window` in `dovetail-controls`: docking and documents would depend on the controls.
  - Windows only from `Context`: state outside the tree, no headless tests.
  - Saving physical pixels: wrong size at another scale.
  - serde for the text: a new dependency for a few lines.
  - Modal by the system only: differs per system, Linux has a hint, Wayland nothing.
  - `EnableWindow` from the start: stops hover drawing on the owner, and Windows only. Kept as fallback.
  - Reading monitors on a timer: wakes the program while idle.
  - Keep running after the last window everywhere: not what Windows and Linux users expect.

### D0055 — Quitting asks every window first, and nothing closes until all agree (Proposed, 2026-12-24)

- **Decision:** when the application is asked to quit, each window's close guard is asked, as its close button asks it. They are asked one after another, the window in front first.
- **Decision:** no window closes until all have agreed, so Cancel keeps every window. `on_close` is not called: the windows go with the application, and a saved dock layout keeps its floating panels.
- **Decision:** `CloseGuard::keep_open` says the user chose to stay, which gives the quit up. `DocumentFrame` calls it. A close button pressed during a quit also gives it up.
- **Decision:** a window that agreed without a question is asked again after each question elsewhere, as its user may have changed something meanwhile.
- **Decision:** a guarded window behind a modal window cannot answer, so the modal window comes to the front and the quit is given up.
- **Decision:** windows that no component opened then get `Application::close_requested`. If one stays open, the application goes on.
- **Decision, macOS:** `applicationShouldTerminate:` is added to the delegate's class. Quit is answered with cancel and the event loop ends itself, so `run` and `run_windows` return.
- **Decision, macOS log-out:** a cancel would stop the log-out, so the system waits. If all windows agree it is told yes, components are removed, and the system ends the process: `run` does not return. If a window asks its user something, the log-out is cancelled, as nothing can be clicked while the system waits.
- **Why:** AppKit ended the process with `exit`. Unsaved work was lost with no question, and state was dropped while the thread ended, which could crash.
- **Consequences:** a guard that asks its user something should call `keep_open` on Cancel. Without it the quit goes on waiting, and agreeing to close that window later, other than with its close button, quits.
- **Rejected:** a menu item with an action of our own: it misses the Dock's Quit and logging out.
- **Rejected:** closing each window as it agrees: Cancel at the last would leave the user without the others.

## Built

- `WindowState`, `WindowLimits` (min, max, resizable, `clamp`), `WindowRequest` (`limits`, `state`, `on_state`, `modal`), `app_windows()`, `bring_to_front`: `crates/dovetail-core/src/window.rs`.
- `Window` component (title, size, position, limits, state, `on_close`, `on_state`, `on_place`, `name`, `saved`, `modal`, `follows_drag`, children), written by hand with the `ui!` builder: `crates/dovetail-core/src/toplevel.rs`.
- `Tree::contains` and `Session::contains`, so a host finds the window showing a component.
- `Monitor`, `ScreenRect`, `monitors()`, `set_monitors()`, `monitor_at()`, `FRAME_ROOM`, `SavedWindow::fit`: `crates/dovetail-core/src/screen.rs` (desktop places in physical pixels).
- `SavedWindows` with `keep_in_file`, format `dovetail-windows 1`: `crates/dovetail-core/src/saved.rs`.
- Desktop: `WindowOptions::with_limits` and `with_state`; `Context::window_state`, `set_window_state`, `set_window_limits`, `set_exit_policy`, `set_root`.
- `run_windows`, `run_windows_with`: `crates/dovetail-desktop/src/app/root.rs`. `ExitPolicy`: `app/manage.rs`.
- Quitting: `crates/dovetail-desktop/src/app/quit.rs` asks the windows, and `platform/macos_quit.rs` takes the system's request. `Context::request_quit` asks as the system does; `CloseGuard::keep_open` gives it up.
- Platform: `work_area` and `make_owned` in `crates/dovetail-desktop/src/platform/mod.rs`, with `windows.rs`, `macos_windows.rs` (also the Dock reopen delegate method) and `x11_windows.rs`.
- Closing a window while it changes to or from full screen on macOS: `crates/dovetail-desktop/src/app/closing.rs` keeps the system's window until the change ends, then closes it. `watch_full_screen` and `changing_full_screen` in `macos_windows.rs` follow the changes from AppKit's notifications.
- `DevState` in `crates/dovetail-desktop/src/dev.rs`: `dovetail dev` keeps every window in a `SavedWindows` file (`DOVETAIL_DEV_STATE`), named by opening order.
- Docking: `DockArea` shows a `Window` per floating stack; the dock layout still keeps their places.
- `add_full_screen`, `FULL_SCREEN`: `crates/dovetail-commands/src/window.rs`, with three unit tests.
- `TestUi` window host: `crates/dovetail-testing/src/host.rs`; `windows`, `window`, `switch_to`, `switch_to_main`, `close_window`, `set_window_state`, `move_window`; blocks modal owners.
- `TestWindows` additions: `set_root`, `window_titled`, `request_close`, `request_quit`, `blocked_by`, `set_state`, `set_position`, `move_to`.
- Tests: `crates/dovetail-testing/tests/toplevel.rs` (headless), `tests/windows.rs` (real windows: limits, maximise and restore, open maximised, full screen, closed while leaving full screen; `--features windows`, `--ignored`), `tests/quit.rs` (macOS's own Quit and log-out events, each in a program of its own), eleven `fit` tests and four text tests in core.
- `examples/multi-window`: main window, document windows, modal settings window, full-screen command; windows kept in `windows.txt` in its settings folder; self-test in `src/self_test.rs`.
- CI: the multi-window self-test on all three systems; on Linux under Xvfb with Openbox.
- Prototype: `prototypes/window-modal` (`--block both|dovetail|system`, `--check`).

## Left to do

- [ ] Checks by hand on Windows with `examples/multi-window`: move, resize, maximise, close and rerun (criterion 1); open the modal settings window and try to click, type into and close the owner (criterion 4); full screen with the command and the system's button.
- [ ] With a second monitor on Windows: save a window there, unplug it, rerun; it must open fully on the remaining monitor (criterion 2).
- [ ] Prototype checks by hand on Windows, with `cargo run -p prototype-window-modal -- --block both|dovetail|system`:
  - with `both`, clicks, keys and close on the owner do nothing, and the owner cannot come in front of the modal window from the taskbar or Alt+Tab;
  - with `dovetail`, the owner can come in front, and a click brings the modal window back;
  - with `system`, the owner still takes clicks;
  - whether the missing `EnableWindow` flash and sound are missed;
  - unplug, replug and rescale a monitor: whether a window event or the timer sees it first.
- [ ] Log out of macOS by hand, with and without unsaved work in `examples/documents`: it asks and stops the log-out with unsaved work, and does not hold it up without.
- [ ] Then accept D0029, or first write into it any change the checks call for (`EnableWindow`, or a system monitor notice).

## Notes

- **Alt press on Windows:** winit's `focus_window` sends a left Alt press with `SendInput` to be allowed to change the front window; some layouts report it as `AltGraph`. The window that comes to the front gets it, about 11 ms later. The desktop's `bring_to_front` ignores it for 250 ms.
- **States can be missed:** under Openbox when a window opens maximised, and on macOS when leaving full screen just after entering it. The desktop asks again every 300 ms, up to eight times. On macOS it reads the real full-screen state from the `NSWindow`, and leaves full screen itself when AppKit refused. A state counts as reached only once the window has stopped changing, because AppKit refuses full screen, after seeming to start, while another window is changing.
- **A window closed during a full-screen change came back on macOS:** AppKit ended the change by showing the closed window again, with nothing left to close it. It covered the next window, which was hidden and drew nothing. A window reaches its own size about half a second before it has left full screen, so its size does not show that the change is over.
- **State before place:** the desktop tells the state before the new place, so a window being maximised is not saved at its maximised size.
- **Windows does not hold a program-set size to the minimum,** so `set_window_size` applies the limits itself.
- **X11 cannot read a window's title back,** so the desktop keeps each title itself.
- **macOS:** a window opened maximised does not return to its place, and document windows may not open at their place; the desktop remembers each normal place and puts the window there itself. A child window must be attached to its owner only after it is shown, or AccessKit panics.
- **Linux CI needs a window manager** (Openbox): without one X11 windows cannot be maximised.
- **Wayland:** no positions, and modal windows are not kept in front by the system.
- **Tests of closing windows:** a click that closes its window must end its wait when the window closes, not when it draws. A label that shows window state changes on the rebuild after the state, so wait for the label.
- **Logging out of macOS** is tested with the event the system sends, sent by the program to itself. A real log-out has not been tried.
- **Docking self-test:** a floating window closes just after the frame that docks its panel, so checks must look again until they pass.
- The prototype's modal window took focus within 1 ms, and was 19 px (the title bar) from the owner's centre.

## Follow-up

- A way for a component to ask the application to quit, such as for an Exit command on Windows and Linux. Only `Context` can now.
- Mark a blocked owner's accessibility nodes as disabled, once assistive tools are checked by hand with modal windows.
- Each system's own monitor-change notice, such as `WM_DISPLAYCHANGE`, if reading on window events misses a case that matters.
- Run `dovetail dev` by hand with several windows to check `DevState` restores them.
