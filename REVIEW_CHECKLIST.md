# Review Checklist

This checklist summarizes all engineering improvements completed in `blocksmith-forge-contracts-main` and lists the remaining manual inputs required before submitting for technical or grant review.

## 1. Summary of Changes

### Security & Contract Fixes (`contracts/amm_pool/src/`)
- **Compilation & Event Emission** (`events.rs`, `lib.rs`): Replaced non-existent `soroban_sdk::event!` calls with `env.events().publish(...)` and added `init` (`InitializedEvent`) and `fee_upd` (`FeeRateUpdatedEvent`) events alongside `liq_add`, `liq_rem`, and `swap`.
- **Liquidity Withdrawal Lock Fix** (`lib.rs`, `math.rs`): Fixed `remove_liquidity` underflow after swaps by scaling `pool_info.total_liquidity` and `position.amount` proportionally to burned LP shares instead of subtracting `amount_a + amount_b`.
- **`MINIMUM_LIQUIDITY` Accounting Fix** (`math.rs`): Included permanently locked `MINIMUM_LIQUIDITY` (`1_000`) shares in `pool_info.lp_token_supply` on initial deposit so the pool cannot be drained back to zero supply.
- **Ratio-Matched Deposits** (`math.rs`, `lib.rs`): Updated `add_liquidity` (preserving its 4-argument ABI) to compute optimal ratio-matched token amounts `(used_a, used_b)` up to `(amount_a, amount_b)` so deposits work cleanly after swaps skew reserves.
- **Soroban Storage Hygiene** (`storage.rs`, `types.rs`): Moved `PoolDataKey::LiquidityProvider(Address)` from `Instance` to `Persistent` storage (with `extend_ttl` and pruning on zero balance) to prevent unbounded instance-entry growth.
- **Reentrancy & CEI** (`lib.rs`, `storage.rs`): Enforced Checks-Effects-Interactions (updating storage before `TokenClient::transfer`) and added a `Temporary` storage `ReentrancyLock` returning `ContractError::Reentrancy` (`19`).
- **Exact Swap Fee Math** (`math.rs`): Replaced truncating fee subtraction with standard Uniswap v2 basis-point scaling (`amount_in * (10_000 - fee_rate)`).
- **Modularization & Rustdoc**: Split contract logic into `errors.rs`, `events.rs`, `math.rs`, `storage.rs`, `types.rs`, and `lib.rs` with rustdoc comments on all public items.

### Testing (`contracts/amm_pool/src/test.rs`, `contracts/amm_pool/tests/integration.rs`)
- **18 unit tests**: Covers initialization, double-init, identical token pairs, admin authorization, fee rate bounds/events, optimal deposit matching, coprime post-swap deposits, partial/full/post-swap withdrawals, swaps in both directions, slippage failure, storage placement/TTL, Soroban reentrancy protection, and checked math edge cases.
- **2 integration & property tests**: End-to-end multi-actor lifecycle test and 200-step randomized invariant fuzz test verifying `reserve == balance`, `k` monotonicity, LP supply conservation, and global token conservation.

### DevEx, CI & Documentation
- **CI (`.github/workflows/ci.yml`)**: Automated `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --locked`, `wasm32-unknown-unknown` release build, `cargo-llvm-cov`, and `cargo-audit`.
- **Reproducibility & Tooling**: Added `rust-toolchain.toml` (`1.100.1`), pinned `soroban-sdk = "=21.7.7"` in `Cargo.toml` and tracked `Cargo.lock`, added `LICENSE` (MIT), updated `.gitignore`, `.env.example`, `Makefile`, `justfile`, `scripts/deploy-testnet.sh`, and `scripts/interact-testnet.sh`.
- **Docs & Templates**: Updated `AUDIT.md` and `README.md`, and added `ARCHITECTURE.md`, `SECURITY.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `CODE_OF_CONDUCT.md`, `docs/API_REFERENCE.md`, `.github/ISSUE_TEMPLATE/*`, and `.github/PULL_REQUEST_TEMPLATE.md`.

## 2. Local Verification Results

- `cargo fmt --all -- --check`: **Passed**
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: **Passed** (`0` warnings)
- `cargo test --workspace --locked`: **Passed** (`18` unit tests + `2` integration/property tests = `20` passed, `0` failed)
- `cargo build --target wasm32-unknown-unknown --release --locked`: **Passed** (`amm_pool.wasm`, `38,118` bytes)
- `cargo llvm-cov` & `cargo audit`: **Not run locally** (`x86_64-pc-windows-gnu` toolchain lacks `profiler_builtins`, and `cargo-audit` / `stellar-cli` are not installed on this Windows host; both are configured in `.github/workflows/ci.yml`).

## 3. Manual Items Requiring Your Input (`TODO`)

- [ ] **Push to GitHub & verify CI**: Push `main` to `blocksmith-forge/blocksmith-forge-Contracts` and verify all 6 CI jobs pass (`fmt`, `lint`, `test`, `build`, `coverage`, `audit`).
- [ ] **Record Coverage Badge**: Copy the exact coverage percentage from the GitHub Actions `Coverage` job output into `README.md`.
- [ ] **Deploy to Stellar Testnet**: Install `stellar-cli`, configure `.env` from `.env.example`, run `./scripts/deploy-testnet.sh`, and record the deployed `AMMPool`, `Token A`, and `Token B` contract addresses in `README.md`.
- [ ] **Team / Grant Application Details**: Add demo video/UI links, team member bios, and grant milestone details if required by the reviewing organization.
- [ ] **Repository Nesting Check**: Note that the project files and `.git` repository currently reside inside `blocksmith-forge-contracts-main/blocksmith-forge-contracts-main/` (matching the extracted archive structure); move up one directory or push directly from the inner directory when publishing to GitHub.
