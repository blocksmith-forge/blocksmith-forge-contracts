---
id: b1-10
title: "Document the supported deposit and swap size limits with their derivation"
labels: docs, help wanted
wave: 2
difficulty: medium
effort: 3 h
---

## Context
The first deposit computes `checked_mul(amount_a, amount_b)` in `i128` (`math.rs`, `quote_deposit`), so products above about `1.7e38` return `ArithmeticOverflow`. Swap and withdrawal quotes multiply by reserves and supply the same way. The supported range is not written down anywhere, so integrators cannot tell which amounts are safe.

## Work
1. Derive, with the arithmetic shown, the largest `amount_a * amount_b` accepted on first deposit, and the largest swap input for a given pair of reserves and fee.
2. Add a "Supported sizes" section to `docs/API_REFERENCE.md` and a line in the README "Known limitations" with the limits and the decimals assumption (7 on Stellar assets), including what an integrator should do for pools with larger raw amounts.
3. Add one unit test per limit that pins the documented boundary value (success at the boundary, `ArithmeticOverflow` one unit above), so the docs cannot drift from the code.

## Acceptance criteria
- Every documented limit has the derivation next to it and a test pinning it.
- `cargo test --workspace --locked` passes.
- No change to production code.
