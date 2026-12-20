---
id: b2-39
title: "Add a TypeScript example using generated contract bindings"
labels: docs, help wanted
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 4-6 h

## Context
Integrators building a UI or backend need a working example of calling the pool from JavaScript or TypeScript. The Stellar CLI can generate TypeScript bindings from the Wasm (`stellar contract bindings typescript`).

## Work
Add `examples/typescript/` with a README and a script that, against Testnet, reads `get_pool_info`, simulates a swap, and submits `swap_exact_tokens_for_tokens` with a deadline taken from the latest ledger. Describe how to generate the bindings (do not commit generated output unless there is a reason) and how to supply keys through environment variables only.

## Acceptance criteria
- Following the README on a clean machine runs the example.
- No secrets in the repository; the example refuses to run on non-testnet networks.
