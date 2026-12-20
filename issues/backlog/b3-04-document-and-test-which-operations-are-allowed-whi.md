---
id: b3-04
title: "Document and test which operations are allowed while the pool is paused"
labels: docs, tests
wave: 4
---

**Complexity:** Medium · **Estimated effort:** 3 h

## Context
`add_liquidity` and `swap` return `Paused` when the pool is paused. `remove_liquidity` has no pause check and `set_fee_rate` does not check pause either, but this is nowhere stated and no test pins it. A later change could silently lock withdrawals or allow fee changes.

## Work
1. Write one test per entrypoint that pauses the pool and asserts the exact outcome: `add_liquidity` and `swap` fail with `Paused`; `remove_liquidity`, `set_fee_rate`, `propose_admin`, `accept_admin` and all getters succeed.
2. State the policy and its reason (users can always exit) in `SECURITY.md` and `docs/API_REFERENCE.md`.

## Acceptance criteria
- All eight outcomes are asserted.
- Docs state the policy in one table.
- No production code changes.
