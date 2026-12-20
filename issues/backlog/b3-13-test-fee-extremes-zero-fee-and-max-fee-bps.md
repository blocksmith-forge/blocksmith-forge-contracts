---
id: b3-13
title: "Test fee extremes: zero fee and MAX_FEE_BPS"
labels: tests
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
The swap math is exercised mostly at 30 bps. Boundary fee values 0 and `MAX_FEE_BPS` (1000) are the places where `10_000 - fee` arithmetic is most likely to hide mistakes.

## Work
1. Test swaps at fee 0 (output equals the pure constant-product amount) and at fee 1000 (output equals the amount computed with 90% effective input).
2. Test that `set_fee_rate(1001)` returns `InvalidFeeRate` and leaves the rate unchanged.
3. Assert `k` does not decrease in all cases.

## Acceptance criteria
- Exact outputs are asserted with arithmetic in comments.
- The `1001` rejection is asserted.
