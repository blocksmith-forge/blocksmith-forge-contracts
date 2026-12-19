# Blocksmith-Forge Contracts

**Constant-product Automated Market Maker (`x * y = k`) smart contract suite built for Stellar Soroban.**

[![CI](https://github.com/blocksmith-forge/blocksmith-forge-contracts/actions/workflows/ci.yml/badge.svg)](https://github.com/blocksmith-forge/blocksmith-forge-contracts/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/blocksmith-forge/blocksmith-forge-contracts?include_prereleases)](https://github.com/blocksmith-forge/blocksmith-forge-contracts/releases)
![Coverage](https://img.shields.io/badge/coverage-TODO%20(CI%20cargo--llvm--cov)-lightgrey)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

---

## Problem & Solution

- **Problem**: Token pairs on Stellar Soroban need deterministic, non-custodial liquidity pools with checked integer arithmetic, standard token transfers, bounded ledger storage growth, and explicit transaction limits.
- **Solution**: `amm_pool` provides a single-contract constant-product AMM (`x * y = k`) with `TokenClient` custody, optimal ratio-matched liquidity deposits, permanent `MINIMUM_LIQUIDITY` locking, persistent per-provider storage with TTL extension, configurable basis-point fees accruing to LPs, and typed `ContractError` reporting.

## Architecture

```mermaid
flowchart LR
    Trader["Trader / LP"] -->|"add_liquidity / remove_liquidity / swap"| Pool["AMMPool Contract"]
    Admin["Pool Admin"] -->|"fees / two-step transfer / pause"| Pool
    Pool -->|"TokenClient::transfer"| TokenA["Token A (SAC / SEP-41)"]
    Pool -->|"TokenClient::transfer"| TokenB["Token B (SAC / SEP-41)"]
    Pool -->|"PoolInfo, Admin, FeeRate, PendingAdmin, Paused"| Instance[("Soroban Instance Storage")]
    Pool -->|"LiquidityProvider(Address)"| Persistent[("Soroban Persistent Storage")]
    Pool -->|"ReentrancyLock"| Temp[("Soroban Temporary Storage")]
```

See [ARCHITECTURE.md](ARCHITECTURE.md) for module layout, mathematical invariants, and storage lifecycle details.

## Features

- **Constant-Product Swaps**: `swap_exact_tokens_for_tokens` with a `0.30%` default fee (capped at `10.00%`), minimum output, and ledger deadline.
- **Ratio-Matched Deposits**: `add_liquidity` takes per-token minimums and a deadline; the first mint locks `MINIMUM_LIQUIDITY` (`1_000`) shares.
- **Pro-Rata Withdrawals**: `remove_liquidity` takes per-token minimums and a deadline. Withdrawals remain available while paused.
- **Admin controls**: Two-step admin transfer, capped fees, and a pause that blocks only swaps and deposits.
- **Soroban Storage Hygiene**: Pool config resides in `instance()` storage while per-provider `LiquidityPosition` entries live in `persistent()` storage (and are pruned on full exit) with automatic TTL extensions.
- **Defense-in-Depth Safety**: Checks-effects-interactions ordering, temporary-storage reentrancy guard, checked `i128` arithmetic, and typed `ContractError` variants (`1..=22`).
- **Observable Events**: Emits initialization, fee, administrator, pause, liquidity, and swap events.

## Quick Start

Clone, test, build, configure, and deploy:

```bash
git clone https://github.com/blocksmith-forge/blocksmith-forge-contracts.git && cd blocksmith-forge-contracts
cargo test --workspace --locked
cargo build --target wasm32-unknown-unknown --release --locked
export STELLAR_ACCOUNT=deployer TOKEN_A_ADDRESS=TODO_TOKEN_A TOKEN_B_ADDRESS=TODO_TOKEN_B ADMIN_ADDRESS=TODO_ADMIN
./scripts/deploy-testnet.sh
```

Configure the `deployer` alias with `stellar keys` before deploying. Scripts read configuration from exported environment variables; they do not source `.env` files or print key material. Convenience targets are also available via `just check` or `make check`.

`./scripts/deploy-testnet.sh` requires `TOKEN_A_ADDRESS`, `TOKEN_B_ADDRESS`, and `ADMIN_ADDRESS` before deploying a new contract and runs `initialize` immediately after deployment. Leaving a freshly deployed contract uninitialized lets anyone front-run `initialize` with attacker-controlled parameters; only set `ALLOW_UNINITIALIZED=true` for an intentional manual-initialization flow, and initialize before sharing the contract ID.

For the complete local create/add/swap/remove lifecycle without network
transactions, run `make demo` (or `just demo`). For a Testnet deployment and
interaction, configure the required account/token/deadline values and use
`make deploy-testnet` followed by `make interact-testnet`, or `just demo-testnet`.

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

### Create, add, swap, and remove

```bash
export POOL_CONTRACT_ID=TODO_POOL LEDGER_DEADLINE=TODO_LEDGER_SEQUENCE

# Add liquidity (returns LP shares minted)
stellar contract invoke --id "$POOL_CONTRACT_ID" --source deployer --network testnet -- \
  add_liquidity --provider "$ADMIN_ADDRESS" --amount_a 100000 --amount_b 100000 \
  --amount_a_min 99000 --amount_b_min 99000 --deadline "$LEDGER_DEADLINE"

# Swap exact input tokens with slippage protection
stellar contract invoke --id "$POOL_CONTRACT_ID" --source deployer --network testnet -- \
  swap_exact_tokens_for_tokens \
  --trader "$ADMIN_ADDRESS" \
  --token_in "$TOKEN_A_ADDRESS" \
  --amount_in 1000 \
  --amount_out_min 950 \
  --deadline "$LEDGER_DEADLINE"

# Query pool state
stellar contract invoke --id "$POOL_CONTRACT_ID" --source deployer --network testnet -- \
  get_pool_info

# Burn LP shares and withdraw underlying tokens
stellar contract invoke --id "$POOL_CONTRACT_ID" --source deployer --network testnet -- \
  remove_liquidity --provider "$ADMIN_ADDRESS" --lp_token_amount 50000 \
  --amount_a_min 1 --amount_b_min 1 --deadline "$LEDGER_DEADLINE"

# Run the repeat-safe interaction script (requires the pool to have liquidity).
./scripts/interact-testnet.sh
```

See [docs/API_REFERENCE.md](docs/API_REFERENCE.md) for exact arguments and [scripts/interact-testnet.sh](scripts/interact-testnet.sh) for the CLI sequence. Use a near-term ledger deadline; the `TODO` values must be supplied by the deployer. Contract IDs, transaction hashes, and provenance fields remain `TODO` until deployment. The
canonical address and provenance record is [deployments.json](deployments.json); see
[docs/DEPLOYMENT_PROVENANCE.md](docs/DEPLOYMENT_PROVENANCE.md) for the provenance
fields, independent rebuild verification steps, and expected limitations.

## Deployed Testnet Contract Addresses

| Component | Network | Contract Address | Notes |
| --- | --- | --- | --- |
| `AMMPool` | Stellar Testnet | `TODO` | Deploy via `./scripts/deploy-testnet.sh` |
| Token A | Stellar Testnet | `TODO` | Set `TOKEN_A_ADDRESS` in the environment |
| Token B | Stellar Testnet | `TODO` | Set `TOKEN_B_ADDRESS` in the environment |
| Deployment transaction | Stellar Testnet | `TODO` | Fill after deployment |

## Test Coverage

- **Test status**: See the latest CI run; the suite includes unit, auth, integration, and deterministic randomized invariant tests.
- **Coverage**: `TODO` — populate only from the `Coverage` CI job output.

## Roadmap

- [x] Fix compilation, token custody, `MINIMUM_LIQUIDITY` locking, persistent storage TTLs, and checked arithmetic
- [x] Add contract safeguards, slippage/deadline guards, governance controls, and invariant tests
- [x] CI checks for formatting, clippy, tests, Wasm, coverage, dependency audit, and dependency policy
- [ ] Testnet demo — deliverable: contract IDs, transaction hashes, and reproducible interaction transcript (`TODO`)
- [ ] Independent security review — deliverable: published scope and findings before Mainnet use (`TODO`)
- [ ] Factory and transferable LP shares — deliverable: design decision and separate implementation (`TODO`)

## Known limitations

- LP shares are internal, non-transferable accounting entries; this is a single-pool contract without a factory.
- Fee-on-transfer, rebasing, and otherwise non-standard token behavior is unsupported.
- No in-contract code-upgrade entrypoint is present. Deployment-level upgrade authority and the deployed instance's configuration have not been independently verified (`TODO`).
- No Testnet deployment, independent security review, or measured coverage result is claimed here.

## Documentation & Governance

- [Architecture](ARCHITECTURE.md)
- [Contract API Reference](docs/API_REFERENCE.md)
- [Benchmarks and measurement TODOs](docs/BENCHMARKS.md)
- [Security Policy & Threat Model](SECURITY.md)
- [Internal Review (not an audit)](AUDIT.md)
- [Contributing Guide](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Changelog](CHANGELOG.md)
- [Roadmap](ROADMAP.md)
- [Support](SUPPORT.md)
- [Documentation site source](docs/index.md) (enable GitHub Pages with GitHub Actions)

## License

Licensed under the [MIT License](LICENSE).

## Related repositories

- [Backend API](https://github.com/blocksmith-forge/blocksmith-forge-Backend)
- [Frontend](https://github.com/blocksmith-forge/blocksmith-forge-Frontend)

## Support and funding

See [SUPPORT.md](SUPPORT.md) for help and contribution guidance. The project
does not currently list a verified funding program or sponsor account (`TODO`);
contributions are welcome through reviewed issues and pull requests.
