---
id: b3-19
title: "Write benchmark output to target/ instead of rewriting docs/BENCHMARKS.md"
labels: tests, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
`tests/benchmark.rs` writes `docs/BENCHMARKS.md` directly, so running the ignored benchmark dirties a tracked file and a failed write panics through `expect`.

## Work
1. Write the report to `target/benchmarks/BENCHMARKS.md` by default and only to `docs/BENCHMARKS.md` when `UPDATE_BENCHMARKS=1` is set.
2. Create the directory if missing and return a clear error instead of `expect`.
3. Update the CI benchmark job and `docs/BENCHMARKS.md` header to describe the workflow.

## Acceptance criteria
- A plain benchmark run leaves `git status` clean.
- `UPDATE_BENCHMARKS=1` refreshes the tracked file.
