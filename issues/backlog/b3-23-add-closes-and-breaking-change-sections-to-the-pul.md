---
id: b3-23
title: "Add Closes and breaking-change sections to the pull request template"
labels: docs, ci, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 1 h

## Context
`.github/PULL_REQUEST_TEMPLATE.md` has no prompt for the linked issue or for breaking changes, which release-please and reviewers both need.

## Work
1. Add a `Closes #` line, a "Breaking change?" checkbox with a note to use `feat!:` or a `BREAKING CHANGE:` footer, and a "Docs and CHANGELOG updated" checkbox.
2. Keep the existing checklist items.

## Acceptance criteria
- The template renders correctly on a new PR.
- Existing items are preserved.
