---
id: b3-35
title: "Document the storage layout and TTL constants in ARCHITECTURE.md"
labels: docs
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
`storage.rs` defines instance and persistent TTL constants (172_800 and 3_888_000 ledgers) but `ARCHITECTURE.md` does not explain what is stored where, which entries are extended and when.

## Work
1. List every storage key, its storage type (instance or persistent), the type of its value and when it is written or removed.
2. Explain the TTL constants in days at 5-second ledgers, which calls extend them and what happens if an entry expires.
3. Link the section from `SECURITY.md` liveness notes.

## Acceptance criteria
- Every key in `PoolDataKey` appears.
- The day conversions are shown with arithmetic.
