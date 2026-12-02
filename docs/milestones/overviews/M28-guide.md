# M28 — Guide

| Field | Value |
|---|---|
| ID | M28 |
| Status | In progress |
| Depends on | M05, M11, M15, M20 |
| Plan | [M28 plan](../plans/M28-guide.md) |
| Report | — |

## Summary

Write a guide that takes a developer who is new to Dovetail from `dovetail new` to a working application. Every code sample in it is built and tested in CI.

## Why it matters

- **The framework is the product** ([D0001](../../decisions/D0001-framework-is-the-product.md)). Other developers can only use it if they can learn it.
- **API documentation is not enough:** [R01](R01-first-release.md) documents every published crate. But that explains each item on its own, not how components, state, commands and documents fit together.
- **Hard to find without help:** some of the framework's rules are not obvious from its API, and today they are only in `AGENTS.md` and the milestone plans. Examples:
  - state is made while a component builds;
  - state is kept in signals, not views;
  - edits go through `History`.
- **The guide tests the design:** writing it shows where the framework is hard to explain, while there is still time to change it before the first release.

## What it includes

- **The guide**, in `docs/guide/`, as plain Markdown that reads well on GitHub. Its chapters:
  - **Getting started:** installing, `dovetail new`, `dev` and `build`.
  - **Components and state:** `#[component]`, `ui!`, `use_state`, signals and events.
  - **Layout, text and theming.**
  - **Controls and data views.**
  - **Commands, menus, shortcuts and undo.**
  - **Documents:** saving, reopening, recovery, and files from the system.
  - **Windows:** several windows, dialogs and docking.
  - **A canvas** drawn with Dovetail's wgpu.
  - **Accessibility and localisation.**
  - **Testing** with `dovetail-testing`.
  - **Packaging** with [M27](M27-packaging.md).
- **A worked example:** a small application built up through the chapters. Its code at the end of each chapter is kept as an example with a `--self-test`.
- **Samples that stay correct:** every code sample in the guide is built in CI, and the guide's example runs its self-test there.
- **A starting point that leads to it:** the application that `dovetail new` makes points to the guide in its comments.

## What it leaves out

- API documentation for each crate, which is part of [R01](R01-first-release.md).
- A website for the guide, such as at `dovetailui.dev`. The guide is written so it can be published as one later.
- Translations of the guide.
- Guides on how the framework works inside, which stay in `docs/architecture/`.

## Done when

1. The guide covers every chapter listed above.
2. A developer new to Dovetail can follow the getting-started chapter on each system, from installing to a running application, checked by hand.
3. Every code sample in the guide builds in CI.
4. The worked example's code at the end of each chapter runs its `--self-test` in CI.
5. The application that `dovetail new` makes links to the guide.
