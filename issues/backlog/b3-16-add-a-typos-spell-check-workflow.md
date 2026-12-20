---
id: b3-16
title: "Add a typos spell-check workflow"
labels: ci, docs, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 1 h

## Context
Docs and rustdoc are written by many contributors and typos slip through.

## Work
1. Add the `typos` checker (pinned version) as a CI job over the repository.
2. Add a `_typos.toml` allowing project terms (`Soroban`, `bps`, `Stellar`) and fix every real typo found.

## Acceptance criteria
- The job passes on `main`.
- The config documents each allowed word.
