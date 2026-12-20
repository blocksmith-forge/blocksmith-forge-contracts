---
id: b3-26
title: "Enforce a minimum coverage threshold in the CI coverage job"
labels: ci
wave: 4
---

**Complexity:** Medium · **Estimated effort:** 2 h

## Context
The CI `coverage` job produces `lcov.info` but nothing fails when coverage drops.

## Work
1. Measure current line coverage for the contract crate from the job output.
2. Add a `--fail-under-lines` (or equivalent) setting a few points below the current value and document the number in `CONTRIBUTING.md`.
3. Publish the summary in the job summary.

## Acceptance criteria
- A change that removes tests fails the job.
- The threshold and its rationale are documented.
