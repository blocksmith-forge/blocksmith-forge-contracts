---
id: b3-20
title: "Separate the token_balance baseline from contract entrypoints in the benchmark table"
labels: docs, tests, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 1 h

## Context
`docs/BENCHMARKS.md` lists a `token_balance` row (measured in `benchmark.rs`) alongside real pool entrypoints, which suggests the pool exposes it.

## Work
1. Rename the row to make clear it is a token-contract baseline, or move it to a separate small table titled "Baseline (token contract)".
2. Keep the generator in `benchmark.rs` producing the new layout.

## Acceptance criteria
- The pool entrypoints table contains only pool entrypoints.
- The generated file matches the committed one.
