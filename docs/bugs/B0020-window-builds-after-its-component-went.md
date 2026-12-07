# B0020 — A window's content builds after its `Window` component went, and loses its context

| Field | Value |
|---|---|
| ID | B0020 |
| Status | Fixed |
| Severity | Medium |
| Milestone | M33 |
| Found on | 2026-12-07 |
| Platform | All |

## Summary

When a `Window` component is removed, its window stays open until the event loop serves the close. If the window's content is built again in that moment, its components cannot read the values provided around the `Window` component, and `use_context` returns `None`.

## Steps to reproduce

1. Run the guide's chapter 7 self-test on Linux CI: `cargo run -p example-guide --bin chapter-07 -- --self-test`.
2. It opens Settings, chooses the dark theme, and presses Done while the colours are still fading.

## Expected

The settings window closes, and the test goes on.

## Actual

It fails now and then, on Linux CI only so far:

```text
thread 'main' panicked at examples/guide/src/bin/chapter-07.rs:676:43:
App provides the theme choice
```

## Notes

Done sets `settings_open` to false. The main window's tree builds `Planner` again, which removes the settings `Window` component and its context. The close is only queued. While the theme fades, `Settings` reads the theme, so it is marked on each frame. If the settings window draws again before the close is served, `Settings` builds with no `ThemeChoice` above it. It depends on the order of the two windows' redraws, so it passed on Windows, macOS and earlier Linux runs.

## Fix

Fixed on 2026-12-07 in `dovetail-core`: `Tree::update` builds nothing, and `Tree::needs_update` is false, once the component a tree was mounted within has been removed. The window closes as before. Test `a_tree_whose_outer_component_went_builds_nothing` in `crates/dovetail-theme/tests/theme.rs`. CI then passed on Windows, Linux and macOS, with every chapter's self-test.
