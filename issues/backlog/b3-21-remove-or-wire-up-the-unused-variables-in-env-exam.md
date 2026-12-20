---
id: b3-21
title: "Remove or wire up the unused variables in .env.example"
labels: docs, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 1 h

## Context
`.env.example` defines `STELLAR_RPC_URL` and `STELLAR_NETWORK_PASSPHRASE`, but a search of `scripts/`, the README and `CONTRIBUTING.md` finds no use of them.

## Work
1. Confirm by search which variables each script reads.
2. Either make the scripts honour these two variables (with the current testnet values as defaults) or delete them from `.env.example`.
3. Make `.env.example` list exactly the variables the scripts read, with one comment each.

## Acceptance criteria
- Every variable in `.env.example` is read by at least one script.
- Every variable the scripts read appears in `.env.example`.
