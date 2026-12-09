# M03 — Declarative macro

| Field | Value |
|---|---|
| ID | M03 |
| Status | Done |
| Depends on | M02 |
| Last updated | 2026-12-09 |

## Summary

Adds `#[component]` and `ui!` in `dovetail-macros`, which turn declarations into typed calls to the [M02](M02-component-and-state-core.md) core at compile time. This is how developers write UIs, and good error messages decide whether the framework is pleasant to use.

## Scope

- **In:** `#[component]` and `ui!` ([syntax](../architecture/syntax.md)).
- **In:** properties, events, children, conditional content and keyed lists.
- **In:** components from other crates, brought in with ordinary `use`.
- **In:** error messages that point at the user's declaration, locked by compile-fail tests.
- **Out:** live reloading of declarations (after the first release).
- **Out:** layout and painting ([M04](M04-layout-and-painting.md)).

## Done when

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | The Counter example in the syntax document, or its agreed version, compiles. | Met | `counter_example_compiles_and_counts` (only change: `-> View`, not `-> impl View`) |
| 2 | The generated code uses only the plain-Rust API from M02, with nothing parsed at run time. | Met | `expansion_equals_hand_written_code` |
| 3 | A component from another crate can be used after an ordinary `use`. | Met | `use dovetail_controls::Button;` in `ui_macro.rs` |
| 4 | Unknown properties, wrong types and missing required properties give errors that point at the declaration, and compile-fail tests lock them. | Met | `tests/fail/unknown_property`, `wrong_type`, `missing_property` and 5 more |
| 5 | Conditional content and keyed lists can be written inside `ui!`. | Met | `conditional_content_and_keyed_lists`, `keyed_for_keeps_instances_when_reordered` |

## Decisions

### D0011 — Dependencies for the macros (Accepted, 2026-11-20)

- **Decision:** `dovetail-macros` uses `syn` 3 (parse Rust), `quote` 1 (write tokens), `proc-macro2` 1 (tokens and spans), and `trybuild` 1 as a dev-dependency (compile-fail tests). All MIT OR Apache-2.0.
- **Decision:** these run only at compile time; none is linked into an application.
- **Why:** `ui!` holds full Rust expressions (closures, generics, blocks), and errors must keep the user's spans.
- **Consequences:** builds of crates using the macros take a little longer, to build `syn` once.
- **Consequences:** `trybuild` 1.0.125 needs Rust 1.88 (the workspace minimum is now 1.89).
- **Decision (settled in the plan):** `#[component]` reaches state through a free `use_state`, as in the syntax example.
- **Decision (settled in the plan):** optional properties use a generated builder, not `..Default::default()`. A missing required property is caught by a trait bound named after it.
- **Decision (settled in the plan):** a property takes its exact type, so a literal such as `3` gets the property's type. `#[prop(into)]` opts in to `Into`.
- **Rejected:** parsing tokens by hand with `proc_macro`: expressions and spans are hard to get right.
- **Rejected:** syn 2: still the fallback if syn 3 lacks something.
- **Rejected:** a struct literal through a qualified path (`<Button as Component>::Props { .. }`): not stable Rust (E0658, issue #86935).
- **Rejected:** an `impl Into<T>` setter by default: it cannot infer an integer literal.

## Built

- `crates/dovetail-macros/src/component.rs`: `#[component]`; makes the component type, a `<Name>Props` struct (`Clone`, `PartialEq`) and a hidden builder whose type parameters track required properties.
- `crates/dovetail-macros/src/ui.rs`: `ui!`; components, text, expressions, `if`/`else` and keyed `for`, keeping every user span.
- `crates/dovetail-macros/src/messages.rs`: the macros' own error messages.
- `crates/dovetail-core/src/tree.rs`: free `use_state`, with a hook frame for the current build.
- `crates/dovetail-core/src/__private.rs`: hidden support for generated code.
- `crates/dovetail-ui`: re-exports the core API at its root and the macros in `dovetail::prelude`. Generated code refers to `::dovetail`.
- `crates/dovetail-ui/tests/ui_macro.rs`: pass tests (Counter, expansion, optional properties, conditionals, keyed lists).
- `crates/dovetail-macros/tests/compile_fail.rs` and `tests/fail/`: 8 cases with locked `.stderr` (children as property, duplicate property, `for` needs one node, missing property, unknown component, unknown prop option, unknown property, wrong type).
- CI `macro-errors` job: runs `cargo test -p dovetail-macros` on the pinned Rust. The `check` job excludes `dovetail-macros`.

## Left to do

Nothing.

## Notes

- `__build` is an associated function, not a method. As a method, a missing property gave "method exists but its trait bounds were not satisfied" instead of "`Label` needs the property `text`".
- Rust changes error wording between versions. After upgrading `rust-toolchain.toml`, regenerate the `.stderr` snapshots (see [CONTRIBUTING.md](../../CONTRIBUTING.md)).
- Components cannot have generic parameters yet; the macro gives a clear error.
- Two messages could read better: an unknown property names the hidden builder (`__LabelPropsBuilder<...>`), and a missing property's help line shows an internal trait name.

## Follow-up

- Components with generic parameters (later, not yet placed in a milestone).
- A clearer unknown-property message that lists the known properties.
