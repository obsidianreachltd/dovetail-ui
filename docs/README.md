# Documentation

This folder holds all project documents. To build an application with Dovetail, start with the [guide](guide/README.md). To work on Dovetail itself, start with [goals](vision/goals.md), then the [architecture overview](architecture/overview.md), then the [milestones](milestones/README.md).

## Contents

| Folder or file | What it holds |
|---|---|
| [guide/](guide/README.md) | The guide: building a desktop application with Dovetail, chapter by chapter |
| [vision/goals.md](vision/goals.md) | What we are building, who it is for, and what the first release covers |
| [vision/principles.md](vision/principles.md) | Rules that guide design choices |
| [architecture/overview.md](architecture/overview.md) | The layers, component model, rendering, development loop, repository layout, testing and risks |
| [architecture/crates.md](architecture/crates.md) | The packages and how they depend on each other |
| [architecture/syntax.md](architecture/syntax.md) | The declarative `ui!` syntax and its open questions |
| [architecture/testing.md](architecture/testing.md) | How to test a user interface with `dovetail-testing`: headless, pictures and real windows |
| [architecture/localisation.md](architecture/localisation.md) | Messages, numbers and dates in the user's language, and mirroring for right-to-left languages |
| [milestones/](milestones/README.md) | The completion matrix, and one file per milestone: what it built, what is left, and its decisions (`Dnnnn`) |
| [bugs/](bugs/README.md) | Open bug records |
| [glossary.md](glossary.md) | Plain meanings of terms |

## Document kinds

Every document of one kind follows its template exactly. It has the same headings, in the same order, and a details table at the top.

| Kind | Template | File name |
|---|---|---|
| Milestone | [template](milestones/_template.md) | `M00-short-name.md` |
| Bug | [template](bugs/_template.md) | `B0001-short-name.md` |

Decisions have no file of their own: each is a section of the milestone that made it, with an ID such as `D0041`.

## Writing style

- Write in British English (behaviour, licence, organise).
- Use short sentences and plain words. Use technical terms only when they are needed, and add new ones to the [glossary](glossary.md).
- Put one idea in each list item.
- Write dates as YYYY-MM-DD.
- Use relative links between documents.
- Put code, commands, crate names and file names in `backticks`.
