# Factory and Transferable LP Shares — Design Decision

This document records the design decision about whether the AMM pool contract
should support a factory pattern and/or transferable LP shares.

## Decision

**Not in scope for the initial release.**

### Rationale

1. **Single-pool focus.** The current contract (`contracts/amm_pool`) implements
   one AMM pool per deployed contract instance. Each pool is deployed
   independently with its own token pair, admin, and fee rate. A factory
   contract would add deployment complexity without an immediate multi-pool
   use case.

2. **Non-transferable LP shares.** LP shares are minted to the depositor and
   burned on withdrawal. They are not transferable between accounts. This
   simplifies the access-control model and avoids complications with
   re-entrancy, paused state, and orphaned positions.

3. **Security boundary.** Transferable shares introduce additional attack
   surface (share-inflation, sandwich attacks on transfers, orphaned positions
   after admin changes). Deferring transferability keeps the initial security
   review surface smaller.

4. **Admin-controlled deployment.** Pools are deployed and initialized by an
   admin. If multi-pool support is needed later, a thin factory wrapper can be
   added without changing the core pool contract.

## What This Means

- Each pool = one deployed Wasm contract instance
- Pool creation requires a separate `stellar contract deploy` + `initialize`
- LP shares are bound to the depositor's address
- No `transfer` or `transfer_from` entry point exists on the pool contract

## Revisiting This Decision

If a future release requires multi-pool deployment or transferable LP shares:

1. Add a factory contract that deploys pool instances and records them in a
   registry.
2. Add a `transfer` entry point with appropriate access controls and
   re-entrancy guards.
3. Update `MINIMUM_LIQUIDITY` and share-inflation protections to account for
   share transfers.
4. Expand the test suite to cover factory deployment and share transfer flows.
