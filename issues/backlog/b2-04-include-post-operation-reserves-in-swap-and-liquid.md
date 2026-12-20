---
id: b2-04
title: "Include post-operation reserves in swap and liquidity events"
labels: enhancement, help wanted
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 3-4 h

## Context
`SwapEvent` carries trader, `token_in`, `amount_in`, `token_out` and `amount_out`. `LiquidityEvent` carries provider, both token amounts, `lp_tokens` and `is_add`. Neither includes the reserves after the operation, so an indexer must replay every event from deployment to know the current price, or call `get_pool_info` separately at a matching ledger.

## Work
Add `reserve_a` and `reserve_b` (the values stored after the operation) to the payloads of `SwapEvent` and `LiquidityEvent`, and populate them in `events.rs` from the updated `PoolInfo`. Emit the event after state is written, as today. In the same change:
1. Update `emit_swap_event` / `emit_liquidity_event` call sites in `lib.rs`.
2. Update every test that decodes these events, and add assertions that the event reserves equal `get_pool_info()` after each operation (add, remove, swap in both directions).
3. Update the event schema in the docs and add a `CHANGELOG.md` entry that flags the payload change as breaking for existing decoders.

## Acceptance criteria
- Events for add, remove and swap carry the post-operation reserves and the tests prove they match `get_pool_info`.
- Docs and `CHANGELOG.md` describe the new payload and the compatibility impact.
- `cargo test --workspace --locked` and the benchmark still pass.
