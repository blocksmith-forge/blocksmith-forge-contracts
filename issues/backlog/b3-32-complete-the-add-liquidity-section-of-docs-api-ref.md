---
id: b3-32
title: "Complete the add_liquidity section of docs/API_REFERENCE.md"
labels: docs, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
`docs/API_REFERENCE.md` begins the `add_liquidity` heading but does not document it.

## Work
1. Document parameters with units, return values, check order, every error and when it occurs, events emitted and one worked numeric example (first deposit and a subsequent deposit) with the arithmetic.

## Acceptance criteria
- Matches rustdoc and the code.
- The worked numbers are verified by hand against a test.
