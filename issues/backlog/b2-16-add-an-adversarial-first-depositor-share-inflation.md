---
id: b2-16
title: "Add an adversarial first-depositor share-inflation scenario test"
labels: tests, security
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 3-4 h

## Context
The threat-model table in `SECURITY.md` maps first-depositor share inflation to `test_add_liquidity_initial_and_subsequent_optimal_matching` and `test_math_unit_edge_cases`. Neither simulates the attack; they check the minimum-liquidity lock in isolation.

## Work
Write a scenario test in which an attacker makes the smallest valid first deposit (geometric mean `1_001`), pushes the price with swaps, then a victim deposits a small amount. Assert that either the victim receives a positive number of shares proportional to their deposit, or the call fails with a typed error (`InsufficientLiquidity` or `InvalidPoolRatio`). Assert the attacker cannot withdraw more than they put in plus fees. Repeat with a direct token transfer to the pool before the victim deposits.

## Acceptance criteria
- Exact outcomes are asserted, with the arithmetic in comments.
- `SECURITY.md` points to the new test.
- If an attack succeeds, fix it in the same PR (for example by tightening the minimum-liquidity or rounding rule), keep the scenario as the regression test and record it in `SECURITY.md`.
