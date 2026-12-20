---
id: b3-40
title: "Document the dependency and advisory policy for cargo-deny and cargo-audit"
labels: docs, security, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 2 h

## Context
`deny.toml` and the CI audit and deny jobs enforce policy, but the rules (allowed licenses, yanked crates, ignored advisories) are not explained for contributors.

## Work
1. Add `docs/DEPENDENCY_POLICY.md` explaining each section of `deny.toml`, how to add an exception, the review needed for one, and how Dependabot updates are handled.
2. Link it from `CONTRIBUTING.md`.

## Acceptance criteria
- Every `deny.toml` section is explained.
- Adding an exception requires a reason comment, stated in the doc.
