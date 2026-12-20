---
id: b3-17
title: "Remove the release-as override that conflicts with release-please"
labels: ci
wave: 4
---

**Complexity:** Low · **Estimated effort:** 1 h

## Context
`release-please-config.json` sets `"release-as": "0.1.0"` while `.release-please-manifest.json` is already `0.1.0`. This pins every future release PR to 0.1.0 instead of letting conventional commits decide the version.

## Work
1. Remove `release-as` from the config.
2. Set the changelog heading for the first release correctly (`CHANGELOG.md` currently has `[0.1.0] - TODO (release date)`) so release-please can manage the file.
3. Describe in `CONTRIBUTING.md` how versions are chosen from commit types.

## Acceptance criteria
- A dry reading of the config shows no fixed version override.
- `CONTRIBUTING.md` explains feat/fix/breaking bumps.
