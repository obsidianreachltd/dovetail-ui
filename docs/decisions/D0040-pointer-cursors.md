# D0040 — Pointer cursors: CSS's shapes in core, chosen by the session, with cursors by place and a busy flag

| Field | Value |
|---|---|
| ID | D0040 |
| Status | Accepted |
| Date | 2026-12-04 |

## Context

[M32](../milestones/overviews/M32-pointer-cursors-and-polish.md) lets an element ask for a pointer cursor, such as a double arrow over a dock splitter. Today there is no cursor at all: core has no type for one, and the desktop never calls winit's `Window::set_cursor`. Four questions must be settled before the work starts:

- **The name.** `Session::cursor()` already means where the pointer is, and `TextCursor` is the caret.
- **The shapes.** Which ones core offers, and what each system shows for them.
- **Cursors by place.** Some elements need a cursor that depends on where the pointer is inside them: a link inside rich text, or a handle on a canvas. But `PointerKind::Move` comes only while a button is held, so an element cannot follow the pointer as it moves over it.
- **Busy.** How a part of a window says it is busy, so the pointer and assistive tools show it.

What winit 0.30.13 gives, which this decision builds on:

- `CursorIcon`, from the `cursor-icon` crate, with the shapes named in CSS's `cursor` property and two more from Linux cursor themes;
- `Window::set_cursor` and `Window::set_cursor_visible`;
- on Windows, the system's cursors: `Grab`, `Grabbing`, `Move` and `AllScroll` show the four-way arrow, and `ContextMenu`, `Cell`, `Alias`, `Copy`, `ZoomIn` and `ZoomOut`, which have no Windows cursor, show the arrow;
- on macOS, `NSCursor`'s cursors, with a hand for `Grab` and `Grabbing`, and zoom, copy and link cursors;
- on Linux, the cursor theme's cursors by their CSS names, on X11 and Wayland.

AccessKit 0.25.2 has a `busy` flag on a node.

## Decision

- **The name is `CursorIcon`,** in `dovetail-core`, as in winit and its docs.
  - An element asks for one with `Element::cursor`, a field of type `Option<CursorIcon>`, set with `.cursor(CursorIcon::Text)`.
  - The session's place of the pointer is renamed: `Session::cursor()` and `set_cursor()` become `pointer()` and `set_pointer()`. The crates are not yet published, and only the desktop, the session's tests and the testing crate call them.
  - The shape the window should show is `Session::cursor_icon()`, and `TestUi::cursor_icon()` in tests.
- **The shapes are CSS's,** all 34 that winit has, plus `Hidden`. The enum is `#[non_exhaustive]`, so more can come later, such as cursors from the application's own pictures.
  - `Default`, `ContextMenu`, `Help`, `Pointer`, `Progress`, `Wait`, `Cell`, `Crosshair`, `Text`, `VerticalText`, `Alias`, `Copy`, `Move`, `NoDrop`, `NotAllowed`, `Grab`, `Grabbing`, `EResize`, `NResize`, `NeResize`, `NwResize`, `SResize`, `SeResize`, `SwResize`, `WResize`, `EwResize`, `NsResize`, `NeswResize`, `NwseResize`, `ColResize`, `RowResize`, `AllScroll`, `ZoomIn`, `ZoomOut`, and `Hidden`.
  - winit's two Linux-only shapes, `DndAsk` and `AllResize`, are left out.
  - The desktop maps each to winit's shape of the same name. `Hidden` calls `set_cursor_visible(false)`, and the next other shape shows the pointer again.
  - Each system shows what winit gives it. Dovetail does not draw a shape a system lacks.
- **Dovetail's own controls use only shapes that look right on all three systems:** `Default`, `Text`, `Pointer`, `Crosshair`, `ColResize`, `RowResize` and `Progress`, and `Grabbing` for a dragged dock tab. On Windows `Grabbing` shows the four-way arrow, which still says that something is being moved. The checks by hand in M32 look at it on each system.
- **A cursor by place is a function the session calls,** `Element::cursor_at`, with a `CursorHandler`. It is built like `KeyHandler` and `PointerHandler`:
  - `CursorHandler::new(|q: &CursorQuery| -> Option<CursorIcon>)`;
  - `CursorQuery` gives the point inside the element, the text byte there as `PointerEvent::text_at` does, and the modifier keys held. It is `#[non_exhaustive]`;
  - `None` means no opinion: the element's `cursor` is used, then the elements round it, as if `cursor_at` were not there;
  - the handler only reads. It runs while the session chooses a cursor, not while a component builds, and it must not set signals. Its documentation says so.
- **Busy is a flag on an element,** `Element::busy`, for the element and everything inside it.
  - Inside it the pointer shows `Progress`, not `Wait`: the window still answers.
  - The element's AccessKit node is marked busy.
  - Busy does not disable anything. An application that wants the controls inside to stop working also disables them.
  - A whole window is busy when its root element is.
- **The session chooses the cursor in this order,** walking from the topmost element under the pointer out through the elements round it, as layout's hit tests already do:
  1. outside the window: no cursor is set;
  2. while an element holds the pointer, after a press on it: that element's cursor, wherever the pointer is;
  3. during drag and drop: the cursor the drag carries, `Grabbing` unless `DragData` gives another;
  4. over a scroll bar: `Default`;
  5. inside a busy element: `Progress`;
  6. inside a disabled element: `Default`;
  7. the nearest element, from the topmost one outwards, whose `cursor_at` gives a cursor or that has a `cursor`;
  8. otherwise `Default`.
- **The session chooses again** when the pointer moves, when a button goes down or up, when a modifier key changes, and after each layout. It says when the choice has changed, and the desktop sets the window's cursor only then. The session is told the modifier keys when they change, as the desktop already learns them from winit.

## Consequences

- An element asks for a cursor with one line, and a control's cursor can be tested headlessly with `TestUi::cursor_icon()`.
- Applications have every shape users know from the web and from other toolkits, with names they can look up.
- Code that calls `Session::cursor()` or `set_cursor()` changes to `pointer()` and `set_pointer()`: the desktop, the session's tests and the testing crate.
- The session keeps the modifier keys, and has one more walk through layout on each pointer move. The walk stops at the first element that answers, so it is short.
- A `cursor_at` handler that is slow makes the pointer slow. The documentation says to keep it to a lookup, as rich text's link lookup is.
- A shape can look different on each system, and some fall back to the arrow on Windows. Controls avoid those shapes; applications that use them see the fallback.
- Busy does not stop input. The documentation says to disable controls as well when they must not be used.

## Alternatives considered

- **Naming it `Cursor`:** winit's `Cursor` is a different type, an icon or a custom picture, and `TextCursor` is already the caret. `CursorIcon` is unambiguous.
- **Naming it `PointerShape` or `PointerIcon`:** clear, but a new word that no other toolkit, nor winit, nor CSS uses, so harder to look up.
- **Keeping `Session::cursor()` for the pointer's place:** `cursor()` beside `cursor_icon()` would read as the same thing. Renaming is cheap before the crates are published, and impossible without breaking them after.
- **Re-exporting winit's `CursorIcon` from core:** `dovetail-core` has no dependencies, and must not gain winit.
- **A smaller set of shapes:** each shape an application needed later would need a change to core. CSS's set is known, and winit already maps it.
- **A move event while no button is held, so an element follows the pointer and sets its cursor from a signal:** every pointer move would set a signal and rebuild a component. A function the session calls costs nothing until the pointer is over the element.
- **Areas with cursors, given as rectangles:** rich text would have to work out where each link is drawn, which layout knows and it does not.
- **Busy as `Wait`:** it says the window does not answer, which is not true while work runs in the background. Each system's guidance keeps `Wait` for that case.
- **Busy as a window setting on the session only:** it could not mark one panel busy while the rest of the window works, and AccessKit marks busy on nodes, not windows.
- **Busy that also disables:** some busy parts, such as a list that is still loading, stay usable. Disabling is already one flag away.
