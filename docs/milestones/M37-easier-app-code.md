# M37 — Easier app code

| Field | Value |
|---|---|
| ID | M37 |
| Status | Not started |
| Depends on | M03, M04, M15, M20, M34 |
| Last updated | 2026-12-09 |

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
- **In:** `dovetail new` can make a project in an existing empty folder, and its project builds with no warnings: `dovetail-testing` is used or only a dev-dependency, and a `rustfmt.toml` matches the framework's style.
- **In:** the template's `AGENTS.md` and the guide say where an app keeps data that is not a document or a setting, and how to start with plain strings and move them to `messages/` later.
- **Out:** fixing the guide's Details panel overflow now (bug #44).
- **Out:** one folder for an app's settings and log (bug #43), and `dovetail new --help` (bug #47).
- **Out:** colour emoji (M06 follow-up).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A component can pass a `Callback<T>` it was given to a child's `Callback<T>` property, and a test shows it. | Not met | — |
| 2 | Guide chapter 4's layout needs no raw `Element` for rows, columns, panels or spacing. | Not met | — |
| 3 | A panel that fills what is left beside a fixed panel stays inside its row, and a layout test shows it. | Not met | — |
| 4 | A `CheckBox`, `Toggle`, `Select` and `TextField` each take a `Setting<T>` as their value, and a test shows the setting kept. | Not met | — |
| 5 | A test can make `Settings` and read and set a value without building a component. | Not met | — |

## Decisions

None yet. Copying a `Callback`, changing what `Length::Fill` means, and the trait shared by `Signal` and `Setting` each need one before the work starts.

## Built

Nothing yet.

## Left to do

Not planned yet. Write the steps when the milestone starts.

## Notes

- `Callback<T>` is an `Rc` around an owned handler (`crates/dovetail-core/src/view.rs`), so it is `Clone` but not `Copy`. The `#[component]` setter for a `Callback<T>` property takes `impl Fn(T)` (`crates/dovetail-macros/src/component.rs`), which is why an existing `Callback` is refused.
- `Style::grow` already shares out the space a row or column leaves. Chapter 3 of the guide uses it, but `Row` and `Column` do not expose it.
- `Settings::new` panics with no component building, as all state does (`crates/dovetail-core/src/kept.rs`).

## Follow-up

- None yet.
