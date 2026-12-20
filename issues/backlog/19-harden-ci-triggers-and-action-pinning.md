---
id: b1-19
title: "Run CI once per change by restricting the push trigger to main"
labels: ci
wave: 2
difficulty: easy
effort: 1 h
---

## Context
`.github/workflows/ci.yml` triggers on every `push` and also on `pull_request` to `main`, so a branch with an open PR runs the whole pipeline twice, wasting runner minutes and cluttering the checks list.

## Work
1. Change the `push` trigger to `branches: [main]`, keeping `pull_request` and the nightly `schedule`.
2. Add a `concurrency` group keyed on the workflow and ref with `cancel-in-progress: true` for pull requests only, so superseded runs stop.
3. Confirm the job names are unchanged so branch-protection required checks still match.

## Acceptance criteria
- A push to a PR branch triggers one CI run, not two.
- A push to `main` and the nightly run still trigger CI.
- Job names are unchanged.
