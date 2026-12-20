---
id: b3-05
title: "Add read-only quote entrypoints for swaps and liquidity"
labels: enhancement, help wanted
wave: 4
---

**Complexity:** Medium · **Estimated effort:** 4 h

## Context
Frontends and scripts must reimplement the pool math off-chain to preview a swap or deposit. `math.rs` already has `quote_swap_output`, `quote_deposit` and `quote_withdrawal`, but none is exposed.

## Work
1. Add `get_amount_out(token_in, amount_in) -> i128`, `quote_add_liquidity(amount_a, amount_b) -> (a_used, b_used, lp)` and `quote_remove_liquidity(lp) -> (a, b)` that read state and call the existing math without auth, events or writes.
2. Return the same errors the real calls return for invalid input.
3. Add tests proving each quote equals what the matching mutating call then does, including the paused and uninitialized cases.
4. Update `docs/API_REFERENCE.md`, the README and `CHANGELOG.md`.

## Acceptance criteria
- Quote and execution agree in randomized tests over at least 100 cases.
- The quotes write nothing and need no authorization.
- Rustdoc with `# Errors` on each.
