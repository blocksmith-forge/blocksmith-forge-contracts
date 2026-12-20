---
id: b3-02
title: "Add # Errors rustdoc to propose_admin, accept_admin, pause and unpause"
labels: docs, good first issue
wave: 4
---

**Complexity:** Low · **Estimated effort:** 1 h

## Context
The other entrypoints in `lib.rs` document their error returns, but `propose_admin`, `accept_admin`, `pause` and `unpause` have no `# Errors` section, so integrators must read the bodies to know that they can return `NotAuthorized`, `NotInitialized`, `AdminNotSet` or `PendingAdminNotSet`.

## Work
1. Read each function and list every `ContractError` it can return.
2. Add an `# Errors` section with one bullet per variant and the condition that triggers it.
3. Add the same information to `docs/API_REFERENCE.md`.

## Acceptance criteria
- Every returnable error appears in rustdoc for all four functions.
- `cargo doc --no-deps` builds without warnings.
- No behaviour change.
