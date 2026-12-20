---
id: b3-18
title: "Make release-please pull requests trigger CI"
labels: ci
wave: 4
---

**Complexity:** Medium · **Estimated effort:** 2 h

## Context
`release-please.yml` uses the default `GITHUB_TOKEN`. Pull requests created with that token do not trigger other workflows, so the release PR has no CI result and cannot satisfy required checks.

## Work
1. Use a token from a repository secret (a fine-grained PAT or GitHub App token) in the release-please step, falling back to `GITHUB_TOKEN` when the secret is absent.
2. Document the required secret name and scopes in `CONTRIBUTING.md`.

## Acceptance criteria
- The workflow reads the secret with a safe fallback.
- Setup steps for the secret are documented.
