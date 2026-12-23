# Contributor Glossary

Short definitions of AMM and Stellar Soroban terms used across `blocksmith-forge-contracts`, each tied to its location in this codebase.

## AMM & Pool Terms

### Reserves (`reserve_a`, `reserve_b`)
The tracked balances of Token A and Token B held by the pool contract. Stored on `PoolInfo` (`contracts/amm_pool/src/types.rs`) and updated during `add_liquidity`, `remove_liquidity`, and `swap_exact_tokens_for_tokens` (`contracts/amm_pool/src/lib.rs`).

### Constant-Product Invariant (`x * y = k`)
The pricing rule requiring the product of the two pool reserves to never decrease across swaps. Enforced by `quote_swap_output` (`contracts/amm_pool/src/math.rs`), where fees remain in the input reserve and output rounds down.

### LP Shares (`lp_token_supply`, `lp_token_balance`)
Internal, non-transferable accounting units representing a liquidity provider's pro-rata claim on pool reserves. Tracked globally in `PoolInfo::lp_token_supply` and per provider in `LiquidityPosition::lp_token_balance` (`contracts/amm_pool/src/types.rs`), with minting and burning computed in `quote_deposit` and `quote_withdrawal` (`contracts/amm_pool/src/math.rs`).

### Nominal Deposit Basis (`total_liquidity`, `LiquidityPosition::amount`)

The recorded total of token units providers have deposited, net of the basis retired when shares are burned. It sums raw token A and token B units, grows by the matched `used_a + used_b` of each `add_liquidity`, shrinks proportionally on `remove_liquidity` (`floor(total_liquidity * burned_shares / lp_token_supply)` at pool level, `floor(amount * burned_shares / lp_token_balance)` per provider), and is deliberately left untouched by swaps. It therefore never equals current reserves, redeemable value, or the LP share supply: stored in `PoolInfo::total_liquidity` and `LiquidityPosition::amount` (`contracts/amm_pool/src/types.rs`) but read by no entrypoint. See [Deposit-basis accounting](../ARCHITECTURE.md#deposit-basis-accounting).

### `MINIMUM_LIQUIDITY`
The constant `1_000` LP shares permanently locked in `lp_token_supply` on the very first deposit so reserves can never be drained back to zero supply (mitigating share-inflation attacks). Defined as `MINIMUM_LIQUIDITY` and deducted in `quote_deposit` (`contracts/amm_pool/src/math.rs`).

### Basis Points (bps)
One hundredth of a percent (`1 bps = 0.01%`, `10_000 bps = 100%`). Swap fees default to `DEFAULT_FEE_BPS` (`30`, or `0.30%`), are capped at `MAX_FEE_BPS` (`1_000`, or `10.00%`), and are scaled against `BPS_DENOMINATOR` (`10_000`) in `contracts/amm_pool/src/math.rs` and updated via `AMMPool::set_fee_rate` (`contracts/amm_pool/src/lib.rs`).

### Ratio-Matched Deposit
On any deposit after pool creation, the contract computes the exact counterpart token amount needed to match the current `reserve_a : reserve_b` ratio without exceeding either input, transferring only the matched amounts. Implemented in `compute_optimal_amounts` and `quote_deposit` (`contracts/amm_pool/src/math.rs`).

### Slippage Protection (`amount_a_min`, `amount_b_min`, `amount_out_min`)
Caller-supplied lower bounds that abort a transaction if pool state moves unfavorably before execution. Checked in `add_liquidity`, `remove_liquidity`, and `swap_exact_tokens_for_tokens` (`contracts/amm_pool/src/lib.rs`), returning `ContractError::SlippageExceeded` (`contracts/amm_pool/src/errors.rs`).

### Two-Step Admin Transfer
A governance safeguard requiring the current administrator to propose a successor and the successor to explicitly accept before privileges transfer. Implemented by `propose_admin` and `accept_admin` (`contracts/amm_pool/src/lib.rs`) using `PoolDataKey::PendingAdmin` (`contracts/amm_pool/src/types.rs`).

## Soroban & Security Terms

### Instance Storage
Contract-scoped storage bundled with the contract instance itself, best suited for small, fixed-size pool metadata. Holds `PoolDataKey::{PoolInfo, Admin, FeeRate, PendingAdmin, Paused}` (`contracts/amm_pool/src/types.rs`) via `env.storage().instance()` helpers in `contracts/amm_pool/src/storage.rs`.

### Persistent Storage
Long-lived, independently keyed ledger storage used for unbounded per-user state so instance storage stays constant-sized. Stores each provider's `LiquidityPosition` under `PoolDataKey::LiquidityProvider(Address)` via `read_position`, `read_position_or_default`, and `write_or_prune_position` (`contracts/amm_pool/src/storage.rs`), pruning entries when `lp_token_balance == 0`.

### Temporary Storage
Short-lived Soroban storage suited for ephemeral flags that do not need archival or restoration. Holds `PoolDataKey::ReentrancyLock` via `enter_non_reentrant` and `exit_non_reentrant` (`contracts/amm_pool/src/storage.rs`).

### TTL (Time-to-Live)
The remaining number of ledgers before a Soroban storage entry expires and is archived (persistent/instance) or deleted (temporary). Extended automatically using `INSTANCE_TTL_THRESHOLD`, `INSTANCE_TTL_EXTEND_TO`, `PERSISTENT_TTL_THRESHOLD`, `PERSISTENT_TTL_EXTEND_TO`, `extend_instance_ttl`, and `extend_provider_ttl` (`contracts/amm_pool/src/storage.rs`).

### Ledger Sequence & Deadline
Soroban's monotonically increasing block counter (`env.ledger().sequence()`). Mutating user entrypoints accept a `deadline: u32` checked by `check_deadline` (`contracts/amm_pool/src/lib.rs`), returning `ContractError::DeadlineExpired` (`contracts/amm_pool/src/errors.rs`) if the ledger sequence exceeds `deadline`.

### Checks-Effects-Interactions (CEI)
Ordering pattern where input validation (checks) and contract storage updates (effects) complete before external `TokenClient::transfer` calls (interactions). Followed in `add_liquidity`, `remove_liquidity`, and `swap_exact_tokens_for_tokens` (`contracts/amm_pool/src/lib.rs`).

### Reentrancy Guard
A temporary-storage lock that rejects nested calls back into mutating pool entrypoints during an external token transfer. Implemented by `enter_non_reentrant` and `exit_non_reentrant` (`contracts/amm_pool/src/storage.rs`), returning `ContractError::Reentrancy` (`contracts/amm_pool/src/errors.rs`).

### SAC / SEP-41 Token (`TokenClient`)
Stellar's standard fungible token interface—covering both Stellar Asset Contracts (SAC) and custom SEP-41 tokens—invoked through `soroban_sdk::token::TokenClient::transfer` in `contracts/amm_pool/src/lib.rs`.
