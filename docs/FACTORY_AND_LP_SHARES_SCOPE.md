# Factory and Transferable LP Shares: Scope Decision

Status: **proposed decision, pending maintainer approval** (see [Decision record](#decision-record)). This document is a design comparison only. It does not change contract code, storage, entrypoints, events, error codes, or tests.

## Current baseline

The implemented contract in `contracts/amm_pool` is one pool per deployed contract instance:

- `initialize(token_a, token_b, admin)` configures one token pair, one administrator, and the default `30` bps swap fee (`contracts/amm_pool/src/lib.rs`).
- `add_liquidity` mints internal LP shares to `provider`; `remove_liquidity` burns that provider's shares for a pro-rata payout; `swap_exact_tokens_for_tokens` swaps against the instance's reserves.
- LP shares are tracked in `PoolInfo.lp_token_supply` and per-provider `LiquidityProvider(Address)` persistent entries holding `LiquidityPosition { amount, lp_token_balance }` (`contracts/amm_pool/src/types.rs`, `contracts/amm_pool/src/storage.rs`).
- LP shares are non-transferable. There is no share token contract, no `transfer`, `transfer_from`, `approve`, or `allowance` entrypoint, no factory, and no duplicate-pair registry.
- The first deposit permanently locks `MINIMUM_LIQUIDITY` (`1_000`) shares in `lp_token_supply`; later deposits mint shares rounded down, and withdrawals round payouts down (`contracts/amm_pool/src/math.rs`).
- The administrator controls the capped fee, pause state (swaps and deposits only; withdrawals remain enabled), and two-step admin succession. The administrator cannot move reserves or LP shares.
- The contract has no in-contract Wasm upgrade entrypoint. Deployment-level upgrade authority is not established by this source and remains `TODO` in `docs/UPGRADE_VERIFICATION.md`.
- `scripts/deploy-testnet.sh` deploys one pool contract and immediately initializes it unless `ALLOW_UNINITIALIZED=true` is set explicitly. `deployments.json` and the README deployment table remain `TODO`.

This limitation is currently visible in `README.md` (Known limitations), `SECURITY.md` (Known limitations and trust assumptions), `ROADMAP.md` (M4), and `docs/GLOSSARY.md` (LP Shares). Those statements must stay until code and tests support a change.

## Options considered

A factory and transferable LP shares are two independent scope decisions. The four options below combine them for comparison.

| Option | Summary |
| --- | --- |
| **A. Status quo** | One pool per deployed contract instance. Internal LP accounting only; shares stay with the depositor. No factory. |
| **B. Factory only** | Add a separate factory contract that deploys and registers pool instances. Pool contracts keep internal, non-transferable LP shares. |
| **C. Transferable LP shares only** | Keep one pool per contract instance, but make LP shares transferable. Two sub-options exist: **C1**, transferable balances and allowances inside `AMMPool`; **C2**, a separate SEP-41 LP token contract with the pool as mint/burn authority. |
| **D. Both** | A factory deploys pool instances and each pool has transferable LP shares (using C1 or C2). |

A factory has two trust variants: **permissionless** (anyone can deploy a pool for any distinct token pair; the registry is informational and duplicates are possible) or **curated** (an owner or allowlist controls canonical pools and duplicate-pair policy). Those variants are compared where they change the answer below.

## Design comparison

### 1. Trust boundaries

| Option | Who must be trusted | New attack surface and required controls |
| --- | --- | --- |
| **A. Status quo** | Each pool administrator for fee changes (capped at `1_000` bps), pause of swaps/additions (withdrawals stay open), and two-step succession. Token contracts for exact transfers. Soroban host for TTL and archival behavior. Deployer for the initial token pair and admin. | No additional role. The admin cannot move reserves or LP shares and cannot upgrade contract code in-contract. Admin fee and pause timing remain trusted; users rely on minimum amounts, deadlines, and withdrawal. Existing mitigations are in `SECURITY.md`. |
| **B. Factory only** | All of A per pool, plus the factory deployer and whoever controls the factory: pair allowlist/canonical registry (if curated), factory upgrade authority (if upgradeable), and the deployer key. | A factory bug can block deployments, register a wrong or duplicate pool, or misconfigure initialization. Factory authority must not gain control over an existing pool's admin, reserves, or LP positions. A permissionless factory shifts pool discovery trust to integrators and users, with duplicate-pair and phishing risk. Deployment and initialization should be atomic so an uninitialized pool cannot be front-run, matching the warning in `scripts/deploy-testnet.sh`. |
| **C. Transferable only** | All of A, plus whoever can authorize a share transfer: holders, and spenders approved through an allowance. C1 keeps the share ledger inside `AMMPool`. C2 adds a separate SEP-41 contract and therefore its issuer/mint/upgrade authority; the pool must be the only mint/burn authority for pool shares. | Shares become bearer claims: a recipient gets a pool claim without depositing. An allowance bug could move a holder's shares. Paused-state behavior for transfers must be defined separately from withdrawals. TTL and archival become holder-visible: a recipient's position may be new or archived, and dust transfers can create many persistent entries. No admin key may mint shares, seize balances, or move the locked `MINIMUM_LIQUIDITY` shares. |
| **D. Both** | Combines B and C. The factory/registry authority and the share ledger or share-token authority are separate high-value roles. If the factory also deploys share contracts, the ownership and upgrade links must be explicit. | Combined surface. A factory or registry compromise could point new pools at a malicious share contract; share and pool metadata need cross-checks. Incident response spans the factory, registry, share contract or ledger, and each pool admin. |

### 2. Deployment and upgrade model

| Option | Deployment flow | Upgrade and migration implications |
| --- | --- | --- |
| **A. Status quo** | `scripts/deploy-testnet.sh` builds the Wasm, runs `stellar contract deploy`, then immediately calls `initialize` unless `ALLOW_UNINITIALIZED=true`. One contract instance is one pool. Provenance is written under `target/`. | Current Wasm has no in-contract upgrade entrypoint, and deployment-level authority is unverified (`docs/UPGRADE_VERIFICATION.md`). Changing behavior requires a new deployment or a verified deployment-specific mechanism. Existing pools remain on old code. |
| **B. Factory only** | Add a factory contract deployed once. The factory deploys and initializes pool instances. The exact Soroban deployment primitive, address scheme, and salt policy would be selected in implementation. The direct deploy script can remain supported unless maintainers choose to deprecate it. | The factory is a new contract with its own initialization, ownership, and upgrade model. Pool instances stay independent: a factory upgrade or a new pool-code version does not upgrade existing pools. An upgradeable factory gives its upgrade authority influence over future deployments and registry contents. An immutable factory requires a new factory and registry migration for fixes. Record provenance and creation events per factory and per pool. |
| **C. Transferable only** | The single-pool flow can stay, but code and storage change for C1, or a second per-pool share-token deployment is added for C2. C2 likely changes `initialize` or adds a share-token setup step, so existing scripts and docs need updates. | Existing deployed pools cannot gain transferable shares without a verified upgrade plus storage migration, or a new deployment with an explicit migration/claim process. No migration path exists today. C1 changes provider state, events, and entrypoints; C2 adds a separate contract with its own upgrade authority and requires pool supply and share-token supply to stay synchronized. |
| **D. Both** | The factory deploys a pool and, for C2, its share contract, or deploys a pool with C1 share logic. Initialization must set the share token or ledger authority and the pool admin atomically. | Coupled versions across factory, pool, and share token. An upgrade to one contract must preserve reserves, supply, locked shares, and authority. Requires explicit versioning, verification, and migration plan. |

### 3. LP accounting

| Option | Supply and balance model | Per-provider state, rounding, and invariants |
| --- | --- | --- |
| **A. Status quo** | `PoolInfo.lp_token_supply` includes the permanently locked `MINIMUM_LIQUIDITY` (`1_000`). First deposit mints `floor(sqrt(amount_a * amount_b)) - 1_000` shares. Later deposits mint `min(floor(used_a * supply / reserve_a), floor(used_b * supply / reserve_b))`. Withdrawals pay `floor(reserve * burned / supply)`. Shares are internal and non-transferable. | `LiquidityProvider(Address)` holds `amount` (nominal deposit basis) and `lp_token_balance`; the key is pruned at zero balance. `PoolInfo.total_liquidity` is the sum of net deposited token units and is reduced proportionally when shares are burned. `get_liquidity_position` is the only provider-balance query. Locked minimum supply and round-down minting protect against share inflation (`contracts/amm_pool/tests/share_inflation.rs`). |
| **B. Factory only** | No change to per-pool LP accounting. The factory may keep a separate registry keyed by normalized token pair (for example sorted `token_a`/`token_b`) or by caller order; that registry is not LP supply. | New registry invariants: duplicate-pair policy, token-order normalization, registry-to-pool consistency, and event emission. Pool state and LP invariants remain isolated per contract instance. |
| **C. Transferable only** | Shares become transferable claims. C1 keeps balances and allowances in the pool; `lp_token_supply` still includes locked shares, while per-holder balances move and transfer/approval events are needed. C2 stores balances in a SEP-41 token contract; the pool mints and burns shares, total share supply must match pool supply, and locked `MINIMUM_LIQUIDITY` shares must sit with a holder that cannot spend them. | Current `LiquidityPosition.amount` basis is incompatible with simple share transfers: it must either move proportionally with shares (with rounding rules) or be redefined or removed. `total_liquidity` must stay consistent with net deposits while transfers leave reserves and supply unchanged. Transfers change TTL and archival behavior: a zero-balance sender key is pruned, a recipient key is created or extended, and an archived recipient entry cannot be read before restoration. Dust transfers can create many persistent entries. Rules for shares sent to the pool contract or locked shares must be specified. Pro-rata withdrawal and round-down invariants still apply. |
| **D. Both** | Factory registry plus transferable claims. Choose a B variant and a C1/C2 variant. | Combined invariants: each canonical pool maps to exactly one share ledger or share contract; supply and reserve invariants stay unchanged; share claims never cross pools; registry metadata and share addresses are verified together. |

### 4. Compatibility

| Option | Contract, API, and storage compatibility | Off-chain, script, and documentation impact |
| --- | --- | --- |
| **A. Status quo** | No change. Entrypoints, error codes `1..=22`, event payloads, storage layout, and Wasm artifact remain as documented in `docs/API_REFERENCE.md` and `ARCHITECTURE.md`. | Existing scripts, examples, indexers, tests, and docs stay valid. |
| **B. Factory only** | Additive if the pool contract is untouched and direct deployment stays supported. Restricting `initialize` to factory callers or changing its signature is breaking. Any new `ContractError` variant must append after the pinned numeric codes, which are public interface values. | New factory ABI, creation and registry events, deployment examples, indexer support, and docs. Existing single-pool docs stay accurate. Duplicate-pair and token-order behavior must be documented. |
| **C. Transferable only** | Breaking for LP users and integrators. C1 adds entrypoints such as `transfer`, `approve`, `transfer_from`, and `allowance`, new events, storage keys, and provider-state changes. C2 adds a token contract and per-pool share addresses to configuration. Existing pools cannot gain transferability without an upgrade or migration. Error codes must stay stable; new variants append and update `docs/API_REFERENCE.md` and the pinned-code tests. | Clients that assume only `provider` can redeem and shares never move need review. Wallets and explorers need SEP-41 metadata for C2 or custom UI for C1. Indexers need share-transfer events and archival handling. `get_liquidity_position` behavior may change. No storage migration path exists today. |
| **D. Both** | Combined additive factory plus breaking share changes, with versions and migration applying across both. | All of B and C. Scripts, examples, and docs must show factory-created pools and their share contracts or ledgers. |

### 5. Test scope

| Option | Tests required before code can be considered supported | Existing suites that must stay green |
| --- | --- | --- |
| **A. Status quo** | None. Keep current unit, integration, adversarial share-inflation, pinned error-code, property/fuzz, benchmark, script, and documentation checks. | `cargo test --workspace --locked`, format, clippy, Wasm build and size budget, API reference check, Markdown lint and link checks. |
| **B. Factory only** | Factory initialization and ownership/upgrade boundaries; permissionless versus curated policy; duplicate-pair policy; token-order normalization; atomic deploy plus initialize and failure rollback; registry query consistency; creation events; invalid token-pair rejection; factory Wasm size budget; full user lifecycle through the factory; direct-deploy compatibility. | All existing pool tests unchanged. `docs/API_REFERENCE.md` and `scripts/check-api-reference.py` must cover any new public entrypoints. |
| **C. Transferable only** | Transfer, approve, and transfer-from authorization; allowance decrement; zero, negative, and oversized amounts; self-transfer; insufficient balance; recipient policy for the pool contract or locked shares; locked shares cannot move; sender and recipient TTL extension, pruning, and archived-entry restoration; paused-state transfer behavior; share-transfer events; `position.amount` and `total_liquidity` invariants; dust/rounding after many transfers; randomized transfer and fuzz invariants; recipient withdrawal; SEP-41 conformance or malicious share-token reentrancy for C2; share-inflation scenarios extended to transfers; migration tests if existing positions are migrated. | All existing tests unchanged, pinned error discriminants unchanged, API reference check, examples, and docs updated in the implementing change. |
| **D. Both** | Union of B and C end to end: factory-created pool with transferable shares, registry-to-share-address integrity, cross-pool isolation, upgrade/migration path, and creation plus transfer events for indexers. | All existing tests plus new factory and share suites; Wasm size budgets for all artifacts. |

### 6. Operational ownership

| Option | Ongoing roles | Runbooks and operational duties |
| --- | --- | --- |
| **A. Status quo** | Deployer selects the token pair and admin per pool. The pool admin holds fee, pause, and succession duties. Maintainers own the repository, releases, CI, and documentation. No factory or registry operator exists. | Existing deploy scripts and `SECURITY.md`. `deployments.json` and deployed upgrade authority remain `TODO`. Each deployment must record provenance and verify authority. |
| **B. Factory only** | New factory owner/operator, or an explicitly permissionless factory with no owner: pair-list policy, factory deployment and upgrades, creation-event monitoring, duplicate and abuse handling. This role stays separate from each pool admin. In the curated variant, maintainers own allowlisting and delisting. | Factory key management (for example a multisig or controlled contract admin), upgrade and deprecation policy, incident runbook for a malicious pool or registry error, and registry/indexer monitoring. |
| **C. Transferable only** | Holders self-custody transferable shares. The pool admin role is unchanged for C1. C2 adds a share-token authority, which should have no discretionary mint beyond the pool and should have a documented upgrade and deprecation owner. Support load grows for transferred or lost shares and wallet/explorer integration. | Holder guidance for TTL and archival restoration, token-contract provenance and verification, event and indexer operations, and a rule that no admin key can mint shares or seize positions. |
| **D. Both** | Factory owner, pool admins, share-token or ledger authority, and maintainers. Publish an explicit ownership matrix and escalation path. | Combined runbooks for factory, registry, share contract, pool incidents, and coordinated upgrades. |

## Risks and open questions

- **Factory (B/D):** Is the factory permissionless or curated? Are duplicate pools for one pair allowed? How are token addresses ordered in the registry? Who can upgrade, pause, or deprecate the factory? How is pool code provenance verified for each created pool? How are deployment and initialization made atomic? What creation fee, if any, limits spam and rent?
- **Transferable shares (C/D):** Choose C1 in-pool ledger or C2 SEP-41 token. What happens to `LiquidityPosition.amount` and `total_liquidity`? Are transfers allowed while the pool is paused? How are locked `MINIMUM_LIQUIDITY` shares represented? Are allowances revocable and limited? Can shares be transferred to the pool contract itself or to an archived holder? How is storage growth from dust transfers handled? Which events and error codes are added, and how are existing deployments migrated?
- **Status quo (A):** LPs cannot transfer or sell shares, use them as collateral, or move them to another address. Each new pool needs a separate deployment and discovery. The pool admin is a single trusted address per pool.
- **Both (B+D):** The combined audit scope, upgrade coordination, and operational ownership are larger than either change alone.

## Decision record

**Proposed decision: Option A. Keep both a factory and transferable LP shares out of scope for the initial release.**

Rationale:

- The current scope in `ROADMAP.md` still has open testnet, deployment-provenance, and independent-review work. Adding a factory or transferable shares expands the review surface before that work is complete.
- The repository has no recorded production deployment or published event-schema population (`deployments.json` and the README table are `TODO`). There is no migration pressure today; a later breaking change costs more after consumers depend on the current interface.
- A factory can be added later as an additive wrapper or registry without changing the pool core. Transferable shares are a breaking API, storage, event, and accounting change that needs its own design and migration plan.
- The current model has the smallest trust boundary: one admin per pool with no ability to move reserves or LP shares, and internal provider positions with no allowances or transferable bearer claims.

The maintainer decision is recorded below. This document is a proposal until a maintainer selects an option.

| Decision record field | Value |
| --- | --- |
| Status | Proposed, pending maintainer approval |
| Decision owner | Repository maintainers (`blocksmith-forge`, `CODEOWNERS`: `@Aesdecodes`) |
| Recommended option | **A**: keep factory and transferable LP shares out of scope for the initial release |
| Approved option | `TODO`: A, B, C, or D |
| Approved by | `TODO`: maintainer name |
| Approval date | `TODO` |
| Conditions or follow-up issue | `TODO` |

Maintainer options:

- **A:** Confirm both are out of scope for the initial release. Keep the current limitations visible. Revisit when a new roadmap decision is made.
- **B:** Approve a factory only. Open a separate implementation-plan issue before any factory code is written.
- **C:** Approve transferable LP shares only. Open a separate implementation-plan issue before any share change is written.
- **D:** Approve both. Open a separate implementation-plan issue covering both changes and their interactions.

If a maintainer selects B, C, or D, the implementation plan must be a separate document or issue approved before contract or storage changes. This scope document does not approve implementation.

## Follow-up implementation plan (only if approved)

This section is an outline for a separate plan, not an approved plan and not a promise to implement. If maintainers approve B, C, or D, open a separate issue or pull request with its own scope, plan, tests, migration steps, ownership record, and security review.

### Shared prerequisites

1. Record the approved option, approver, date, and any conditions in the decision record above and on issue #14.
2. Create a separate implementation-plan issue with the selected option, ownership matrix, upgrade and migration policy, and security-review scope.
3. Keep existing `ContractError` discriminants `1..=22` stable; append new variants only and update `docs/API_REFERENCE.md` and the pinned-code tests together.
4. Keep `cargo fmt`, `cargo clippy`, `cargo test --workspace --locked`, the Wasm build and `65_536`-byte size budget, the API reference check, and Markdown/link checks passing.
5. Update `README.md`, `SECURITY.md`, `ARCHITECTURE.md`, `ROADMAP.md`, `docs/GLOSSARY.md`, and this document only in the implementing change, after code and tests support the new behavior.

### If a factory is approved (Option B or D)

1. Decide permissionless versus curated operation, duplicate-pair policy, token-order normalization, factory ownership/upgrade model, atomic deploy plus initialize, and creation event schema.
2. Define the factory contract interface, errors (appended), registry storage, and provenance record.
3. Implement the factory with tests for authorization, initialization, duplicate pairs, token order, failure rollback, registry consistency, events, direct-deploy compatibility, and Wasm size.
4. Update deployment scripts, examples, indexers, and docs. Keep the existing direct-deploy path unless maintainers explicitly deprecate it.
5. Record the factory and pool provenance; define the operator runbook for upgrades, abuse, and deprecation.

### If transferable LP shares are approved (Option C or D)

1. Choose C1 (in-pool ledger) or C2 (separate SEP-41 token). Define `LiquidityPosition.amount` and `total_liquidity` semantics, paused-state transfer behavior, allowance rules, locked-share handling, recipient rules, and TTL/archival handling for senders and recipients.
2. Decide whether existing deployments must migrate. If yes, design an explicit migration or claim path and test it. If no, document that transferability applies only to new deployments and update deployment verification.
3. Define new entrypoints, events, storage keys, and appended error codes; update `docs/API_REFERENCE.md`, `ARCHITECTURE.md`, `docs/GLOSSARY.md`, `README.md`, `SECURITY.md`, and indexer examples.
4. Implement with the tests listed in [Test scope](#5-test-scope), including extended share-inflation and transfer-fuzz invariants.
5. Re-run security review, benchmarks, and the Wasm size budget. Update wallet and explorer integration guidance.

### If both are approved (Option D)

Combine the two plans above. Require end-to-end tests for a factory-created pool with transferable shares, registry-to-share-contract integrity, cross-pool isolation, coordinated upgrades, and a single ownership matrix covering the factory, registry, share authority, and pool admins.

## Keeping the current limitation visible

Until code and tests support a change, the current behavior remains the documented behavior:

- `README.md` Known limitations: LP shares are internal and non-transferable; this is a single-pool contract without a factory.
- `SECURITY.md` Known limitations and trust assumptions: LP shares are internal and non-transferable; there is no factory or duplicate-pair registry.
- `ARCHITECTURE.md`: the contract has one pool per instance and no share-transfer or factory entrypoint.
- `ROADMAP.md` M4: the decision is proposed here; implementation remains a separate step after maintainer approval.
- `docs/GLOSSARY.md`: LP Shares are internal, non-transferable accounting units.

Do not remove or weaken these statements before the implementing change adds code, tests, and updated documentation for the approved option.
