# B0019 — `dovetail update <version> --check` always says this is the latest

| Field | Value |
|---|---|
| ID | B0019 |
| Status | Fixed |
| Severity | Low |
| Milestone | M31 |
| Found on | 2026-12-06 |
| Platform | All |

## Summary

Given a version and `--check`, `dovetail update` does not compare that version with this one. It always prints "This is the latest release".

## Steps to reproduce

1. Install a released `dovetail`, such as 0.1.0.
2. Run `dovetail update 0.2.0 --check`, where 0.2.0 is newer.

## Expected

It says whether 0.2.0 is newer, older or this one, and installs nothing. Or it refuses the two together, if checking a given version is not wanted.

## Actual

```text
This is the latest release, v0.1.0.
```

## Notes

Found while writing the guide's text on `dovetail update` (M33, step 8). In `crates/dovetail-cli/src/update.rs`, `run` only fetches the latest tag when no version is given. With `--check`, `latest` is then `None`, so it compares an empty tag, which `parse_version` reads as `None`, with this version. `None` is never greater, so it prints "This is the latest release". The parser accepts the two together (`main.rs` tests `update 0.2.0 --check`). The guide does not mention using them together.

## Fix

Fixed on 2026-12-06, not committed yet. `run` in `crates/dovetail-cli/src/update.rs` now compares the release asked for, or else the latest, with this one through a new `check_message`. With a version, `--check` says whether it is newer, older or this one, and the command that would install it. The tests `a_check_compares_the_release_asked_for_with_this_one` and `a_check_without_a_version_compares_the_latest` cover it.

