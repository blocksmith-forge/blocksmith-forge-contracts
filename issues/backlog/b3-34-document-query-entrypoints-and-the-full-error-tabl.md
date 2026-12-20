---
id: b3-34
title: "Document query entrypoints and the full error table in docs/API_REFERENCE.md"
labels: docs
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
Getters and the 22 `ContractError` codes are not documented together, so integrators cannot map a numeric code to its meaning.

## Work
1. Add sections for each getter with its return type and errors.
2. Add an error table with numeric code, name, meaning and the entrypoints that can return it, generated from `errors.rs` and cross-checked by hand.

## Acceptance criteria
- All 22 variants appear with the correct numeric values.
- Each getter has its return type documented.
