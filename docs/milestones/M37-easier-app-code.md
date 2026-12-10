# M37 — Easier app code

| Field | Value |
|---|---|
| ID | M37 |
| Status | Done |
| Depends on | M03, M04, M15, M20, M34 |
| Last updated | 2026-12-10 |

## Summary

Someone who built a small app with Dovetail found the controls easy, but spent about half of their layout code on raw `Element` and `Style`, and fought callbacks and settings. This milestone makes common app code shorter: callbacks that pass on as easily as signals, rows and columns with the props layouts need, a few small layout components, and settings that work like signals.

## Scope

- **In:** a `Callback<T>` property takes an existing `Callback<T>` as well as a closure, and the error for a wrong value names no hidden builder type.
- **In:** a `Callback` as cheap to copy as a `Signal`, if D0046's owners allow it.
- **In:** `Row` and `Column` props for alignment, padding, grow and scrolling.
- **In:** `Spacer`, `Panel` and a labelled `Field` in `dovetail-controls`.
- **In:** a way to fill the space a row or column leaves, without the trap of `Length::Fill` taking the parent's whole inside.
- **In:** controls that take a `Signal<T>` also take a `Setting<T>`, through one trait for values that can be read and set.
- **In:** `Settings` usable in tests outside a component.
- **In:** guide chapters 3 and 4 and the `dovetail new` template use the new props in place of raw `Element` where they can.
- **In:** a heading text style, or a `Heading` control, so headings need not set a size by hand.
- **In:** `dovetail new` can make a project in an existing empty folder, and its project builds with no warnings: `dovetail-testing` is used or only a dev-dependency, and a `rustfmt.toml` keeps the style of the guide's code, which is rustfmt's own.
- **In:** the template's `AGENTS.md` and the guide say where an app keeps data that is not a document or a setting, and how to start with plain strings and move them to `messages/` later.
- **Out:** fixing the guide's Details panel overflow now (bug #44).
- **Out:** one folder for an app's settings and log (bug #43), and `dovetail new --help` (bug #47).
- **Out:** colour emoji (M06 follow-up).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A component can pass a `Callback<T>` it was given to a child's `Callback<T>` property, and a test shows it. | Met | `dovetail-controls/tests/callbacks_passed_on.rs`; `wrong_callback` compile-fail test |
| 2 | Guide chapter 4's layout needs no raw `Element` for rows, columns, panels or spacing. | Met | `examples/guide/src/bin/chapter-04.rs` has no `Element`; its self-test |
| 3 | A panel that fills what is left beside a fixed panel stays inside its row, and a layout test shows it. | Met | `dovetail-layout/tests/layout.rs` (`a_filling_panel_beside_a_fixed_one_stays_inside_its_row`) |
| 4 | A `CheckBox`, `Toggle`, `Select` and `TextField` each take a `Setting<T>` as their value, and a test shows the setting kept. | Met | `dovetail-controls/tests/bind.rs` |
| 5 | A test can make `Settings` and read and set a value without building a component. | Met | `dovetail-core/tests/settings_outside_a_build.rs` |

## Decisions

### D0047 — A `Callback` stays one shared pointer, and `ui!` passes one on as it is (Accepted, 2026-12-10)

- **Decision:** `Callback<T>` is not made `Copy`. It stays an `Rc` around its owned handler (D0046), and a clone is cheap.
- **Decision:** a `Callback<T>` property's setter takes `impl IntoCallback<T>`: a `Callback<T>` the component was given, or a function or closure that takes a `T`. In `ui!`, a value written as a closure (`|..| ..` or `move |..| ..`) goes instead to a hidden setter, `__closure_<name>`, that takes `impl Fn(T)`, so its argument types are still inferred. Every property has the hidden setter; for others it is the same as their own.
- **Why:** components passed a callback on by wrapping it in a new closure (`on_click: move |_| on_done.call(())`), which also made a new handler on every build, so the child was built again each time.
- **Why not `Copy`:** a `Copy` callback needs a slot in the state arena, as a signal has. Callbacks are made outside builds (in event handlers, tests and platform code), where no component would free the slot, and every build makes new ones, so slots would pile up until the component goes. A call after the owner had gone would need to do nothing, which D0046 rejected.
- **Consequences:** `on_done: on_done` passes a callback on, and it stays the same handler, so the child is not built again for it. A callback used twice is cloned.
- **Consequences:** a wrong value gives "`X` cannot be given to a property that takes a `Callback<T>`", from `#[diagnostic::on_unimplemented]` on `IntoCallback`. Below it, rustc's own note still names the builder's setter that has the bound; no attribute removes it.
- **Consequences:** a closure inside a block or parentheses is not "written as a closure", so it goes to the property's own setter and its argument types must be written.
- **Rejected:** only the setter that takes `impl IntoCallback<T>`: Rust infers a closure's argument types only from an `Fn` bound, so `move |_| ..` would stop compiling everywhere.
- **Rejected:** sending every value that is not a closure to the hidden setter: errors for ordinary properties would then name it too.
- **Rejected:** a `Copy` callback in the state arena: see above.

### D0048 — In a row or column, `Length::Fill` takes what the other children leave (Accepted, 2026-12-09)

- **Decision:** a child of a row whose width is `Length::Fill`, or of a column whose height is, gets a share of the space the other children leave, as `grow: 1.0` does. A child that sets its own `grow` keeps it. Across the row or column, `Fill` still takes the whole inside.
- **Why:** `Fill` took the parent's whole inside even beside other children, so a panel that filled what was left beside a fixed panel ran past the end of its row. The guide's chapters 3 and 4 do this ([#44](https://github.com/obsidianreachltd/dovetail-ui/issues/44)), and an application author fell into the same trap.
- **Consequences:** a `Fill` child alone in its row is the same size as before. Two `Fill` children share what is left equally. Nothing that worked before changes, because a `Fill` child beside others always overflowed.
- **Rejected:** a new `Length::Rest`: two ways to say nearly the same thing, and the trap stays.
- **Rejected:** only exposing `grow` on `Row` and `Column`: the trap stays for anyone who reaches for `Fill`.

### D0049 — `Signal` and `Setting` share a trait, and value controls take either through `bind` (Accepted, 2026-12-10)

- **Decision:** a trait `Bind<T>` in `dovetail-core` has `get` and `set`, and is made for `Signal<T>` and `Setting<T>`. `Binding<T>` holds any of them, made with `From`.
- **Decision:** `CheckBox`, `Toggle`, `TextField` and `Select` take an optional `bind` property. When it is given, the control shows its value and sets it when the user changes it, and `value`/`selected` and `on_change` are not needed. `Select` binds the index chosen, as an `Option<usize>` like its `selected`, so nothing can be chosen.
- **Decision:** for a `Select` over values that are not indexes, such as the guide's `ThemeMode`, `Binding::index_in(binding, values)` makes a `Binding<Option<usize>>` from a `Binding<T>` and the values in the options' order: it reads the place of the current value, and sets the value at the place chosen. `bind: Binding::index_in(mode, MODES_VALUES)` replaces `selected: MODES.iter().position(..)` and `on_change: move |i| mode.set(MODES[i].1)`. A value not in the list shows nothing chosen.
- **Decision:** a `Binding` is equal to another that reads and sets the same signal or setting, through the same values, so a parent that makes one on each build does not build its control again.
- **Why:** an application wrote `value: setting.get(), on_change: move |v| setting.set(v)` for every control.
- **Why `index_in`:** the guide's Settings window, and any app's, offers a choice of an enum's values, which is the case an index alone does not cover.
- **Rejected:** a `Select<T>` over any values: `#[component]` cannot make generic components, and making it able to is a larger change than this milestone.
- **Rejected:** an `options` list of `(String, T)` pairs: the same problem, since `T` would make `Select` generic.
- **Rejected:** a separate property for each kind (`signal`, `setting`): twice the properties, and a third kind would need a third.

### D0050 — `Settings` made with no component building last as long as the thread (Accepted, 2026-12-10)

- **Decision:** `Settings::new` called while no component builds makes settings that no component owns. They last until the thread ends, and are never freed. Made while a component builds, they belong to it as now.
- **Why:** a test that only reads and sets settings, or code that makes them before `run`, had to build a component first, because `Settings` keeps its values in a signal and a signal must belong to a component.
- **Consequences:** each `Settings::new` outside a build keeps one small slot until the thread ends. Settings are made once per application or test, so this does not grow.
- **Consequences:** the rule that state is made while a component builds stays for everything else. `create_signal` still panics outside a build.
- **Rejected:** a helper in `dovetail-testing` that builds a hidden component to own them: it serves tests only, and the settings would go when it does.
- **Rejected:** `Settings` holding an `Rc` instead of a signal: it would no longer be `Copy`, so every closure that uses it would need a clone.

## Built

- `dovetail-macros`: a `Callback<T>` property's setter takes `impl IntoCallback<T>`, and every property has a hidden `__closure_<name>` setter that `ui!` uses for a closure written in place (D0047). `Window`'s hand-written properties do the same.
- `dovetail-core/src/__private.rs`: `IntoCallback`, made for `Callback<T>` and for any `Fn(T)`, with a plain message when a value is neither.
- `crates/dovetail-controls/tests/callbacks_passed_on.rs`: a callback passed on is called, the child is not built again for it, and a closure kept in a variable is taken. `crates/dovetail-macros/tests/fail/wrong_callback.rs`: the errors for a callback of the wrong type and a closure with the wrong argument.
- The guide's chapters 2 and 7 to 10, `dovetail-documents` and `NumberField` pass callbacks on as they are, in place of a wrapping closure.
- `dovetail-layout`: along a row or column, a `Length::Fill` child with no `grow` of its own takes a share of 1 of what the others leave (D0048); where the line has no end it fits its content as before. `Length::Fill`, `Style::grow` and the guide's chapter 3 say so. Layout tests: a filling panel beside a fixed one, two filling children sharing, one alone, and a filling child with its own `grow`.
- `dovetail-controls/src/layout.rs`: `Row` and `Column` take `padding` (a number or `Edges`), `align`, `justify`, `width`, `height`, `grow` and `scroll`; `Spacer` takes what is left, or a fixed `size`; `Panel` groups children under an optional `title` with the theme's background, corners and spacing; `Field` puts a small label above a control; `Heading` shows the theme's title text with the heading role. `Edges` comes from a number. Tests: `dovetail-controls/tests/layout_components.rs`.
- The prelude brings in `Panel`, `Heading`, `Spacer` and `Field`. Guide chapters 3 to 6 make their panels, body rows and top bars with them; chapter 4 has no raw `Element`. Chapter 3 teaches the components first and `Element` for what they do not cover: a row that is pressed, and a list with a role.
- `dovetail-core/src/bind.rs`: the `Bind` trait, made for `Signal` and `Setting`, and `Binding`, which holds either, or nothing by default, and is equal to another that reads and sets the same value (D0049). `Binding::index_in` binds a value through its place in a list.
- `CheckBox`, `Toggle` and `TextField` take `bind`; `Select` takes `bind` of an `Option<usize>`, as its `selected` is. `value` is no longer required. A bound control still calls `on_change`. The guide's chapters 7 to 10 bind the theme's `Select` to the setting, and chapter 7 says how. Tests: `dovetail-controls/tests/bind.rs`.
- `Settings::new` made while no component builds belongs to no component and lasts until the thread ends (D0050); other state still needs a build. Tests: `dovetail-core/tests/settings_outside_a_build.rs`.

- `dovetail new .` makes the project in the current folder, named after it, when the folder is empty or holds only `.git`. A new project has a `rustfmt.toml` with the guide's settings, and a test keeps the two the same. Its `AGENTS.md` and guide chapters 1 and 7 say where data that is neither a document nor a setting is kept, and how to move plain strings into `messages/`. The slow new-project test makes a project with `new .`, and checks that it builds with no warnings and passes `cargo fmt --check` and clippy.

## Left to do

Nothing.

## Notes

- `Callback<T>` is an `Rc` around an owned handler (`crates/dovetail-core/src/view.rs`), so it is `Clone` but not `Copy`. The `#[component]` setter for a `Callback<T>` property takes `impl Fn(T)` (`crates/dovetail-macros/src/component.rs`), which is why an existing `Callback` is refused.
- `Style::grow` already shares out the space a row or column leaves. Chapter 3 of the guide uses it, but `Row` and `Column` do not expose it.
- `Settings::new` panics with no component building, as all state does (`crates/dovetail-core/src/kept.rs`).

## Follow-up

- None yet.
