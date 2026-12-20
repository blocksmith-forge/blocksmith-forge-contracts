---
id: b3-06
title: "Expose protocol constants through a get_constants entrypoint"
labels: enhancement, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
`DEFAULT_FEE_BPS`, `MAX_FEE_BPS`, `BPS_DENOMINATOR` and `MINIMUM_LIQUIDITY` are Rust constants. Off-chain code hardcodes copies and can drift from the deployed contract.

## Work
1. Add a `get_constants()` entrypoint returning a small `#[contracttype]` struct with these four values.
2. Test that the returned values equal the constants.
3. Document it in `docs/API_REFERENCE.md` and `CHANGELOG.md`.

## Acceptance criteria
- The struct is documented field by field.
- A test fails if a constant changes without the entrypoint following.
