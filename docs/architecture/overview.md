# Architecture overview

This page describes the shape of the framework. See [crates](crates.md) for each package and the dependencies between them.

## Layers

From the bottom up:

1. **Core**: components, identity, events, reactive state, and the hosts a platform installs (`dovetail-core`).
2. **Text and layout**: our own fonts, shaping, sizes and positions (`dovetail-text`, `dovetail-layout`).
3. **Session**: one window's tree, layout, focus and input, with no window (`dovetail-session`).
4. **Rendering**: painting through wgpu (`dovetail-render`).
5. **Platform**: windows, the event loop, input and accessibility, through winit and AccessKit (`dovetail-desktop`).
6. **Declarative syntax**: `#[component]` and `ui!` (`dovetail-macros`). See [syntax](syntax.md).
7. **Capabilities**: theme, locale, controls, commands, data views, docking, documents, rich text, images, printing and packaging.
8. **Facade**: `dovetail-ui`, used in code as `dovetail`, which re-exports the rest ([D0006](../milestones/M00-workspace-foundation.md)).

## Component and state model

Components persist between updates, and each one has an explicit identity.

- **Properties** are a component's inputs.
- **Events** report what the user did.
- **Reactive state** causes updates when it changes. Its handles are `Copy`, so they move into closures freely ([D0010](../milestones/M02-component-and-state-core.md)).
- **Local state** belongs to one component instance, and is made while it builds, with `use_state`.
- **Stable keys** keep identity when items in a list are added, removed or reordered.
- **Removing** a component cleans up its subscriptions and resources, and ends its timers and tasks.

Document state lives outside widget state. Undoable edits go through `History` ([M08](../milestones/M08-commands-and-undo.md), [M11](../milestones/M11-documents.md)).

### Owners

Every callback, timer and task has an owner: the component that was building, or whose callback was running, when it was made ([D0046](../milestones/M36-callbacks-end-with-component.md)).

- **Callbacks and handlers** (`Callback`, and the key, pointer and drop handlers) keep their owner, and run as it. So a timer or task started from a click belongs to the component the click went to.
- **Commands** run as the component that defined them, so a command run from a menu that then closes is not ended with the menu.
- **Removing a component** ends every timer and task it owns. Their callbacks are dropped without being called, and a task's work is told to stop. A callback may therefore change its owner's state with `update`.
- **Work that must go on** after its component, such as writing the settings or decoding a shared image, starts with `with_owner(None, ..)`, or with the owner of the object it serves, as `Document` and `Printing` do.
- **A late change** to state that has gone, through `update` or `set`, logs a warning that names the line and is dropped. `try_update` says whether the state was there. Reading state that has gone panics.

`owner()` gives the owner now, and `with_owner(owner, ..)` runs code as another.

## Rendering and platform

- winit provides windows and the event loop, and wgpu GPU rendering ([M01](../milestones/M01-window-and-gpu.md)).
- Layout, text and 2D painting are our own code ([D0002](../milestones/M00-workspace-foundation.md)).
- Frames are drawn only when something changes or animates ([D0008](../milestones/M01-window-and-gpu.md)).
- All windows share one GPU device. After a device loss, the device and every surface are replaced ([D0009](../milestones/M01-window-and-gpu.md)).
- Each window paints into a texture kept between frames ([D0025](../milestones/M04-layout-and-painting.md)).
- Accessibility goes through AccessKit ([D0003](../milestones/M07-accessibility.md)). Dovetail builds the accessibility tree from its elements.
- Top-level windows are `Window` components ([D0029](../milestones/M19-window-management.md)). A `Window` opens while it is shown and closes when it goes. An application run with `run_windows` has a root tree with no window of its own, so it can run with no windows open, as macOS applications do. `SavedWindows` keeps windows' places and states between runs, fitted onto the monitors there are.
- Applications draw their own GPU content in a canvas, with `dovetail::render::wgpu`. A canvas takes part in layout, clipping, focus and input like any other element ([M09](../milestones/M09-custom-gpu-canvas.md)).

## Development loop

The `dovetail` command rebuilds and restarts an application when its source changes ([M05](../milestones/M05-cli-and-rebuild-loop.md)). Live updates without a restart are left until after the first release. A design for them must deal with keeping state across reloads, invalid edits, and the differences between development and release builds.

## Repository

The project is one repository, organised as a Cargo workspace ([D0004](../milestones/M00-workspace-foundation.md)). The layout is in [AGENTS.md](../../AGENTS.md#repository-layout).

- Each crate can be used and published on its own.
- All crates share one version and are released together while the API is still changing.
- Dependencies are managed at workspace level.
- CI runs on Windows, Linux and macOS.
- The order in which crates are published, and the compatibility policy, are written down before the first release ([R01](../milestones/R01-first-release.md)).

## Testing and performance

- **Unit tests** in every crate.
- **Macro tests:** compile-fail tests pin the wording of error messages ([M03](../milestones/M03-declarative-macro.md)).
- **Layout and painting tests** compare the layout tree, and rendered pictures where useful.
- **User interface tests:** `dovetail-testing` runs components with no window, finds elements by role and label, sends input through the window, and moves a test clock. It also compares pictures and drives real windows. See [testing](testing.md).
- **Self-tests:** every example has a `--self-test` that drives its own window.
- **Other languages:** `TestUi` runs in English unless a test chooses a locale. Each package that shows words has a test in German or Arabic, and mirroring is tested in Arabic. See [localisation](localisation.md#testing).
- **Platform checks:** each milestone plan has a short checklist by hand for IME, accessibility and DPI on each system.
- **Performance:** fixed test scenes, such as 1,000 elements and 10,000 canvas shapes. Completion reports record frame and update times.

## Open risks

| Risk | Why it is hard | Where it is handled |
|---|---|---|
| Text input and IME | Each system works differently. IME is checked by hand on Linux and macOS, but not yet on Windows. | [M06](../milestones/M06-text-and-input.md) |
| Accessibility | The tree must stay in step with focus. Narrator on Windows is not yet checked. | [M07](../milestones/M07-accessibility.md) |
| Live UI updates | Hard to combine with compiled macro syntax. | After the first release |
