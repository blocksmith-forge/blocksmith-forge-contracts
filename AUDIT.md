# Internal Review

This document is an internal source review, not an independent audit or a claim that the contract is safe for production. It is not a substitute for third-party review, protocol-level validation, or review of a deployed instance.

## Scope

The review scope is the Soroban contract source under `contracts/amm_pool/`, its tests, CI configuration, and the repository documentation. Deployment state, account configuration, external token implementations, and network operations have not been independently verified.

## Current source controls

- Constant-product swap quoting with checked integer arithmetic and a capped fee.
- Slippage minimums and ledger deadlines on swap, liquidity addition, and liquidity removal.
- Permanently locked minimum LP supply on first deposit.
- Two-step administrator transfer and administrator-controlled pause limited to swaps and liquidity additions.
- Persistent provider positions, TTL extension, CEI ordering, reentrancy guard, and contract events.

## Open review items

- Independent review and a deployment-specific upgrade-authority assessment: `TODO`.
- Testnet contract IDs, transaction hashes, and reproducible demo evidence: `TODO`.
- Coverage percentage: obtain from the CI `Coverage` job; do not infer or manually estimate it.
- Benchmarks and ledger access counts: obtain from the dedicated benchmark/simulation workflow; no figures are claimed until measured.

See [SECURITY.md](SECURITY.md) for the threat model, tests, and known limitations.
