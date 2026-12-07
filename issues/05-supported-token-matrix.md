# Draft: Document and test supported token behavior

**Labels:** `good first issue`, `docs`

## Context

Fee-on-transfer, rebasing, and non-standard token behavior is currently
unsupported. The supported-token assumptions should be explicit for integrators.

## Work

Document expected token transfer semantics and add tests covering representative
SEP-41/SAC transfer behavior and explicit rejection/limitations where feasible.

## Acceptance criteria

- Docs distinguish tested token behavior from untested assumptions.
- Tests cover the supported paths and do not imply compatibility with arbitrary
  token contracts.
- Any newly supported behavior has a threat-model and accounting review.
