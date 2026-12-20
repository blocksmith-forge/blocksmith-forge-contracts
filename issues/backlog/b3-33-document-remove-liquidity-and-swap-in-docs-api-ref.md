---
id: b3-33
title: "Document remove_liquidity and swap in docs/API_REFERENCE.md"
labels: docs
wave: 4
---

**Complexity:** Low · **Estimated effort:** 3 h

## Context
The API reference lacks `remove_liquidity` and `swap` sections.

## Work
1. For each entrypoint document parameters and units, returns, check order, errors, events, and a worked example (swap: reserves 1_000_000 / 1_000_000, input 10_000, fee 30 bps gives 9871, verified against a test).

## Acceptance criteria
- All errors reachable from the code are listed.
- The worked examples are asserted by tests that quote the same numbers.
