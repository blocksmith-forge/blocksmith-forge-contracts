---
id: b2-05
title: "Add an exact-output swap entrypoint (swap_tokens_for_exact_tokens)"
labels: enhancement, help wanted
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 4-6 h

## Context
`quote_swap_output` in `math.rs` documents that this exact-input interface has no inverse quote and that any exact-output interface must round the required input up. Users who need a precise amount out (for example to repay a fixed debt) currently have to guess an input.

## Work
1. Add `quote_swap_input(reserve_in, reserve_out, amount_out, fee_bps)` to `math.rs`: `amount_in = ceil(reserve_in * amount_out * 10_000 / ((reserve_out - amount_out) * (10_000 - fee_bps)))`, using the checked helpers and `div_ceil`. Reject `amount_out <= 0` and `amount_out >= reserve_out`.
2. Add `swap_tokens_for_exact_tokens(trader, token_out, amount_out, amount_in_max, deadline)` to `lib.rs`, following the same check order, reentrancy lock, state-before-transfer pattern and event as `swap`. Return the input spent.
3. Tests: exact amount out is delivered; `k` never decreases; `amount_in_max` below the quote returns `SlippageExceeded`; `amount_out >= reserve_out` is rejected; a property that feeding the quoted input to the exact-input `swap` returns at least `amount_out`.
4. Update `docs/API_REFERENCE.md`, the README and `CHANGELOG.md`.

## Acceptance criteria
- The new entrypoint and math function have rustdoc with `# Errors`.
- All listed tests pass, and the benchmark table is regenerated if the entrypoint is added to it.
- Existing entrypoint behaviour and error codes are unchanged.
