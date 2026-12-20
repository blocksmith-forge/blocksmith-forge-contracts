---
id: b2-21
title: "Group Dependabot updates and handle soroban-sdk major bumps deliberately"
labels: ci, help wanted
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 1-2 h

## Context
`.github/dependabot.yml` opens one PR per dependency each week. Several are open at once, including a `soroban-sdk` bump from `21.7.7` to `30.0.0`. The workspace pins `soroban-sdk = "=21.7.7"`, and a major SDK change needs a planned migration, not an automatic PR.

## Work
1. Group GitHub Actions updates into one PR per week and Cargo minor and patch updates into another.
2. Ignore `soroban-sdk` major updates, with a comment pointing to the migration issue.
3. Set a commit-message prefix so Dependabot PRs follow Conventional Commits (for example `chore(deps)` and `ci(deps)`).

## Acceptance criteria
- `dependabot.yml` validates (GitHub's Dependabot tab shows no config error).
- A short note in `CONTRIBUTING.md` explains how SDK upgrades are handled.
