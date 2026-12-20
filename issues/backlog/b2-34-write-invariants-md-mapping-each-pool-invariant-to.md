---
id: b2-34
title: "Write INVARIANTS.md mapping each pool invariant to the test that checks it"
labels: docs, tests, help wanted
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 3-4 h

## Context
The threat-model table in `SECURITY.md` lists mitigations and tests, but the core accounting invariants are not written down in one place. Examples already asserted by `tests/integration.rs`: token balances equal reserves, `lp_token_supply` equals the sum of positions plus `MINIMUM_LIQUIDITY`, `k` does not decrease on swaps, and tokens are conserved across all actors.

## Work
Create `INVARIANTS.md` listing each invariant, why it matters, and the test that enforces it. Include ones that need checking: supply never below `MINIMUM_LIQUIDITY` after initialization, reserves stay positive after the first deposit, fee rate never above `MAX_FEE_BPS`. For any invariant without a test, add that test in the same PR. Link the file from `SECURITY.md` and the README.

## Acceptance criteria
- Every listed test name exists.
- No invariant is listed without a test.
