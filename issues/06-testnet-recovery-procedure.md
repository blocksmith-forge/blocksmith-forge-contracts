# Draft: Document safe recovery for interrupted Testnet demos

**Labels:** `help wanted`, `docs`

## Context

The Testnet interaction script uses marker files to avoid duplicate transactions
and intentionally stops after a partial run. Operators need a safe recovery
procedure that does not encourage blind retries.

## Work

Document how to inspect contract state and transaction history after an
interrupted demo, identify completed operations, and determine whether a new
pool is safer than retrying.

## Acceptance criteria

- Recovery steps are tested against Testnet before being presented as verified.
- No instruction deletes a marker or retries a transaction without state checks.
- Keep private keys out of logs, command history, and repository files.
