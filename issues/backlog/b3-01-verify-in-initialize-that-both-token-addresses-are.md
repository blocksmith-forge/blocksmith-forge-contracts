---
id: b3-01
title: "Verify in initialize that both token addresses are token contracts"
labels: security, enhancement
wave: 4
---

**Complexity:** Medium · **Estimated effort:** 3 h

## Context
`AMMPool::initialize` checks that the two token addresses differ but not that they are token contracts. A pool created with an account address or an unrelated contract passes initialization and then fails on the first transfer, and because `AlreadyInitialized` blocks a second call it can never be repaired.

## Work
1. In `initialize`, call a harmless read such as `TokenClient::try_decimals` on both addresses and return `InvalidTokenPair` (or a new documented error) if either call fails.
2. Keep the check before any storage write so a failed initialize leaves the contract uninitialized.
3. Add tests: valid tokens succeed; an account address and a non-token contract address are rejected and leave `get_pool_info` returning `NotInitialized`.
4. Document the behaviour in `docs/API_REFERENCE.md` and `CHANGELOG.md`.

## Acceptance criteria
- Both invalid cases are rejected and no state is written.
- Existing initialize tests pass unchanged.
- Rustdoc `# Errors` lists the new failure.
