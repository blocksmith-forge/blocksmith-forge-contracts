---
id: b3-12
title: "Add golden-value swap tests with realistic 7-decimal amounts"
labels: tests, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
Most swap tests use round numbers. A table of hand-verified results with realistic 7-decimal amounts catches rounding changes that round-number tests hide.

## Work
1. Compute by hand 8 swaps (both directions, three reserve sizes, fees 0, 30 and 100) and store inputs and expected outputs in a constant table with the arithmetic in comments.
2. Assert each against the contract and against `quote_swap_output`.

## Acceptance criteria
- The table has 8 rows with shown arithmetic.
- Any rounding change fails a named row.
