---
id: b3-09
title: "Test pool symmetry: swapping token order mirrors results"
labels: tests
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
A pool with reversed token order should behave as a mirror image. This is not asserted, so an asymmetric bug between `token_a` and `token_b` paths could go unnoticed.

## Work
1. Create pool P with reserves `(x, y)` and pool Q with `(y, x)` and tokens swapped.
2. Assert identical outputs for mirrored swaps, mirrored deposit amounts and equal LP minted, across several sizes and fee rates.

## Acceptance criteria
- The mirror property holds for 3 reserve pairs and 3 fee rates.
- Failures print both pools' state.
