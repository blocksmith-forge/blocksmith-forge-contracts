# Draft: Decide whether factory and transferable LP shares are in scope

**Labels:** `help wanted`, `docs`

## Context

The current implementation is a single pool with non-transferable internal LP
accounting. A factory and transferable shares are roadmap decisions, not
implemented features.

## Work

Write a short design comparison covering trust boundaries, deployment and
upgrade model, LP accounting, compatibility, test scope, and operational
ownership.

## Acceptance criteria

- Present alternatives and risks without promising implementation.
- Include a maintainer decision and, if approved, a separate implementation
  plan.
- Keep the current limitation visible until code and tests support a change.
