---
id: b2-40
title: "Document how to verify a deployed contract's upgrade authority"
labels: docs, security, help wanted
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 3-4 h

## Context
`ARCHITECTURE.md` section 4, `SECURITY.md` and `ROADMAP.md` (M2) all list deployment-level upgrade authority as `TODO`. The contract has no entrypoint that replaces its own Wasm, but the documents do not give a reviewer a way to confirm what controls an actual deployed instance.

## Work
Write a short procedure (new doc or section) that shows how to check, for a deployed contract ID: the executable Wasm hash, that it matches the release build, and whether any account or contract can change it. Run each command on Testnet and record the exact commands and expected output. State clearly what the procedure can and cannot prove.

## Acceptance criteria
- Every command was run and its output is included.
- The `TODO` entries in `ARCHITECTURE.md`, `SECURITY.md` and `ROADMAP.md` link to the procedure.
