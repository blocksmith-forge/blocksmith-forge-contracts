---
id: b3-11
title: "Test deadline boundaries on add_liquidity, remove_liquidity and swap"
labels: tests
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
`DeadlineExpired` is documented as the deadline being earlier than the current ledger sequence. The exact boundary (deadline equal to the current sequence, and one below) is not tested.

## Work
1. Set the ledger sequence with `env.ledger().with_mut`, then call each entrypoint with `deadline = seq`, `seq + 1` and `seq - 1`.
2. Assert success for the first two and `DeadlineExpired` for the last; if the code and the docs disagree, correct whichever is wrong.

## Acceptance criteria
- All three entrypoints are covered at all three boundary values.
- Docs and code agree on the comparison.
