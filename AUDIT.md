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

- Independent review and a deployment-specific upgrade-authority assessment: `TODO` (tracked below).
- Testnet contract IDs, transaction hashes, and reproducible demo evidence: `TODO`.
- Coverage percentage: obtain from the CI `Coverage` job; do not infer or manually estimate it.
- Benchmarks and ledger access counts: obtain from the dedicated benchmark/simulation workflow; no figures are claimed until measured.

## Independent Contract Review Tracking

**Current status:** `Not yet commissioned` — No independent security review has been completed. An uncommissioned, in-progress, or partial review must not be described as a clean audit.

### Engagement and publication record

Reviewer identity/organization, scope, date, and report link may be published **only with explicit reviewer consent**. Until consent is granted and the review is commissioned, all fields remain `TODO`.

| Field | Value |
| --- | --- |
| Reviewer / Organization | `TODO` (publish only with explicit consent) |
| Publication consent | `Pending` |
| Engagement status | `Not yet commissioned` |
| Agreed review scope | `TODO` (target commit SHA, `contracts/amm_pool/`, tests, `scripts/`, and `SECURITY.md`) |
| Agreed deliverables | `TODO` (written findings report, severity classification, remediation verification) |
| Review dates | `TODO` |
| Public report link | `TODO` (publish only with explicit consent) |

### Findings and remediation status

All findings from the independent review must be recorded below and tracked in dedicated follow-up issues. An empty table prior to review completion indicates that the review has not yet occurred, not that zero issues exist.

| Finding ID | Severity | Component / Summary | Status | Follow-up Issue | Remediation PR / Commit | Verification |
| --- | --- | --- | --- | --- | --- | --- |
| `TODO` | `TODO` | No independent review completed yet | `Pending review` | `TODO` | `TODO` | `Pending` |

## Deployed-Instance Upgrade-Authority Assessment

- **Source-level check:** `contracts/amm_pool/` contains no in-contract Wasm upgrade entrypoint (`update_current_contract_wasm` is not called).
- **Official deployment status:** No official Testnet or Mainnet pool instance is currently deployed ([deployments.json](deployments.json) remains `TODO`). Deployment-specific upgrade authority cannot be confirmed until an official instance is deployed and verified on-ledger.
- **Verification procedure:** Once an official instance is deployed, run the read-only verification procedure in [docs/UPGRADE_VERIFICATION.md](docs/UPGRADE_VERIFICATION.md) using `examples/typescript/verify.mjs` against the deployed contract ID and release Wasm artifact. The disposable, uninitialized Testnet instance recorded in `docs/UPGRADE_VERIFICATION.md` demonstrates the verification workflow (`update_current_contract_wasm imports 0`) but is not the official pool.

| Field | Official Deployment Assessment |
| --- | --- |
| Network | `TODO` |
| Contract ID | `TODO` |
| Ledger checked | `TODO` |
| Executable type | `TODO` (expected: `contractExecutableWasm`) |
| Instance Wasm SHA-256 | `TODO` |
| Release artifact SHA-256 | `TODO` |
| `update_current_contract_wasm` imports | `TODO` (expected: `0`) |
| Upgrade-authority verdict | `Pending official deployment` |
| Assessed by / Date | `TODO` |

See [SECURITY.md](SECURITY.md) for the threat model, tests, and known limitations.
