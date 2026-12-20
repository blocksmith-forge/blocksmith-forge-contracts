---
id: b2-07
title: "Measure integer_sqrt CPU cost and tighten its search bounds if it pays off"
labels: enhancement, help wanted
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 3-4 h

## Context
`integer_sqrt` in `math.rs` is a binary search from `1` to `value` with an `i128` division in each iteration, so it can take about 127 iterations for large values. It runs on the first deposit only, so the benefit may be small. That should be measured, not assumed.

## Work
1. Add a benchmark in `tests/benchmark.rs` that records CPU instructions for `add_liquidity` on first deposit with small, medium and very large amounts.
2. Try a tighter starting bound (for example from the bit length of `value`) or Newton's method, keeping the result exactly `floor(sqrt(value))`.
3. Verify equality against the current implementation over many inputs, including `i128::MAX` and perfect squares.
4. Report before and after numbers.

## Acceptance criteria
- Either a change that keeps results identical and shows a measurable gain, or a short note in the PR explaining why the current code stays.
- Existing `integer_sqrt` tests pass unchanged.
