---
id: b3-03
title: "Write crate-level documentation for amm_pool"
labels: docs, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 1-2 h

## Context
The crate-level doc in `lib.rs` is a single line. A reader landing on the generated rustdoc sees no overview of the pool model, storage layout, fee model or the order of checks in each entrypoint.

## Work
1. Expand the `//!` block: what the pool is, token-pair and LP-share model, fee in basis points, `MINIMUM_LIQUIDITY`, the admin and pause model, and the check order (auth, amounts, deadline, pause, lock, state, quote, slippage, writes, transfers, event).
2. Link to `ARCHITECTURE.md` and `SECURITY.md` by URL.
3. Include one runnable `no_run` example of the call sequence for add, swap and remove.

## Acceptance criteria
- `cargo doc --no-deps` renders the overview with working links.
- The statements about check order match `lib.rs`.
