---
id: b2-30
title: "Refuse non-testnet networks in the scripts unless explicitly allowed"
labels: security, help wanted
wave: 3
---

**Complexity:** Low · **Estimated effort:** 1-2 h

## Context
The scripts read `STELLAR_NETWORK` from the environment. The repository states that the contract has had no independent audit and is not ready for real value (`SECURITY.md`), but a mistyped or inherited `STELLAR_NETWORK` could point the deploy or interaction scripts at a public network.

## Work
Add a guard (preferably in a shared helper) that exits with an error when the network is anything other than `testnet`, `futurenet` or `local`, unless `ALLOW_NON_TESTNET=true` is set. The message should point to `SECURITY.md`. Document the variable in each script's `--help` text.

## Acceptance criteria
- Default behaviour on Testnet is unchanged.
- Setting `STELLAR_NETWORK=mainnet` without the override fails before any network call.
