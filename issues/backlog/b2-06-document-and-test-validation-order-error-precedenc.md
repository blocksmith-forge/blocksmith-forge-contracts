---
id: b2-06
title: "Document and test validation order (error precedence) for each entrypoint"
labels: docs, tests
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 3-4 h

## Context
When a call has several problems, which `ContractError` comes back depends on check order. For example, in `add_liquidity` the order is auth, amount validation, minimum validation, `check_deadline`, the pause check, the reentrancy guard, and only then `read_pool_info` (which returns `NotInitialized`). So an expired deadline on an uninitialized pool returns `DeadlineExpired`. `swap_exact_tokens_for_tokens` and `remove_liquidity` have their own orders. None of this is documented or pinned by a test, so a refactor could change which error integrators see.

## Work
1. For each state-changing entrypoint, write the check order in `docs/API_REFERENCE.md`.
2. Add table-driven tests that make two or more checks fail at once and assert the error that wins.
3. Cover at least: uninitialized plus expired deadline, paused plus invalid amount, paused plus expired deadline, wrong token plus slippage.

## Acceptance criteria
- The documented order matches the code.
- Each documented precedence rule has a test.
- No production code changes.
