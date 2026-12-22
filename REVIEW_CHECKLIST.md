# Review Checklist

## Contract logic changes

- [x] Add per-token minimum amounts and inclusive ledger deadlines to `add_liquidity`, `remove_liquidity`, and `swap_exact_tokens_for_tokens` ([`contracts/amm_pool/src/lib.rs`](contracts/amm_pool/src/lib.rs), [`contracts/amm_pool/src/test.rs`](contracts/amm_pool/src/test.rs) — `test_liquidity_minimums_and_deadlines`).
- [x] Match deposits to the pool ratio (rounding counterpart inputs up on subsequent deposits), mint LP shares down, and round swap/withdrawal payouts down ([`contracts/amm_pool/src/lib.rs`](contracts/amm_pool/src/lib.rs), [`contracts/amm_pool/tests/integration.rs`](contracts/amm_pool/tests/integration.rs) — `test_architecture_worked_numeric_example`, [`contracts/amm_pool/tests/share_inflation.rs`](contracts/amm_pool/tests/share_inflation.rs)).
- [x] Keep `MINIMUM_LIQUIDITY` (`1_000`) locked in `lp_token_supply` after initial mint and across full exits ([`contracts/amm_pool/src/lib.rs`](contracts/amm_pool/src/lib.rs), [`contracts/amm_pool/src/test.rs`](contracts/amm_pool/src/test.rs) — `test_remove_liquidity_partial_full_and_after_swaps`, [`contracts/amm_pool/tests/integration.rs`](contracts/amm_pool/tests/integration.rs) — `test_full_user_flow_lifecycle_and_token_conservation`).
- [x] Add two-step admin transfer (`propose_admin`, `accept_admin`, `get_pending_admin`) and a 10% (`1_000` bps) fee cap ([`contracts/amm_pool/src/lib.rs`](contracts/amm_pool/src/lib.rs), [`contracts/amm_pool/src/errors.rs`](contracts/amm_pool/src/errors.rs), [`contracts/amm_pool/src/test.rs`](contracts/amm_pool/src/test.rs) — `test_two_step_admin_transfer_and_authentication`, `test_set_fee_rate_success_bounds_and_permissions`).
- [x] Add admin pause/unpause (`pause`, `unpause`, `get_paused`); blocks swaps and additions with `ContractError::Paused`, never withdrawals ([`contracts/amm_pool/src/lib.rs`](contracts/amm_pool/src/lib.rs), [`contracts/amm_pool/src/errors.rs`](contracts/amm_pool/src/errors.rs), [`contracts/amm_pool/src/test.rs`](contracts/amm_pool/src/test.rs) — `test_pause_blocks_adds_and_swaps_but_allows_withdrawals`).
- [x] Add tests for deadline/minimum failures, admin/auth flows, pause boundaries, reentrancy, token behavior, share inflation, and add-then-remove accounting ([`contracts/amm_pool/src/test.rs`](contracts/amm_pool/src/test.rs), [`contracts/amm_pool/tests/integration.rs`](contracts/amm_pool/tests/integration.rs), [`contracts/amm_pool/tests/token_behavior.rs`](contracts/amm_pool/tests/token_behavior.rs), [`contracts/amm_pool/tests/share_inflation.rs`](contracts/amm_pool/tests/share_inflation.rs)).
- [x] Run deterministic randomized invariant tests locally with `cargo test --workspace --locked` ([`contracts/amm_pool/tests/integration.rs`](contracts/amm_pool/tests/integration.rs) — `test_property_fuzz_invariants_across_random_operations`).

## Events, storage TTLs, pause, and admin transfer

- [x] Verify event topics (`init`, `fee_upd`, `adm_prop`, `adm_acc`, `pause`, `liq_add`/`liq_rem`, `swap`) and payload structs match emitted contract events ([`contracts/amm_pool/src/events.rs`](contracts/amm_pool/src/events.rs), [`contracts/amm_pool/src/types.rs`](contracts/amm_pool/src/types.rs), [`contracts/amm_pool/src/lib.rs`](contracts/amm_pool/src/lib.rs)).
- [x] Verify event assertions in unit tests for initialization, fee updates, liquidity additions, and swaps ([`contracts/amm_pool/src/test.rs`](contracts/amm_pool/src/test.rs) — `test_initialize_success_and_event`, `test_set_fee_rate_success_bounds_and_permissions`, `test_add_liquidity_initial_and_subsequent_optimal_matching`, `test_swap_both_directions_fee_k_invariant_and_events`).
- [ ] Add tests asserting `PauseEvent` and `AdminEvent` payloads (including pause/unpause idempotency and tracking previous admin on `accept_admin` completion) ([`contracts/amm_pool/src/events.rs`](contracts/amm_pool/src/events.rs), [`contracts/amm_pool/src/lib.rs`](contracts/amm_pool/src/lib.rs) — `accept_admin`, `issues/backlog/04-include-the-previous-admin-in-the-admin-transfer-comple.md`, `issues/backlog/06-test-pause-unpause-idempotency-and-event-emission.md`).
- [x] Verify storage partitioning across instance (`PoolInfo`, `Admin`, `FeeRate`, `PendingAdmin`, `Paused`), persistent (`LiquidityProvider`), and temporary (`ReentrancyLock`) tiers, plus pruning on zero LP balance ([`contracts/amm_pool/src/storage.rs`](contracts/amm_pool/src/storage.rs), [`contracts/amm_pool/src/types.rs`](contracts/amm_pool/src/types.rs), [`contracts/amm_pool/src/test.rs`](contracts/amm_pool/src/test.rs) — `test_storage_placement_and_ttl_extension`, `test_remove_liquidity_partial_full_and_after_swaps`).
- [x] Confirm `get_swap_quote` remains read-only and does not extend instance TTL ([`contracts/amm_pool/src/lib.rs`](contracts/amm_pool/src/lib.rs), [`contracts/amm_pool/src/test.rs`](contracts/amm_pool/src/test.rs) — `test_get_swap_quote_errors_and_does_not_modify_state_or_extend_ttl`).
- [ ] Document `PoolDataKey` storage layout and TTL constants (`INSTANCE_TTL_THRESHOLD`, `INSTANCE_TTL_EXTEND_TO`, `PERSISTENT_TTL_THRESHOLD`, `PERSISTENT_TTL_EXTEND_TO`) in `ARCHITECTURE.md` ([`contracts/amm_pool/src/storage.rs`](contracts/amm_pool/src/storage.rs), `ARCHITECTURE.md`, `issues/backlog/24-document-the-storage-layout-and-ttl-parameters.md`).
- [x] Confirm pause blocks `add_liquidity` and `swap_exact_tokens_for_tokens` with `Paused`, keeps `remove_liquidity` active, and requires admin auth on `pause`/`unpause` ([`contracts/amm_pool/src/lib.rs`](contracts/amm_pool/src/lib.rs), [`contracts/amm_pool/src/test.rs`](contracts/amm_pool/src/test.rs) — `test_pause_requires_admin_auth`, `test_unpause_requires_admin_auth`, `test_pause_blocks_adds_and_swaps_but_allows_withdrawals`).
- [x] Confirm two-step admin transfer clears `PendingAdmin` on `accept_admin`, supports overwrite/self-recovery, and rejects unauthorized callers and `PendingAdminNotSet` ([`contracts/amm_pool/src/lib.rs`](contracts/amm_pool/src/lib.rs), [`contracts/amm_pool/src/test.rs`](contracts/amm_pool/src/test.rs) — `test_get_pending_admin_reflects_overwrite`, `test_get_pending_admin_cleared_after_accept`, [`docs/API_REFERENCE.md`](docs/API_REFERENCE.md)).
- [ ] Add tests and a design note covering two-step admin transfer edge cases (proposing self, overwriting pending admin, accepting twice, old admin acting post-transfer) ([`contracts/amm_pool/src/lib.rs`](contracts/amm_pool/src/lib.rs), [`contracts/amm_pool/src/test.rs`](contracts/amm_pool/src/test.rs), `issues/backlog/05-test-and-decide-the-edge-cases-of-the-two-step-admin-tr.md`).

## Refactors and operational changes

- [x] Align CI Rust toolchain, Linux test command, Wasm target, coverage artifact, `cargo-audit`, and `cargo-deny` (`.github/workflows/ci.yml`, `rust-toolchain.toml`, `deny.toml`).
- [x] Add `.gitattributes`, Dependabot configuration, and a dependency policy (`.gitattributes`, `.github/dependabot.yml`, `deny.toml`).
- [x] Make Testnet scripts environment-configured, avoid sourcing `.env`, and prevent ordinary repeated demo submissions (`scripts/deploy-testnet.sh`, `scripts/interact-testnet.sh`, `scripts/demo-testnet.sh`).
- [x] Keep deployment IDs and initialization/demo markers under ignored `target/` (`.gitignore`, `scripts/deploy-testnet.sh`).
- [ ] Verify `stellar-cli` behavior with a real Testnet account before using the scripts (`scripts/deploy-testnet.sh`, `scripts/demo-testnet.sh`).

## Documentation and repository quality

- [x] Update README quick start, commands, limitations, roadmap, architecture diagram, and TODO deployment data (`README.md`, `ROADMAP.md`, `ARCHITECTURE.md`).
- [x] Add a threat model with source-level test mappings and responsible disclosure contact (`SECURITY.md`, `AUDIT.md`).
- [x] Rename the status description to “internal review”; this is not an independent audit (`README.md`, `AUDIT.md`).
- [x] Prepare the `v0.1.0` changelog entry without claiming release completion (`CHANGELOG.md`).
- [x] Add branch-protection recommendations and repository topic suggestions (`docs/BRANCH_PROTECTION.md`, `README.md`).
- [x] Keep `docs/API_REFERENCE.md` aligned with `#[contractimpl]` entrypoints and `ContractError` discriminants ([`docs/API_REFERENCE.md`](docs/API_REFERENCE.md), [`contracts/amm_pool/src/errors.rs`](contracts/amm_pool/src/errors.rs) — `discriminant_tests::error_discriminants_are_stable`, [`scripts/check-api-reference.py`](scripts/check-api-reference.py)).

Suggested repository topics: `soroban`, `stellar`, `amm`, `defi`, `rust`.

## Validation and items still TODO

- [x] `cargo fmt --all -- --check` (local pass).
- [x] `cargo clippy --workspace --all-targets --locked -- -D warnings` (local pass).
- [x] `cargo test --workspace --locked` (local pass: 27 unit and 3 integration tests; benchmark is run separately).
- [x] `cargo build --target wasm32-unknown-unknown --release --locked` (local pass).
- [x] Run local coverage (96.59% regions, 98.72% lines); keep the README coverage value TODO until the exact CI output is available.
- [x] Scoped `cargo audit` and `cargo deny` pass for the production Wasm graph. CI ignores only RUSTSEC-2026-0387 with the testutils-only graph justification in `SECURITY.md`; full-lock native testutils findings remain documented. Audit still reports unmaintained `adler`, `chrono`, and `paste`; deny warns about duplicate transitive versions.
- [x] Record one native CPU-budget measurement per AMM entrypoint in `docs/BENCHMARKS.md` (`docs/BENCHMARKS.md`, `contracts/amm_pool/tests/benchmark.rs`).
- [ ] Measure Wasm ledger reads/writes via Soroban simulation; native SDK 21 testutils do not expose per-invocation footprint counts (`TODO`).
- [ ] Testnet contract IDs, transaction hashes, and demo transcript (`TODO`, `deployments.json`).
- [ ] Confirm deployed-instance upgrade authority and decide whether a separate upgrade mechanism is needed (`TODO`, `docs/SAFE_RECOVERY.md`, `docs/UPGRADE_VERIFICATION.md`).
- [ ] Configure branch protection to require CI and one review; repository settings are outside this checkout (`docs/BRANCH_PROTECTION.md`).
- [x] Scan repository files and available Git history for Stellar secret/key patterns and non-template `.env` files; no matches found.

## Grant-review follow-up

- [ ] Run `scripts/demo-testnet.sh` with a funded test account and supported tokens (`scripts/demo-testnet.sh`).
- [ ] Replace TODO values in `deployments.json` only with verified deployment output (`deployments.json`).
- [ ] Record the demo transaction hashes and transcript after the Testnet run (`issues/01-testnet-deployment-record.md`).
- [ ] Review and post the drafts under `issues/`; they are not published GitHub issues (`issues/PROJECT_BOARD.md`).
- [ ] Create the planned Projects board using `issues/PROJECT_BOARD.md`.
- [ ] Enable required branch protection and verify the CI check names after workflows run (`docs/BRANCH_PROTECTION.md`).
- [ ] Set the suggested repository topics: `soroban`, `stellar`, `amm`, `defi`, `rust`.
- [ ] Enable GitHub Pages with GitHub Actions as the deployment source (`docs/PAGES_DEPLOYMENT.md`).
- [ ] Merge the readiness changes to `main` before publishing a `v0.1.0` release (`CHANGELOG.md`).
- [ ] Verify owner/team, release, and security workflow behavior in GitHub settings (`.github/workflows/release-please.yml`, `.github/workflows/codeql.yml`).

The local native coverage and CPU-budget measurements are not CI coverage, Wasm instruction counts, deployment data, or external audit results.
