---
id: b3-38
title: "Audit REVIEW_CHECKLIST.md against the current code"
labels: docs
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
`REVIEW_CHECKLIST.md` was written early and may reference behaviour that has changed.

## Work
1. Check each item against the code and tests, fix or delete items that no longer apply, and add items for events, storage TTLs, pause behaviour and admin transfer.
2. Link each item to the relevant file or test.

## Acceptance criteria
- No item refers to missing code.
- New items cover events, TTLs, pause and admin.
