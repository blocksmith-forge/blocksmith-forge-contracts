---
id: b3-29
title: "Add a scripts/doctor.sh environment check"
labels: enhancement, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
New contributors hit cryptic failures when the wasm target, the pinned toolchain or the `stellar` CLI is missing.

## Work
1. Add `scripts/doctor.sh` that checks the pinned toolchain, the `wasm32-unknown-unknown` target, `stellar` CLI presence and `shellcheck` if available, printing OK or the exact fix for each.
2. Exit non-zero if a required tool is missing and add `make doctor`.
3. Mention it in `CONTRIBUTING.md`.

## Acceptance criteria
- The script passes on a correct setup and names the fix for each failure.
- The script is shellcheck clean.
