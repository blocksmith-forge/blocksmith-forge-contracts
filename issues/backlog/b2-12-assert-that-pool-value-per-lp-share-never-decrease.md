---
id: b2-12
title: "Assert that pool value per LP share never decreases in the invariant fuzz test"
labels: tests, help wanted
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 3-4 h

## Context
`test_property_fuzz_invariants_across_random_operations` in `tests/integration.rs` asserts `k_after >= k_before` after successful swaps, plus reserves matching token balances, `sum_lp + 1_000 == lp_token_supply` and token conservation. It does not check that adds and removes never extract value from existing providers. Because deposits round the matched amount up and mint and withdrawal amounts round down, reserve per share should never fall.

## Work
After every successful operation, assert that `reserve_a * reserve_b / lp_token_supply^2` did not decrease, comparing by cross-multiplication in `u128` (reserves in this test are small enough not to overflow; add a comment if you change the amounts). For adds and removes, also assert `reserve_a / lp_token_supply` and `reserve_b / lp_token_supply` did not decrease.

## Acceptance criteria
- The checks run on every step of the existing loop.
- If a violation is found, fix the rounding in `math.rs` in the same PR, keep the regression test, and describe the finding in `CHANGELOG.md`.
