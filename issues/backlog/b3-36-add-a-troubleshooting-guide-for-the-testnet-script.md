---
id: b3-36
title: "Add a troubleshooting guide for the testnet scripts"
labels: docs, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
The deploy, interact and demo scripts fail with CLI errors that are not explained in the docs.

## Work
1. Add `docs/TROUBLESHOOTING.md` with the common failures (missing target, unfunded account, wrong network, uninitialized pool, rate limits) and the fix for each, derived from running or reading the scripts.
2. Link it from the README scripts section and each script's `--help`.

## Acceptance criteria
- At least 6 failures are covered with exact messages.
- All links resolve.
