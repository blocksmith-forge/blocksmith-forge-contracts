# Blocksmith-Forge Contracts

**Constant-product Automated Market Maker (`x * y = k`) smart contract suite built for Stellar Soroban.**

[![CI](https://github.com/blocksmith-forge/blocksmith-forge-Contracts/actions/workflows/ci.yml/badge.svg)](https://github.com/blocksmith-forge/blocksmith-forge-Contracts/actions/workflows/ci.yml)
![Coverage](https://img.shields.io/badge/coverage-TODO%20(CI%20cargo--llvm--cov)-lightgrey)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

---

## Problem & Solution

- **Problem**: Token pairs on Stellar Soroban need deterministic, non-custodial liquidity pools with checked fixed-point arithmetic, proper Stellar Asset Contract (SAC) token transfers, bounded ledger storage growth, and explicit slippage/reentrancy protections.
- **Solution**: `amm_pool` provides a single-contract constant-product AMM (`x * y = k`) with `TokenClient` custody, optimal ratio-matched liquidity deposits, permanent `MINIMUM_LIQUIDITY` locking, persistent per-provider storage with TTL extension, configurable basis-point fees accruing to LPs, and typed `ContractError` reporting.

## Architecture

```mermaid
flowchart LR
    Trader["Trader / LP"] -->|"add_liquidity / remove_liquidity / swap"| Pool["AMMPool Contract"]
    Admin["Pool Admin"] -->|"initialize / set_fee_rate"| Pool
    Pool -->|"TokenClient::transfer"| TokenA["Token A (SAC / SEP-41)"]
    Pool -->|"TokenClient::transfer"| TokenB["Token B (SAC / SEP-41)"]
    Pool -->|"PoolInfo, Admin, FeeRate"| Instance[("Soroban Instance Storage")]
    Pool -->|"LiquidityProvider(Address)"| Persistent[("Soroban Persistent Storage")]
    Pool -->|"ReentrancyLock"| Temp[("Soroban Temporary Storage")]
```

See [ARCHITECTURE.md](ARCHITECTURE.md) for module layout, mathematical invariants, and storage lifecycle details.

## Features

- **Constant-Product Swaps**: `swap_exact_tokens_for_tokens` with exact basis-point fee scaling (`0.30%` default, capped at `10.00%`) and `amount_out_min` slippage protection.
- **Ratio-Matched Deposits**: `add_liquidity` automatically computes optimal matched token amounts up to the provider's `(amount_a, amount_b)` budget and locks `MINIMUM_LIQUIDITY` (`1_000`) on pool creation.
- **Pro-Rata Withdrawals**: `remove_liquidity` burns LP shares and returns proportional reserves without underflowing after swaps.
- **Soroban Storage Hygiene**: Pool config resides in `instance()` storage while per-provider `LiquidityPosition` entries live in `persistent()` storage (and are pruned on full exit) with automatic TTL extensions.
- **Defense-in-Depth Safety**: Strict Checks-Effects-Interactions (CEI) ordering, temporary-storage reentrancy guard, checked `i128` arithmetic, and typed `ContractError` variants (`1..=19`).
- **Observable Events**: Emits `init`, `fee_upd`, `liq_add`, `liq_rem`, and `swap` Soroban contract events.

## Quick Start

Clone, build, test, and deploy to Stellar Testnet in 4 commands:

```bash
git clone https://github.com/blocksmith-forge/blocksmith-forge-Contracts.git && cd blocksmith-forge-Contracts
cargo test --workspace --locked
cargo build --target wasm32-unknown-unknown --release --locked
cp .env.example .env && ./scripts/deploy-testnet.sh
```

> Convenience targets are also available via `just check` or `make check`.

## Usage Examples

### Initialize a Pool

```bash
stellar contract invoke \
  --id "$POOL_CONTRACT_ID" \
  --source deployer \
  --network testnet \
  -- \
  initialize \
  --token_a "$TOKEN_A_ADDRESS" \
  --token_b "$TOKEN_B_ADDRESS" \
  --admin "$ADMIN_ADDRESS"
```

### Add Liquidity, Swap, and Remove Liquidity

```bash
# Add liquidity (returns LP shares minted)
stellar contract invoke --id "$POOL_CONTRACT_ID" --source deployer --network testnet -- \
  add_liquidity --provider "$ADMIN_ADDRESS" --amount_a 100000 --amount_b 100000

# Swap exact input tokens with slippage protection
stellar contract invoke --id "$POOL_CONTRACT_ID" --source deployer --network testnet -- \
  swap_exact_tokens_for_tokens \
  --trader "$ADMIN_ADDRESS" \
  --token_in "$TOKEN_A_ADDRESS" \
  --amount_in 1000 \
  --amount_out_min 950

# Query pool state
stellar contract invoke --id "$POOL_CONTRACT_ID" --source deployer --network testnet -- \
  get_pool_info

# Burn LP shares and withdraw underlying tokens
stellar contract invoke --id "$POOL_CONTRACT_ID" --source deployer --network testnet -- \
  remove_liquidity --provider "$ADMIN_ADDRESS" --lp_token_amount 50000
```

See [docs/API_REFERENCE.md](docs/API_REFERENCE.md) for the full contract specification and [scripts/interact-testnet.sh](scripts/interact-testnet.sh) for an executable walkthrough.

## Deployed Testnet Contract Addresses

| Component | Network | Contract Address | Notes |
| --- | --- | --- | --- |
| `AMMPool` | Stellar Testnet | `TODO` | Deploy via `./scripts/deploy-testnet.sh` |
| Token A (SAC) | Stellar Testnet | `TODO` | Set `TOKEN_A_ADDRESS` in `.env` |
| Token B (SAC) | Stellar Testnet | `TODO` | Set `TOKEN_B_ADDRESS` in `.env` |

## Test Coverage

- **Local Test Suite**: 20 tests passing (`18` unit/auth/event/reentrancy tests in `contracts/amm_pool/src/test.rs` + `2` full-flow integration & 200-step randomized property-invariant tests in `contracts/amm_pool/tests/integration.rs`).
- **Line/Region Coverage**: `TODO` — run `cargo llvm-cov --workspace --locked --summary-only` on Linux/CI (or MSVC Windows with Build Tools) to populate the exact percentage from the `Coverage` CI job.

## Roadmap

- [x] Fix compilation, token custody, `MINIMUM_LIQUIDITY` locking, persistent storage TTLs, and checked arithmetic
- [x] Add comprehensive unit, auth, reentrancy, integration, and property tests
- [x] Add CI pipeline (`fmt`, `clippy`, `test`, `wasm32`, `cargo-llvm-cov`, `cargo-audit`)
- [ ] Deploy verified reference pool on Stellar Testnet and record addresses
- [ ] Evaluate factory contract and two-step admin transfer for multi-pool governance
- [ ] External third-party security review prior to Mainnet deployment

## Documentation & Governance

- [Architecture](ARCHITECTURE.md)
- [Contract API Reference](docs/API_REFERENCE.md)
- [Security Policy & Threat Model](SECURITY.md)
- [Internal Audit Report](AUDIT.md)
- [Contributing Guide](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Changelog](CHANGELOG.md)

## License

Licensed under the [MIT License](LICENSE).
