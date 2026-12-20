---
id: b3-10
title: "Test the interplay of pause, fee changes and unpause"
labels: tests
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
Fee changes while paused and the first swap after unpausing are untested together.

## Work
1. Add a test: set fee 30, pause, set fee 100, unpause, swap, and assert the output equals the 100 bps quote and the fee event was emitted with the new rate.
2. Repeat for fee 0 and `MAX_FEE_BPS`.

## Acceptance criteria
- Exact outputs are asserted with the arithmetic in comments.
- Events for pause, fee update and unpause are asserted in order.
