---
id: b3-08
title: "Assert that add-then-remove liquidity never returns more than was deposited"
labels: tests, security
wave: 4
---

**Complexity:** Medium · **Estimated effort:** 3 h

## Context
Deposits round the matched amount up and withdrawals round down, so a provider should never profit from an immediate round trip. Only the fuzz test touches this indirectly.

## Work
1. Write a test that loops over a grid of reserves, deposit sizes and ratios, adds liquidity and immediately removes all minted LP, and asserts `out_a <= in_a` and `out_b <= in_b`.
2. Include tiny deposits, deposits near the pool ratio limits and a pool with unequal reserves.
3. If any case fails, fix the rounding in `math.rs` in the same PR and record it in `CHANGELOG.md`.

## Acceptance criteria
- At least 200 grid cases run in under 10 seconds.
- A failure message prints the inputs.
