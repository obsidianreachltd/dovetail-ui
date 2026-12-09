# Glossary

Plain meanings of the terms used in these documents.

| Term | Meaning |
|---|---|
| Accessibility tree | A description of the UI (roles, names, states, actions) that assistive tools such as screen readers read. |
| AccessKit | A Rust library that connects an application's accessibility tree to each operating system's accessibility services. |
| Animated value | A value that eases from where it is to a new target over a transition's time, as `use_animated` gives (M18). |
| Axis | The way things are laid out or run: across, or up and down (`Axis`, M30). |
| Check state | Whether something is on, off, or mixed: on for part of what it applies to, as a check box over a list that is partly chosen (`CheckState`, M30). |
| CLDR | The Unicode Common Locale Data Repository: each language's plural rules, number and date formats, names of months and days, and direction. Dovetail generates its tables from it (M22, D0037). |
| Component | A reusable part of a UI, such as a button or a panel. It has properties, events, state and children. |
| Crate | A Rust package. Dovetail is split into several crates. |
| Declarative UI | Describing what the UI should look like, and letting the framework work out how to update it. |
| Device loss | When the GPU device stops working (for example after a driver update) and must be created again. |
| Dirty state | A document has changes that are not saved yet. |
| DPI, display scale | How many physical pixels each logical pixel uses on a screen, for example 150%. |
| Event | A message that something happened, usually a user action such as a click. |
| Exit policy | Whether an application ends when its last window closes, or keeps running, as macOS applications do (`ExitPolicy`, M19). |
| Facade crate | The `dovetail-ui` package (used in code as `dovetail`), which re-exports the common parts so applications need only one import. |
| Fluent | A simple format for messages, from Mozilla. Dovetail reads a subset of it in its `.ftl` files (M22). |
| Frame | One picture of a window, drawn at the display's rate while something moves. A component asks for the next one with `request_frame()` (M18). |
| GPU | The graphics processor. Dovetail draws with it through wgpu. |
| Headless test | A test that runs components with no window or GPU, as `TestUi` does (M20). |
| Identity | What makes a component the same component between updates, so it keeps its state. |
| IME | Input method editor. A system tool for typing languages such as Chinese or Japanese, where several key presses build up one character. |
| Key (view key) | A stable value that tells the framework which item in a list is which, even when the list changes (`ViewKey`). |
| Length | How big an element wants to be along one axis: just big enough for its content, a fixed number of logical pixels, or all the space its parent offers (`Length`, M30; before M30 it was called `Size`). |
| Less motion | A system setting for people whom movement on screen troubles. With it set, Dovetail's transitions jump to their end and animated images stay still (`reduce_motion()`, M18). |
| Locale | A language, and maybe a script and a region, written as a BCP 47 tag such as `en-GB` or `ar-EG`. It decides an application's words, and how numbers and dates are written (`Locale`, M22). |
| Log | The messages the framework and the application write as they run, each with a level (error, warning, information or detail) and a part, kept in a file for each run in the settings folder's `logs` folder (`error!`, `info!` and the others, M29, D0045). |
| Message | One piece of an application's text, kept by name in a file for each language and looked up with `tr!`, so it can be translated (M22). |
| Mirroring | Laying a window out from the right for a language written right to left, such as Arabic or Hebrew: rows, alignment, scroll bars and pointing icons change sides (M22). |
| Modal window | A window that blocks input to the window it belongs to until it closes, such as a settings window (M19). |
| Monitor | One screen the system shows windows on. It has a place on the desktop, a size, a scale and a work area (M19). |
| Owner | The component a callback, timer or task belongs to: the one building, or whose callback was running, when it was made. Removing the component ends its timers and tasks (`owner()`, `with_owner`, M36, D0046). |
| Panic report | A file the framework writes when code on the user interface's thread panics: what happened and where, what was saved, and the program, system and GPU. The next start can show it (`CrashReport`, `CrashReportDialog`, M29, D0045). |
| Part (of the log) | A short name for what a log message is about, such as `files` or `gpu`, so `DOVETAIL_LOG` can choose what is kept for each (M29). |
| Plural form | Which form of a word a number takes in a language, such as "1 file" and "2 files". English has two forms, and Arabic six (`PluralCategory`, M22). |
| Point | A place in logical pixels, across from the left and down from the top (`Point`, M30). |
| Procedural macro | Rust code that runs at compile time and writes other Rust code. `ui!` and `#[component]` are procedural macros. |
| Property | An input given to a component, such as a button's text. |
| Pumped loop | An event loop that a test drives one step at a time, instead of handing it control, so window tests can run in `cargo test` (D0026). |
| Reactive state | A value that, when it changes, makes the parts of the UI that use it update. |
| Rect | A rectangle in logical pixels: a point and a size (`Rect`, M30). |
| Render pass | One step of GPU drawing into a frame. |
| Rescue | Code an application registers with `on_panic`, which runs after a panic and before the program ends, to save what it can: a document's recovery copy, or settings still waiting to be written (`Rescue`, M29). |
| Root | An application's component tree with no window of its own, whose `Window`s are the application's windows (`run_windows`, M19). |
| Saved picture | A PNG kept beside a package's tests, which a picture test compares what is painted with (M20). |
| Saved windows | Each window's place, size and state, kept as text under its name between runs, and fitted onto the monitors there are when it opens again (`SavedWindows`, M19). |
| Session | One window's component tree, layout, focus and input state, with no window (`dovetail-session`, D0027). Tests run one directly. |
| Settings | The user's choices, such as a theme or a shortcut, kept between runs as named values in a text file in the settings folder (`Settings`, M34, D0041). Not the system's settings, such as less motion, which the application reads but does not keep (`SystemSettings`, M18). |
| Shaping | Turning text into the right glyphs and positions. Needed for scripts such as Arabic. |
| Size | A width and height in logical pixels (`Size`, M30). Not the layout rule, which is a length. |
| Surface | The area of a window that the GPU draws into. |
| Tab stack | Docked panels shown one at a time, with a tab for each (`TabStack`, M10). |
| Test clock | A clock that stands still until a test moves it forward, so timers such as a tooltip's wait are tested without waiting (`TestClock`, D0027). |
| Text scale | The system's text size, as a multiple of the usual: 1.5 makes text half as large again. The outermost theme multiplies its text styles by it (`text_scale()`, M18). |
| Transition | How long a value takes to reach a new target, and its curve: linear, ease in, ease out or ease in-out (M18). |
| Validation app | The small PCB-like document editor built to prove that the framework works. |
| wgpu | A Rust library for drawing with the GPU on all three operating systems. |
| Window (component) | A component that opens a top-level window while it is shown, and closes it when it goes (M19). |
| winit | A Rust library for creating windows and receiving input on all three operating systems. |
| Work area | The part of a monitor windows should use: the monitor without the taskbar, the menu bar or the Dock (M19). |
| Workspace | A set of crates in one repository that are built together by Cargo. |
