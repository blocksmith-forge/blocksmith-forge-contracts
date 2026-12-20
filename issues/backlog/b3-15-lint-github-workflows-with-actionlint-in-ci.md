---
id: b3-15
title: "Lint GitHub workflows with actionlint in CI"
labels: ci, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 1 h

## Context
Workflow syntax errors and expression mistakes are only found when a run fails. `actionlint` catches them statically.

## Work
1. Add a `workflow-lint` job (or workflow) that runs `actionlint` pinned to a released version on every PR touching `.github/workflows/`.
2. Fix any findings in the existing workflows in the same PR.

## Acceptance criteria
- The job passes on `main` after the fixes.
- Introducing a bad expression fails the job.
