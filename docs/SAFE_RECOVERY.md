# Safe Recovery for Interrupted Testnet Demos

This document describes how to recover the Blocksmith Forge AMM pool contracts
and related demo infrastructure after an interruption (crash, Ctrl+C, network
failure, or ledger desync) on Stellar Testnet.

## Prerequisites

- The `stellar` CLI is installed and authenticated to Testnet
- The deployed contract ID(s) from the original demo
- The admin secret key used to deploy/initialize the pool
- The RPC URL for Testnet (e.g. `https://soroban-testnet.stellar.org:443`)

## Recovery Scenarios

### 1. Demo interrupted before pool initialization

If the process stopped before `initialize` was called, the contract is deployed
but uninitialized. Re-run initialization:

```bash
export CONTRACT_ID=<deployed-contract-id>
export ADMIN_SECRET=<admin-secret-key>
export RPC_URL=https://soroban-testnet.stellar.org:443

stellar contract invoke \
  --id $CONTRACT_ID \
  --network testnet \
  --source-account $ADMIN_SECRET \
  -- initialize \
  --token_a <token-a-address> \
  --token_b <token-b-address> \
  --admin $ADMIN_SECRET
```

### 2. Demo interrupted mid-liquidity-add

Liquidity adds are atomic at the contract level: if the transaction did not
commit on-chain, no state changed and you can safely retry. If it did commit,
the pool state reflects the partial deposit and you can continue with the next
demo step.

Check current state:
```bash
stellar contract invoke \
  --id $CONTRACT_ID \
  --network testnet \
  -- get_pool_info
```

If `lp_token_supply` is non-zero but the demo expected zero, the deposit
succeeded — continue from the next step rather than re-adding liquidity.

### 3. Demo interrupted after swap(s)

Swaps are also atomic. Check pool reserves and trader balances with
`get_pool_info` and the token contracts' `balance` entry points. Resume from
the last successful swap; do not re-submit a swap that already committed.

### 4. Ledger / RPC desync

If the RPC node is behind or the local state is out of sync:

1. Wait a few seconds and retry the read call — Testnet RPC nodes eventually
   converge.
2. Confirm the latest ledger:
   ```bash
   stellar contract read \
     --id $CONTRACT_ID \
     --network testnet \
     --data-key PoolInfo
   ```
3. If the on-chain state differs from your local expectations, use the on-chain
   state as the source of truth and adjust the demo script accordingly.

## Things That Do NOT Require Recovery

- **Build artifacts** in `target/` can be rebuilt with `cargo build --release`
- **Wasm artifacts** in `target/wasm32-unknown-unknown/release/` can be rebuilt
- **Environment variables** (RPC URL, contract IDs) can be re-exported

## Emergency: Re-deploy from Scratch

If the contract state is unrecoverable (e.g. admin key lost, contract
self-destructed — not possible for this contract, but for completeness):

1. Generate a new admin key: `stellar keys generate demo-recovery`
2. Fund it on Testnet via the [Friendbot](https://friendbot.stellar.org/)
3. Re-build: `cargo build --target wasm32-unknown-unknown --release`
4. Re-deploy: `stellar contract deploy --wasm target/wasm32-unknown-unknown/release/amm_pool.wasm --network testnet`
5. Re-initialize with the new admin and token addresses

## Checklist Before Resuming

- [ ] Admin secret key is available and funded on Testnet
- [ ] Contract ID(s) are recorded from the original deployment
- [ ] RPC URL is reachable (`stellar network --network testnet`)
- [ ] On-chain pool state matches expectations (`get_pool_info`)
- [ ] No in-flight transaction from the interrupted run (check transaction
  history on [Stellar Testnet Explorer](https://testnet.stellar.expert/))
