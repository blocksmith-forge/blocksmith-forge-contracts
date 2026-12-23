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

- **Constant-Product Swaps**: `swap_exact_tokens_for_tokens` with a `0.30%` default fee (capped at `10.00%`), minimum output, and ledger deadline, plus read-only `get_swap_quote` for off-chain quoting without authorization or state changes.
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

## Querying the current ledger sequence for deadlines

> **Ledger sequence ≠ wall-clock time.** A `deadline` argument is a Soroban ledger sequence number, not a Unix timestamp. On Stellar Testnet a ledger closes roughly every 5–6 seconds, but that rate is not guaranteed. `check_deadline` in `lib.rs` treats equality as valid: a transaction is accepted when `ledger == deadline` and rejected only when `ledger > deadline`.

The commands below are **read-only** (no transaction is submitted). They require `stellar-cli`; the output format and flag names were verified against **stellar-cli 21.x**. Parsing details (JSON field names, flag availability) are version-dependent — check `stellar --version` before scripting against them.

```bash
# Step 1 — read the current ledger sequence (read-only, no transaction submitted)
# Requires stellar-cli 21.x. The --rpc-url value is the public Testnet RPC endpoint.
stellar ledger current \
  --network testnet \
  --output json \
  2>/dev/null | python3 -c "import sys,json; d=json.load(sys.stdin); print(d['sequence'])"
```

If `stellar ledger current` is not available in your installed version, use the network info call instead:

```bash
# Alternative (stellar-cli 20.x and earlier, or when 'ledger' subcommand is absent)
stellar network info --network testnet --output json \
  | python3 -c "import sys,json; d=json.load(sys.stdin); print(d['ledger_sequence'])"
```

```bash
# Step 2 — derive a near-term deadline (~10 minutes at ~5 s/ledger ≈ 120 ledgers)
# Replace 1234567 with the sequence number printed above.
CURRENT_LEDGER=1234567
LEDGER_DEADLINE=$(( CURRENT_LEDGER + 120 ))
echo "LEDGER_DEADLINE=$LEDGER_DEADLINE"
export LEDGER_DEADLINE
```

```bash
# Step 3 — use the deadline in a contract call (example: add_liquidity)
stellar contract invoke \
  --id "$POOL_CONTRACT_ID" \
  --source deployer \
  --network testnet \
  -- \
  add_liquidity \
  --provider "$ADMIN_ADDRESS" \
  --amount_a 100000 \
  --amount_b 100000 \
  --amount_a_min 99000 \
  --amount_b_min 99000 \
  --deadline "$LEDGER_DEADLINE"
```

> **Do not use `u32::MAX` (4294967295) as a deadline on a live network.** It disables the time-bound protection entirely. Always derive a near-term sequence number as shown above.

`interact-testnet.sh` reads `LEDGER_DEADLINE` from the environment and validates that it is a plain decimal number; set it before running the script.

## Testnet Deployment and Reproducible Interaction Transcript

**Status: Not yet deployed or verified.** The repository does not currently claim a live Testnet deployment. The structured evidence record in [`deployments.json`](deployments.json) is an explicit pre-deployment template: its `TODO` values and `not_run` operation states must be replaced only with values captured from successful Testnet transactions and independently verified on-chain.

### Network and explorer

- Network: Stellar Testnet
- Network passphrase: `Test SDF Network ; September 2015`
- Public Soroban RPC: https://soroban-testnet.stellar.org
- Transaction explorer: https://stellar.expert/explorer/testnet

### Prerequisites

Use a dedicated, funded Testnet operator identity configured locally with `stellar keys`. Obtain two distinct, deployed Soroban token contract addresses and fund the operator with sufficient balances of both tokens. Set the token contract addresses and the operator's public account address in the shell environment. Do not paste or commit secret seeds, private keys, key files, or credentials.

```bash
export STELLAR_NETWORK=testnet
export STELLAR_ACCOUNT=deployer
export ADMIN_ADDRESS="$(stellar keys address "$STELLAR_ACCOUNT")"
export TOKEN_A_ADDRESS=<TOKEN_A_CONTRACT_ADDRESS>
export TOKEN_B_ADDRESS=<TOKEN_B_CONTRACT_ADDRESS>

# Build and deploy; the deployment script initializes a new pool.
./scripts/deploy-testnet.sh
```

Capture the printed pool contract ID as `POOL_CONTRACT_ID`. Capture the transaction hash for the deploy and initialize operations from the CLI output / transaction records. Do not infer a hash from a contract address.

```bash
export POOL_CONTRACT_ID=<POOL_CONTRACT_ADDRESS>

# Read a fresh Testnet ledger sequence and derive a near-term deadline.
CURRENT_LEDGER="$(stellar ledger current --network testnet --output json | python3 -c 'import sys,json; print(json.load(sys.stdin)["sequence"])')"
export LEDGER_DEADLINE="$((CURRENT_LEDGER + 120))"

# Run add-liquidity, swap, and remove-liquidity against the deployed pool.
./scripts/interact-testnet.sh
```

The interaction script performs this sequence using the configured operator identity: read pool information, add liquidity, swap token A for token B, then remove the LP shares minted by the deposit. Preserve the complete CLI output and identify the submitted transaction hash for each state-changing operation. A run that stops partway through must be reconciled against the ledger before retrying; do not delete the script's safety marker merely to force a second run.

### Evidence required before marking the demo complete

Populate [`deployments.json`](deployments.json) with the UTC deployment timestamp, operator public address, pool and token contract addresses, deployment and initialization transaction hashes, operation hashes and observed amounts, clean source commit, Rust toolchain, and Wasm SHA-256. Set verification flags to `true` only after independent checks.

For every contract address, confirm it resolves on Stellar Testnet and that the pool's on-chain configuration reports the expected token A, token B, and admin addresses. For every transaction hash, confirm the transaction exists on Testnet and succeeded; inspect operation details to confirm the expected deploy, initialize, liquidity, swap, or withdrawal action. Record explorer links or enough information to reconstruct them. The canonical explorer URL for a transaction is:

`https://stellar.expert/explorer/testnet/tx/<TRANSACTION_HASH>`

The `deployments.json` template is deliberately marked `not_deployed` until this evidence exists. Never change the roadmap item to complete or describe the transcript as verified before all acceptance checks pass.



## Test Coverage

- **Test status**: See the latest CI run; the suite includes unit, auth, integration, and deterministic randomized invariant tests.
- **Coverage**: Enforced in CI via `cargo llvm-cov` with a reviewed line-coverage floor (`COVERAGE_MIN_LINES` in `.github/workflows/ci.yml`). Coverage measures executed lines only and does not prove correctness or security; see [CONTRIBUTING.md](CONTRIBUTING.md#coverage-policy) for assertion-quality expectations and how to update the threshold.

## Roadmap

- [x] Fix compilation, token custody, `MINIMUM_LIQUIDITY` locking, persistent storage TTLs, and checked arithmetic
- [x] Add contract safeguards, slippage/deadline guards, governance controls, and invariant tests
- [x] CI checks for formatting, clippy, tests, Wasm, coverage, dependency audit, and dependency policy
- [ ] Testnet demo — deliverable: contract IDs, transaction hashes, and reproducible interaction transcript (`TODO`)
- [ ] Independent security review — deliverable: published scope and findings before Mainnet use (`TODO`)
- [ ] Factory and transferable LP shares — deliverable: design decision and separate implementation (`TODO`)

## Known limitations

- LP shares are internal, non-transferable accounting entries; this is a single-pool contract without a factory.
- Fee-on-transfer, rebasing, and otherwise non-standard token behavior is unsupported; see [Supported Token Behavior](docs/SUPPORTED_TOKENS.md) for tested vs. untested token assumptions.
- No in-contract code-upgrade entrypoint is present. Deployment-level upgrade authority and the deployed instance's configuration have not been independently verified (`TODO`).
- No Testnet deployment, independent security review, or measured coverage result is claimed here.

## Documentation & Governance

- [Architecture](ARCHITECTURE.md)
- [Contract API Reference](docs/API_REFERENCE.md)
- [Benchmarks and measurement TODOs](docs/BENCHMARKS.md)
- [Windows Setup Guide](docs/WINDOWS.md)
- [Security Policy & Threat Model](SECURITY.md)
- [Pool Accounting Invariants and Test Coverage](INVARIANTS.md)
- [Internal Review (not an audit)](AUDIT.md)
- [Contributing Guide](CONTRIBUTING.md)
- [Code of Conduct](CODE_OF_CONDUCT.md)
- [Changelog](CHANGELOG.md)
- [Roadmap](ROADMAP.md)
- [Support](SUPPORT.md)
- [Supported Token Behavior](docs/SUPPORTED_TOKENS.md)
- [GitHub Pages Deployment](docs/PAGES_DEPLOYMENT.md)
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
