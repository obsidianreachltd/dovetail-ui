# M02 — Component and state core

| Field | Value |
|---|---|
| ID | M02 |
| Status | Done |
| Depends on | M00 |
| Last updated | 2026-12-09 |

## Summary

Builds the component model in `dovetail-core`: identity, typed properties, events, reactive state and clean-up, usable from plain Rust without a macro. The macro, layout, accessibility and commands all build on it, and the reactive handle design shapes the whole public API.

## Scope

- **In:** prototypes of two reactive handle designs, and a decision.
- **In:** components with typed properties, events and children.
- **In:** local state for each component instance.
- **In:** stable keys for lists.
- **In:** update scheduling, marking what must be laid out, painted or made accessible again.
- **In:** removing components and cleaning up their subscriptions.
- **Out:** the `ui!` macro ([M03](M03-declarative-macro.md)).
- **Out:** drawing anything ([M04](M04-layout-and-painting.md)).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | A prototype report compares at least two reactive handle designs, and the choice is recorded as a decision. | Met | D0010 below; `prototypes/reactive-handles` |
| 2 | Components with typed properties and children can be built in plain Rust. | Met | `typed_properties_and_children_in_plain_rust` |
| 3 | A test shows that changing state marks only the affected components for update. | Met | `changing_state_marks_only_the_components_that_read_it`, `a_change_that_gives_the_same_view_invalidates_nothing` |
| 4 | A test shows that keyed children keep their state when a list is reordered. | Met | `keyed_children_keep_their_instance_and_state_when_reordered` |
| 5 | A test shows that removing a component drops its state and subscriptions, with nothing left behind. | Met | `removing_a_component_drops_its_state_and_subscriptions` (`runtime_stats` back to zero) |
| 6 | An event from a child reaches a handler in its parent with a typed value. | Met | `a_typed_event_from_a_child_reaches_its_parent` |

## Decisions

### D0010 — Reactive state uses Copy arena handles (Accepted, 2026-11-20)

- **Decision:** reactive state lives in a runtime on the UI thread. The handle, `Signal<T>`, is a slot number and a generation (8 bytes), and is `Copy` for every `T`.
- **Decision:** state belongs to the component that made it and is dropped when that component is removed.
- **Decision:** reads while a component builds subscribe it; updates mark the subscribers.
- **Decision:** a handle used after its component is removed gives `StateError::Disposed`, or panics with a clear message. It never reads other state, even if the slot is reused.
- **Decision:** the runtime is borrowed only while it changes, never while user code runs. State values sit in their own cells, so code in `map` and `update` may use other signals. Using a signal inside its own update gives `StateError::InUse`.
- **Why:** with `Copy` handles the `ui!` syntax works as written: closures capture with `move` and need no clones, which the macro could not add.
- **Consequences:** reference cycles through state cannot leak, because handles do not own state.
- **Consequences:** a stale handle is a run-time error, not a compile-time one. Errors and tests must make it easy to find.
- **Consequences:** the tree and its state are UI-thread only and not `Send`. Work on other threads sends results back ([M11](M11-documents.md)).
- **Rejected:** shared handles, `Rc<RefCell<T>>`: every captured handle needs a clone, stale handles fail silently, and cycles leak.

## Built

- `crates/dovetail-core` has no dependencies.
- `src/reactive.rs`: `Signal`, `create_signal`, `StateError`, `ComponentId`, `runtime_stats`, `owner`, `with_owner`.
- `src/view.rs`: `Component` (with a `Props` type that must be `PartialEq`), `View`, `View::keyed`, `ViewKey`, `Children` (`Vec<View>`), `Callback<T>` (equal only to the same handler), `ComponentView`.
- `src/tree.rs`: `Tree`, `Tree::update` (builds marked components parents first, returns `Update`), `BuildContext`, `Invalidation`, `use_state` (same `Signal` each build, in call order), `provide_context`, `use_context`.
- `crates/dovetail-core/tests/component_tree.rs`: criteria tests, plus `unkeyed_children_are_matched_by_position`, `use_state_in_a_different_order_panics_clearly`, `duplicate_keys_panic_clearly`, `a_colour_change_needs_paint_only_and_a_size_change_needs_layout`.
- `crates/dovetail-core/examples/measure_tree.rs`: `cargo run --release -p dovetail-core --example measure_tree`.
- `prototypes/reactive-handles`: both prototypes (`arena.rs`, `shared.rs`), their scenario tests and measurements (`cargo run --release -p prototype-reactive-handles`).

## Left to do

Nothing.

## Notes

- Children without a key match by position among children of the same type. A child is built again only if its properties changed.
- `use_state` called in a different order, and duplicate keys, both panic with a clear message.
- The duplicate-key check must stay a set: a quadratic check made a no-change rebuild of 10,000 items take 117 ms instead of 7 ms.
- Tree timings, release build on Windows, 10,000 keyed items: mount 17 ms, reverse 7 ms, rebuild unchanged 7 ms, unmount 9 ms.
- Prototype timings: update with one subscriber 15 ns (arena) against 69 ns (shared); tracked read 21–23 ns against 6 ns; create, build and remove a component about 0.6–0.9 µs. Speed did not decide the design: both are thousands of times inside a 16 ms frame.

## Follow-up

- None.
