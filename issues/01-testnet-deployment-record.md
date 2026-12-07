# Draft: Record a verified Testnet deployment

**Labels:** `help wanted`, `docs`

## Context

`deployments.json` and the README intentionally contain TODO values. No deployed
contract address or transaction hash is currently claimed.

## Work

- Run the documented deployment and interaction flow with a funded test account.
- Independently verify the pool/token addresses and transaction hashes on
  Stellar Testnet.
- Record the deployment date, network, operator, addresses, hashes, and a
  reproducible transcript in `deployments.json`.
- Do not add secret seeds or key material.

## Acceptance criteria

- Every recorded address and transaction hash resolves on Testnet.
- The transcript shows create/initialize, add, swap, and remove operations.
- No private credentials are committed.
