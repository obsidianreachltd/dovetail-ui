# D0038 — Messages fall back to English, the base language of every package

| Field | Value |
|---|---|
| ID | D0038 |
| Status | Accepted |
| Date | 2026-12-03 |

## Context

[D0037](D0037-localisation.md) says a missing message falls back along the locale's chain to "the application's base language", and that `tr!` checks keys against "the base language's file". It does not say how a package names its base language. [M22](../milestones/overviews/M22-localisation.md)'s step 4 had to choose when it built `Messages` and `tr!`.

This record settles that one point. The rest of D0037 still holds.

## Decision

Every package's base language is English. Its file is `messages/en.ftl`, which must be there.

- A missing message falls back along the locale's chain, then to English. A message English lacks is written as its key.
- `tr!` checks the key and its placeholders against `en.ftl`.
- `Messages::check()` reports messages and placeholders that English lacks.

## Consequences

- One rule for Dovetail's own packages and for applications. Their messages are read the same way, and an application can override Dovetail's English with no setting.
- `messages!()` needs no argument, and the macros need not read a setting from `Cargo.toml`.
- An application written first in another language must keep that language's text in `en.ftl`, or write English as well. If an application asks for this, a later decision can add a way to name the base language.

## Alternatives considered

- **A base language set by each package,** for example in `[package.metadata]` or as an argument to `messages!()`. It suits applications not written in English, but every macro would have to find and read the setting, and no application needs it yet.
- **No base language,** falling back only along the locale's chain. A locale with no file of its own would show keys, not text.
