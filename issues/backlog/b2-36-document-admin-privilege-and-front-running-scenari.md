---
id: b2-36
title: "Document admin-privilege and front-running scenarios with recommended slippage settings"
labels: docs, security
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 2-3 h

## Context
The threat-model table in `SECURITY.md` covers unauthorized admin actions, but not what an authorized admin or a market participant can do to users:
- raise the fee up to `1_000` bps just before a user's swap executes (the swap reads the fee at execution time, so only `amount_out_min` protects the user);
- sandwich a swap or deposit with trades around it;
- pause swaps and deposits (withdrawals stay available).

## Work
Add these rows to the threat model and a short integrator guide in `docs/API_REFERENCE.md`: how to choose `amount_out_min`, `amount_a_min`, `amount_b_min` and `deadline`, with a worked example using the pool formula.

## Acceptance criteria
- Each scenario names the entrypoint, the protection and its limit.
- Examples are numerically correct and checked against `quote_swap_output`.
