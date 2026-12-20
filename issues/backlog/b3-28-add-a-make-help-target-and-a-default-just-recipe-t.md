---
id: b3-28
title: "Add a make help target and a default just recipe that lists commands"
labels: docs, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 1 h

## Context
`Makefile` and `justfile` have no discoverable list of targets.

## Work
1. Add `make help` that prints each target with a one-line description (use `##` comments).
2. Make `just` with no arguments list recipes.
3. Reference both in the README.

## Acceptance criteria
- `make help` and `just` both list every target.
- New targets without descriptions are flagged in the PR checklist.
