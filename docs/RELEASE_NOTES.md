<!--
SPDX-FileCopyrightText: 2026 fxrdhan
SPDX-License-Identifier: EUPL-1.2
-->
# Release Notes & Changelog Guide

`CHANGELOG.md` is the single source of truth for GitHub Releases. When a `v*` tag is pushed, `.github/workflows/release.yml` extracts the matching `## [X.Y.Z]` section from `CHANGELOG.md` and appends the **Install / Upgrade** snippet, the **Full Changelog** compare link, and the collapsible **SHA-256 Checksums** automatically.

Keep `CHANGELOG.md` focused on what changed for users, and let the release workflow handle the release boilerplate.

## Template

Copy this skeleton when starting a new `## [Unreleased]` section or promoting it to a versioned release. Omit any heading that has no entries.

````markdown
## [X.Y.Z] - YYYY-MM-DD

One-sentence overview of the main user-facing themes in this release.

### Highlights

#### Short title for a flagship change

Two or three sentences explaining why this matters and how to use it, optionally with a short command example:

```sh
lez --example-flag
```

### Breaking Changes

- Plain active-voice description of what broke and how to migrate or opt out ([#123](https://github.com/fxrdhan/lez/pull/123)).

### Behaviour Changes

- Plain active-voice description of a noticeable behaviour change and any fallback or flag to restore prior behaviour ([#124](https://github.com/fxrdhan/lez/pull/124)).

### New Features

- Added `--flag` to do X ([eza#1234](https://github.com/eza-community/eza/issues/1234), [#125](https://github.com/fxrdhan/lez/pull/125)).

### Performance

- Reduced/skipped X so Y is faster, with measured numbers when available ([#126](https://github.com/fxrdhan/lez/pull/126)).

### Bug Fixes

- Fixed X when Y, instead of Z ([#127](https://github.com/fxrdhan/lez/pull/127)).

### Documentation

- Documented X in `man/lez.1.md` and `README.md` ([#128](https://github.com/fxrdhan/lez/pull/128)).

### Maintenance

- Summarized internal refactors, test/CI improvements, and routine dependency updates in 1–3 brief bullets ([#129](https://github.com/fxrdhan/lez/pull/129)).
````

## Writing rules

1. **User impact first.** Lead with what changes for someone upgrading `lez`, then mention internal crates or implementation details only when they explain a user-visible difference.
2. **Plain active-voice bullets—no `**Label**:` prefixes.** Start each bullet directly with a verb (`Added`, `Fixed`, `Show`, `Skipped`, `Removed`) or the affected flag/feature. Reserve `####` sub-headings under `### Highlights` for major items that genuinely need a short paragraph or command snippet.
3. **One change per bullet, 1–2 sentences.** Split unrelated fixes instead of writing a multi-topic paragraph under one bullet.
4. **Order by user relevance.** Keep breaking/behaviour changes, new features (including newly supported platforms and release binaries), performance wins, and bug fixes ahead of documentation and internal maintenance.
5. **Keep maintenance compact.** Group routine dependency bumps, lockfile refreshes, and GitHub Actions updates into a single summary bullet rather than listing each bump separately.
6. **Use explicit Markdown links for issues and PRs.** This repository is a fork of `eza-community/eza`, so bare `#123` references can resolve against the fork parent on GitHub. Link PRs as `[#123](https://github.com/fxrdhan/lez/pull/123)` and upstream items as `[eza#1234](https://github.com/eza-community/eza/issues/1234)`.
7. **Do not duplicate workflow-generated sections.** Leave `Install / Upgrade`, `Full Changelog` compare links, and `SHA-256 Checksums` out of `CHANGELOG.md`; `.github/workflows/release.yml` adds them automatically.

## Cutting a release

1. Review `## [Unreleased]` in `CHANGELOG.md` against `git log v<prev>..dev --oneline` to confirm nothing user-facing is missing.
2. Rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD` (matching `version` in `Cargo.toml`) and add a fresh `## [Unreleased]` heading above it for the next cycle.
3. Keep `## [X.Y.Z]` directly above the previous released `## [prev]` section—the release workflow derives the `Full Changelog` compare tag from the next `## [...]` heading below `## [X.Y.Z]`.
4. Run a manual `Release` workflow dry run (`workflow_dispatch`) on the release branch before tagging `main`, and inspect the `Release notes` job log to verify the extracted section and previous version.
