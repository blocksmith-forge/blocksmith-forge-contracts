---
id: b3-25
title: "Clean up the CHANGELOG unreleased section and first-release heading"
labels: docs, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 1 h

## Context
`CHANGELOG.md` has `[0.1.0] - TODO (release date)` and an `[Unreleased]` entry that mentions issue drafts, which is not a product change.

## Work
1. Move genuine changes into the right section, remove tooling-only entries about issue drafts, and use the Keep a Changelog structure (Added, Changed, Fixed).
2. Leave the release date for release-please to fill.

## Acceptance criteria
- The file follows Keep a Changelog headings.
- No placeholders other than the managed version heading remain.
