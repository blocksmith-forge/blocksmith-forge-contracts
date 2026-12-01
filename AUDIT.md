# Smart Contract & Repository Audit

## 1. Executive Summary & Scope

This audit covers the current snapshot of `blocksmith-forge-contracts-main` (`Cargo.toml`, `contracts/amm_pool/Cargo.toml`, `contracts/amm_pool/src/lib.rs`, `.gitignore`, and `README.md`). It makes no assumptions about external deployments or off-chain services not present in the repository.

- **Stack**: Rust (`edition = "2021"`), Stellar Soroban smart contracts (`soroban-sdk = "21.0.0"`).
- **Build System**: Cargo workspace (`Cargo.toml`) with one contract crate (`contracts/amm_pool`, compiled as `cdylib` and `rlib`).
- **Tests**: None (`0` unit, integration, auth, or property tests).
- **Build Status**: **Fails to compile** due to an invalid `soroban_sdk::event!` macro import/usage that does not exist in `soroban-sdk` 21.x.

## 2. Project Summary & Architecture

`amm_pool` implements a constant-product Automated Market Maker (AMM) liquidity pool (`x * y = k`) on Stellar Soroban:

- **Contract**: `AMMPool` (`contracts/amm_pool/src/lib.rs`).
- **Storage (`PoolDataKey`)**:
  - `PoolInfo`: stores `token_a`, `token_b`, `reserve_a`, `reserve_b`, `total_liquidity`, `lp_token_supply` in Soroban `instance()` storage.
  - `Admin`: stores administrator `Address` in `instance()` storage.
  - `FeeRate`: stores swap fee in basis points (`u32`, default `30` bps, max `1_000` bps) in `instance()` storage.
  - `LiquidityProvider(Address)`: stores per-provider `LiquidityPosition { amount, lp_token_balance }` (currently in `instance()` storage).
- **Public Entrypoints**:
  - `initialize(env, token_a, token_b, admin) -> Result<(), ContractError>`
  - `set_fee_rate(env, admin, fee_rate) -> Result<(), ContractError>`
  - `get_fee_rate(env) -> u32`
  - `get_admin(env) -> Result<Address, ContractError>`
  - `add_liquidity(env, provider, amount_a, amount_b) -> Result<i128, ContractError>`
  - `remove_liquidity(env, provider, lp_token_amount) -> Result<(i128, i128), ContractError>`
  - `swap_exact_tokens_for_tokens(env, trader, token_in, amount_in, amount_out_min) -> Result<i128, ContractError>`
  - `get_pool_info(env) -> Result<PoolInfo, ContractError>`
  - `get_liquidity_position(env, provider) -> LiquidityPosition`
- **Token Transfers**: Uses `soroban_sdk::token::TokenClient` for transferring `token_a` and `token_b` into and out of `env.current_contract_address()`. LP ownership is tracked internally in contract storage rather than via a separate SAC/SEP-41 LP token contract.

## 3. Findings (Ranked by Severity)

### Critical

1. **Contract Fails to Compile (`soroban_sdk::event!` does not exist in `soroban-sdk` 21.x)**
   - **Location**: `contracts/amm_pool/src/lib.rs` lines 5, 261, 344, 451.
   - **Details**: The contract imports `soroban_sdk::event` and calls `event!(env, LiquidityEvent { ... })` / `event!(env, SwapEvent { ... })`. In `soroban-sdk` 21.7.7, events are published via `env.events().publish(topics, data)`. The crate cannot be compiled, tested, or deployed in its current state.

2. **Permanent Funds Lock (`ArithmeticOverflow`) in `remove_liquidity` After Swaps**
   - **Location**: `contracts/amm_pool/src/lib.rs` lines 241–242, 255–256, 318–319, 326–329.
   - **Details**: `add_liquidity` adds `amount_a + amount_b` into `pool_info.total_liquidity` and `position.amount`, but `swap_exact_tokens_for_tokens` changes `reserve_a` and `reserve_b` without updating `total_liquidity` or `position.amount`. Whenever swaps cause the withdrawable `amount_a + amount_b` to exceed the provider's recorded `position.amount` (or `pool_info.total_liquidity`)—which happens whenever net swap inflows/fees or asymmetric price movements increase `reserve_a + reserve_b`—`checked_sub(position.amount, amount_a + amount_b)` returns `ContractError::ArithmeticOverflow`, permanently locking LP withdrawals.

3. **Broken `MINIMUM_LIQUIDITY` Lock Accounting in `add_liquidity`**
   - **Location**: `contracts/amm_pool/src/lib.rs` lines 201–211, 243.
   - **Details**: On initial deposit (`lp_token_supply == 0`), the contract computes `lp_tokens = liquidity - MINIMUM_LIQUIDITY` (line 210), intending to permanently lock `MINIMUM_LIQUIDITY` (`1_000`) shares. However, line 243 sets `pool_info.lp_token_supply = checked_add(pool_info.lp_token_supply, lp_tokens)?`, omitting `MINIMUM_LIQUIDITY` from `lp_token_supply`. As a result:
     - The first LP can withdraw 100% of both reserves (resetting `lp_token_supply` to `0`), defeating the minimum liquidity lock and enabling repeated empty-pool share-inflation attacks.
     - While `liquidity` is close to `MINIMUM_LIQUIDITY`, `lp_token_supply` is drastically smaller than `sqrt(reserve_a * reserve_b)`, distorting subsequent share calculations.

### High

4. **Unbounded `instance()` Storage Growth DoS for `LiquidityProvider` Positions**
   - **Location**: `contracts/amm_pool/src/lib.rs` lines 246–259, 295–330, 480–487.
   - **Details**: Every provider's `LiquidityPosition` is stored under `env.storage().instance()`. In Soroban, all `instance()` entries are serialized inside a single ledger entry loaded on every contract invocation and bounded by network entry-size/footprint limits. As the number of unique LPs grows, the contract will hit ledger entry limits and brick the entire pool. Per-user entries belong in `env.storage().persistent()` with per-entry `extend_ttl`.

5. **Exact-Ratio Equality (`validate_pool_ratio`) Causes Deposit DoS After Swaps**
   - **Location**: `contracts/amm_pool/src/lib.rs` lines 215–220, 499–510.
   - **Details**: `validate_pool_ratio` requires `amount_a * reserve_b == amount_b * reserve_a` strictly. After swaps, `reserve_a` and `reserve_b` are almost always coprime (`gcd == 1`), meaning virtually no normal deposit amounts satisfy exact integer cross-multiplication. Almost all subsequent `add_liquidity` calls will fail with `ContractError::InvalidPoolRatio`.

6. **Checks-Effects-Interactions (CEI) Violation / Reentrancy Risk**
   - **Location**: `contracts/amm_pool/src/lib.rs` lines 228–244 (`add_liquidity`) and lines 427–449 (`swap_exact_tokens_for_tokens`).
   - **Details**: Both functions invoke external `TokenClient::transfer` calls *before* updating `PoolInfo` reserves and `LiquidityPosition` state in storage. If either token is a custom Soroban contract that invokes a callback into `AMMPool`, it can observe stale reserves and exploit price/share accounting. State mutations (or a reentrancy lock) should happen before external token calls.

7. **Zero-Fee Micro-Swap Truncation in `swap_exact_tokens_for_tokens`**
   - **Location**: `contracts/amm_pool/src/lib.rs` lines 407–415.
   - **Details**: `fee = checked_div(checked_mul(amount_in, fee_rate as i128)?, BPS_DENOMINATOR)?` truncates `fee` to `0` whenever `amount_in * fee_rate < 10_000` (e.g., `amount_in < 334` at `30` bps), allowing zero-fee micro-swaps. Using the standard Uniswap v2 formulation (`amount_in_with_fee = amount_in * (BPS_DENOMINATOR - fee_rate)`, `numerator = output_reserve * amount_in_with_fee`, `denominator = input_reserve * BPS_DENOMINATOR + amount_in_with_fee`) eliminates fee truncation while preserving `k` monotonicity.

### Medium

8. **Missing Administrative Events (`initialize`, `set_fee_rate`)**
   - `initialize` and `set_fee_rate` modify critical pool configuration without emitting events, limiting off-chain observability and auditability.

9. **Read-Only Getters Mutate TTL & Inconsistent Uninitialized Behavior**
   - `get_fee_rate`, `get_admin`, `get_pool_info`, and `get_liquidity_position` call `extend_instance_ttl(&env)`, forcing write-footprint TTL extensions on read queries.
   - `get_fee_rate` returns `DEFAULT_FEE_BPS` when uninitialized instead of returning `Result<u32, ContractError>` (`NotInitialized`).

10. **Single-Step Admin Without Rotation or Two-Step Transfer**
    - `Admin` is set once in `initialize` and cannot be rotated or renounced. Compromise or loss of the admin key permanently affects `set_fee_rate`. (Requires explicit product decision before adding new public entrypoints.)

11. **Incomplete Token Address Validation**
    - `initialize` checks `token_a == token_b`, but does not enforce canonical ordering or verify contract compatibility; separate pools for `(A, B)` and `(B, A)` can exist without canonical pairing.

12. **Cargo Workspace Warnings & Unpinned Lockfile**
    - `Cargo.toml` declares unused `soroban-sdk-macros` and `soroban-spec` workspace dependencies, causing `cargo` warnings.
    - `.gitignore` excludes `Cargo.lock` despite `Cargo.lock` being required for deterministic contract builds.
    - No `rust-toolchain.toml` pins the compiler toolchain.

### Low

13. **Misleading Data Model Fields (`PoolInfo.total_liquidity`, `LiquidityPosition.amount`)**
    - Summing raw `amount_a + amount_b` mixes two distinct token units/decimals and has no economic meaning once swaps occur.

14. **Unused Error Variant / Error Naming Clarity**
    - `InvalidOutput` vs `AmountOutTooSmall` and `InsufficientLiquidity` in `swap_exact_tokens_for_tokens` (line 410 returns `InsufficientLiquidity` when `amount_in_with_fee <= 0`, which is an input-amount issue rather than pool liquidity).

15. **Incomplete Rustdoc Coverage**
    - Struct fields, enum variants, error cases, authorization preconditions, storage TTL behavior, and emitted event schemas lack full rustdoc documentation.

## 4. Missing Tests

- **Unit tests**: None for `initialize`, `set_fee_rate`, `get_fee_rate`, `get_admin`, `add_liquidity`, `remove_liquidity`, `swap_exact_tokens_for_tokens`, `get_pool_info`, `get_liquidity_position`.
- **Auth / Permission tests**: None verifying `require_auth` failures or non-admin rejections.
- **Edge-case & Failure tests**: None for double initialization, identical token pair, zero/negative amounts, fee > `MAX_FEE_BPS`, slippage failure, invalid token, empty reserves, partial/full withdrawals, arithmetic overflow boundaries, or dust deposits.
- **Event & TTL tests**: None asserting emitted event topics/payloads or Soroban `persistent()` / `instance()` TTL extensions.
- **Property / Fuzz tests**: None checking core AMM invariants (`k_after >= k_before`, LP share conservation, reserve == contract token balance).
- **Integration test**: None covering the end-to-end lifecycle (deploy tokens + pool -> initialize -> multi-LP deposits -> swaps -> fee update -> withdrawals).

## 5. Documentation, DevEx & Operational Gaps

- **Missing `LICENSE` file**: `Cargo.toml` declares `license = "MIT"`, but no `LICENSE` file exists.
- **Missing Docs**: No `ARCHITECTURE.md`, `SECURITY.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `CODE_OF_CONDUCT.md`, or `docs/` API reference.
- **Missing Templates**: No `.github/ISSUE_TEMPLATE/*` or `.github/PULL_REQUEST_TEMPLATE.md`.
- **Missing CI / Security Automation**: No `.github/workflows/` for build, `cargo fmt`, `cargo clippy`, tests, coverage (`cargo llvm-cov`), or dependency audit (`cargo audit`).
- **Missing Deployment Tooling**: No `.env.example`, `Makefile` / `justfile`, or testnet deployment & interaction scripts.
- **Stale / Inaccurate `README.md`**:
  - `initialize` CLI example omits the required `admin` parameter.
  - Claims "0.3% trading fee to prevent sandwich attacks" (fees do not prevent sandwich/MEV attacks).
  - Claims "All functions require proper authentication" (view functions do not).
  - References separate LP token / rewards mechanics that do not exist in the contract.
  - Missing architecture diagram (Mermaid), quick-start summary, coverage badge, CI badge, deployed testnet addresses (`TODO`), and roadmap.
- **Repository Hygiene**: Project files reside inside a nested `blocksmith-forge-contracts-main/blocksmith-forge-contracts-main/` directory without an initialized `.git` repository.

## 6. Recommended Remediation Plan

1. Clarify behavior decisions that affect ABI/semantics (`add_liquidity` ratio adjustment vs strict equality, `MINIMUM_LIQUIDITY` lock in `lp_token_supply`, directory layout).
2. Fix compilation (`env.events().publish`), move `LiquidityProvider` to `persistent()` storage with TTL management, fix `remove_liquidity` accounting underflow, enforce CEI / reentrancy safety, fix fee math and `MINIMUM_LIQUIDITY`, and clean up Cargo warnings + rustdoc.
3. Add comprehensive unit, failure, auth, event, TTL, property/fuzz, and full-flow integration tests, and measure coverage.
4. Add CI workflows, dependency audit, toolchain config, `LICENSE`, scripts, `justfile`/`Makefile`, `.env.example`, and complete documentation suite.
