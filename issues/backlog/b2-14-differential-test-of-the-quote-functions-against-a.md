---
id: b2-14
title: "Differential test of the quote functions against an independent big-integer reference"
labels: tests, help wanted
wave: 3
---

**Complexity:** High · **Estimated effort:** 5-7 h

## Context
The quote functions in `math.rs` are checked against hand-calculated values and invariants. An independent implementation would catch mistakes that share the same assumptions as the code. `ARCHITECTURE.md` gives the formulas in closed form.

## Work
1. Add a dev-dependency big-integer crate (check the licence against `deny.toml`) and write a reference implementation of `quote_swap_output`, `quote_withdrawal` and `quote_deposit` in the test code, using arbitrary precision and explicit floor and ceiling division.
2. Compare results over many seeded random inputs, including values near the `i128` limits. When the reference result does not fit in `i128` or an intermediate product would overflow, assert the contract function returns `ArithmeticOverflow`.
3. Keep runtime short enough for CI.

## Acceptance criteria
- Reference and contract results agree on every generated input.
- Any disagreement is reported with a minimal reproducing input.
