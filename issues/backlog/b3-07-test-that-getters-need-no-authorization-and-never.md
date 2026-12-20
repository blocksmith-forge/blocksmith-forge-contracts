---
id: b3-07
title: "Test that getters need no authorization and never modify state"
labels: tests, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
The getters are documented as read-only, but no test calls them with `env.mock_auths(&[])` or compares storage before and after.

## Work
1. For `get_admin`, `get_fee_rate`, `get_paused`, `get_pool_info` and `get_liquidity_position`, call each with no mocked auths and assert success.
2. Snapshot `get_pool_info` and the ledger entries touched before and after calling every getter and assert equality.

## Acceptance criteria
- All five getters pass with empty auths.
- State is unchanged after repeated getter calls.
