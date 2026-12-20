---
id: b2-29
title: "Extract shared helpers from the Testnet scripts into scripts/lib.sh"
labels: enhancement, good first issue
wave: 3
---

**Complexity:** Low · **Estimated effort:** 2-3 h

## Context
`scripts/deploy-testnet.sh` and `scripts/interact-testnet.sh` each define the same `ROOT_DIR` resolution, `fail()` helper and `stellar` CLI check, and the `TODO_` placeholder check and marker-file handling are similar. Fixes have to be repeated in every script.

## Work
Create `scripts/lib.sh` with the shared helpers, `source` it from each script (with a ShellCheck `source=` directive), and keep behaviour and output identical.

## Acceptance criteria
- Each helper is defined once.
- `bash -n` passes for every script and the `--help` output of `deploy-testnet.sh` is unchanged.
