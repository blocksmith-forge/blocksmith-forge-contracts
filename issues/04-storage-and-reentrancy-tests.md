# Draft: Expand storage TTL and reentrancy boundary tests

**Labels:** `good first issue`, `security`

## Context

The contract uses persistent provider positions, TTL extension, and a temporary
reentrancy guard. These source-level controls should be exercised at boundary
conditions in the Soroban test environment.

## Work

Add focused tests for provider-position expiration/extension and nested or
reentrant token-call behavior, using SDK-supported test utilities.

## Acceptance criteria

- Tests assert the relevant contract error/state outcome, not only that a call
  returned.
- Tests are deterministic and run in the default workspace test suite.
- No production behavior is changed without a separately reviewed finding.
