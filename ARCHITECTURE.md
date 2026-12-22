# Architecture Overview

## 1. Crate & Module Structure

The workspace (`Cargo.toml`) contains one Soroban smart contract crate: `contracts/amm_pool`.

```text
contracts/amm_pool/
├── Cargo.toml
├── src/
│   ├── lib.rs        # Public AMMPool contract entrypoints & CEI orchestration
│   ├── errors.rs     # Typed ContractError enum (codes 1..=22)
│   ├── types.rs      # Storage keys, PoolInfo, LiquidityPosition, event structs
│   ├── math.rs       # Checked i128 arithmetic, sqrt, deposit/withdraw/swap quotes
│   ├── storage.rs    # Instance/persistent/temporary storage & TTL lifecycle helpers
│   ├── events.rs     # Soroban event publishing helpers
│   └── test.rs       # Unit, auth, event, TTL, and reentrancy tests
└── tests/
    ├── integration.rs # Full lifecycle integration & randomized invariant tests
    └── share_inflation.rs # Adversarial first-depositor share-inflation scenarios
```

## 2. State & Soroban Storage Layout

Storage keys are defined by `PoolDataKey` in `contracts/amm_pool/src/types.rs`. Accessors, TTL helpers, and the reentrancy guard live in `contracts/amm_pool/src/storage.rs`. The contract defines no other storage keys.

All instance keys share one TTL with the contract instance. Each `LiquidityProvider(Address)` entry has its own persistent TTL. Separating those provider records into persistent storage keeps the instance entry constant-sized as the number of liquidity providers grows.

### Storage keys

| Key (`PoolDataKey`) | Storage type | Value type | Lifecycle |
| --- | --- | --- | --- |
| `PoolInfo` | Instance | `PoolInfo` (`token_a: Address`, `token_b: Address`, `reserve_a: i128`, `reserve_b: i128`, `total_liquidity: i128`, `lp_token_supply: i128`) | Written by `initialize` with zero reserves, zero `total_liquidity`, and zero `lp_token_supply`. Updated by `add_liquidity`, `remove_liquidity`, and `swap_exact_tokens_for_tokens` through `write_pool_info`. Never removed. `has_pool_info` treats presence of this key as the initialized flag. Missing key: `read_pool_info` returns `NotInitialized`. |
| `LiquidityProvider(Address)` | Persistent | `LiquidityPosition` (`amount: i128`, `lp_token_balance: i128`) | Written or updated by `add_liquidity` and by a partial `remove_liquidity` through `write_or_prune_position`. Removed by `write_or_prune_position` when `lp_token_balance == 0` after a full exit. `add_liquidity` and `get_liquidity_position` read through `read_position_or_default`, which returns a zero position when the key is absent. `remove_liquidity` reads through `read_position` and returns `NoLiquidityPosition` when the key is absent. |
| `Admin` | Instance | `Address` | Written by `initialize` and overwritten by `accept_admin` through `write_admin`. Never removed by contract entrypoints. Missing key: `read_admin` returns `AdminNotSet`. |
| `FeeRate` | Instance | `u32` (swap fee in basis points) | Written by `initialize` to `DEFAULT_FEE_BPS` (`30`) and updated by `set_fee_rate` through `write_fee_rate`. `set_fee_rate` rejects values above `MAX_FEE_BPS` (`1_000`). Never removed. If the key is unset, `read_fee_rate` returns `DEFAULT_FEE_BPS`. |
| `PendingAdmin` | Instance | `Address` | Written by `propose_admin` through `write_pending_admin`. A later `propose_admin` overwrites any existing proposal. Removed by `accept_admin` with `env.storage().instance().remove(&PoolDataKey::PendingAdmin)`. Missing key: `read_pending_admin` returns `PendingAdminNotSet`. |
| `Paused` | Instance | `bool` | Written by `pause` (`true`) and `unpause` (`false`) through `write_paused`. Not written by `initialize`. Never removed. If the key is unset, `is_paused` returns `false`. |
| `ReentrancyLock` | Temporary | `bool` | Set to `true` by `enter_non_reentrant` at the start of `add_liquidity`, `remove_liquidity`, and `swap_exact_tokens_for_tokens`. Removed by `exit_non_reentrant` before those entrypoints return, including error paths after the guard was acquired. If the key is already `true`, `enter_non_reentrant` returns `Reentrancy`. If the key is unset, the guard treats the value as `false`. |

Read-only entrypoints (`get_pool_info`, `get_swap_quote`, `get_liquidity_position`, `get_admin`, `get_pending_admin`, `get_fee_rate`, and `get_paused`) read storage and do not write keys or extend TTLs.

`PoolInfo` and `LiquidityPosition` carry three unrelated quantities (nominal deposit basis, current reserves, and LP share supply) that move for different reasons. See [Deposit-basis accounting](#deposit-basis-accounting) for their meaning, lifecycle, and limits.

### TTL constants

`storage.rs` defines four TTL constants. Instance and persistent storage use the same ledger counts:

| Constant | Value (ledgers) | Role |
| --- | ---: | --- |
| `INSTANCE_TTL_THRESHOLD` | `172_800` | Bump threshold for instance storage |
| `INSTANCE_TTL_EXTEND_TO` | `3_888_000` | Target remaining lifetime after an instance bump |
| `PERSISTENT_TTL_THRESHOLD` | `172_800` | Bump threshold for a persistent provider entry |
| `PERSISTENT_TTL_EXTEND_TO` | `3_888_000` | Target remaining lifetime after a persistent bump |

`extend_instance_ttl` calls `env.storage().instance().extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_EXTEND_TO)`. `extend_provider_ttl` calls `env.storage().persistent().extend_ttl(key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_EXTEND_TO)` only when the provider key is present. In the pinned `soroban-sdk` `21.7.7`, `extend_ttl` raises the remaining TTL to `extend_to` only when the current TTL is below `threshold`; otherwise the call is a no-op. One instance bump covers every instance key and the contract instance itself. Persistent bumps apply to one `LiquidityProvider(Address)` key at a time.

Day conversions assume Stellar's average ledger close time of **5 seconds per ledger**. There are `86_400` seconds in a day, which is `86_400 / 5 = 17_280` ledgers per day:

```text
days = (ledgers × 5 seconds/ledger) / 86_400 seconds/day
```

| Constant | Ledgers | Arithmetic | Duration |
| --- | ---: | --- | ---: |
| `INSTANCE_TTL_THRESHOLD` | `172_800` | `172_800 × 5 / 86_400 = 864_000 / 86_400` | `10` days |
| `INSTANCE_TTL_EXTEND_TO` | `3_888_000` | `3_888_000 × 5 / 86_400 = 19_440_000 / 86_400` | `225` days |
| `PERSISTENT_TTL_THRESHOLD` | `172_800` | `172_800 × 5 / 86_400 = 864_000 / 86_400` | `10` days |
| `PERSISTENT_TTL_EXTEND_TO` | `3_888_000` | `3_888_000 × 5 / 86_400 = 19_440_000 / 86_400` | `225` days |

The host may clamp an extension to the network maximum TTL. The figures above are the contract's requested threshold and target, converted at 5-second ledgers.

### Which calls extend TTLs

| Entrypoint | Instance TTL (`extend_instance_ttl`) | Persistent TTL (`extend_provider_ttl`) |
| --- | --- | --- |
| `initialize` | Yes, after writing `PoolInfo`, `Admin`, and `FeeRate` | No |
| `set_fee_rate` | Yes | No |
| `propose_admin` | Yes | No |
| `accept_admin` | Yes, after writing `Admin` and removing `PendingAdmin` | No |
| `pause` / `unpause` | Yes | No |
| `add_liquidity` | Yes | Yes, for that provider, after `write_or_prune_position` stores a non-zero position |
| `remove_liquidity` | Yes | Yes on a partial exit that rewrites the position; no bump after a full exit that prunes the key |
| `swap_exact_tokens_for_tokens` | Yes | No |
| Read-only getters, including `get_swap_quote` and `get_liquidity_position` | No | No |

A swap or admin call can keep the pool instance live while an inactive provider's persistent position continues to age. Provider TTLs move only when that provider's position is written.

### Expiry, archival, and restoration

Each live entry has a remaining TTL measured in ledgers. If that TTL is not extended and reaches zero:

- **Instance** entries (`PoolInfo`, `Admin`, `FeeRate`, `PendingAdmin`, `Paused`) are archived together with the contract instance. While the instance is archived, invocations that need instance state cannot proceed until the instance is restored. After restoration, every instance key is available again with the same stored values.
- **Persistent** `LiquidityProvider(Address)` entries are archived independently of the instance. An archived position still represents that provider's LP claim: `lp_token_supply` in `PoolInfo` continues to include those shares. The contract cannot read an archived position until that entry has been restored as part of the transaction, so `add_liquidity`, `remove_liquidity`, and `get_liquidity_position` cannot treat it as a live record. An archived key is not a missing key, and `read_position_or_default` does not return a zero position for an unrestored archived entry.
- **Temporary** `ReentrancyLock` entries are deleted on expiry and cannot be restored. Successful `add_liquidity`, `remove_liquidity`, and `swap_exact_tokens_for_tokens` calls remove the lock before returning, so the lock is an in-invocation guard rather than a long-lived record.

This contract never calls a restore helper. Restoration is a Soroban ledger operation: a transaction restores archived instance or persistent entries (automatically when they are included in the restore list, or with `RestoreFootprintOp`) before the contract runs. If an archived entry is in the footprint and is not restored, the transaction fails before contract logic executes. Restoration makes the entry live again at the network minimum TTL. It does not apply `INSTANCE_TTL_EXTEND_TO` or `PERSISTENT_TTL_EXTEND_TO`. A later mutating call that reaches `extend_ttl` is what bumps remaining lifetime toward `3_888_000` ledgers once the TTL has fallen below `172_800`. Reads, writes, and restoration alone do not extend TTL.

See the [liveness notes](SECURITY.md#liveness-notes) in `SECURITY.md` for the operational consequences of these TTLs and the [LP Position Expiry and Recovery Policy](docs/LP_POSITION_EXPIRY_POLICY.md) for the full accounting trace, threat review, and recovery guidance.

## 3. Core AMM Mathematics (`src/math.rs`)

### Initial Liquidity (`lp_token_supply == 0`)

- `liquidity = floor(sqrt(amount_a * amount_b))`
- Requires `liquidity > MINIMUM_LIQUIDITY` (`1_000`).
- `lp_tokens = liquidity - MINIMUM_LIQUIDITY` are credited to the initial provider.
- `lp_token_supply = liquidity` permanently locks `MINIMUM_LIQUIDITY` shares in the pool so reserves cannot be fully drained back to zero supply.
- Square root and initial LP supply round down, favoring the pool.

### Subsequent Liquidity (`lp_token_supply > 0`)

- Computes the required matched counterpart token with ceiling division, so the pool does not receive less than the reserve-proportional amount.
- Transfers the matched pair without exceeding either requested amount.
- Mints `lp_tokens = min(floor(used_a * lp_token_supply / reserve_a), floor(used_b * lp_token_supply / reserve_b))`.
- Minted LP shares round down, favoring the existing pool.

### Liquidity Removal

- `amount_a = floor(reserve_a * lp_token_amount / lp_token_supply)`
- `amount_b = floor(reserve_b * lp_token_amount / lp_token_supply)`
- Withdrawals round down, favoring the pool.
- Reduces `pool_info.total_liquidity` and `position.amount` proportionally to burned shares, guaranteeing no underflow when swaps alter reserve sums.

### Constant-Product Swaps

With `BPS_DENOMINATOR = 10_000` and `fee_rate <= 1_000`:

```text
amount_in_with_fee = amount_in * (10_000 - fee_rate)
amount_out = floor((output_reserve * amount_in_with_fee) / (input_reserve * 10_000 + amount_in_with_fee))
```

- Gross `amount_in` is added to the input reserve while `amount_out` is deducted from the output reserve, keeping fees inside the pool for LPs and preserving `reserve_a * reserve_b` monotonicity.
- Swap output rounds down; an exact-output API would need to round required inputs up.

### Worked Numeric Example (Add, Swap, Remove)

Every value below is verified by `test_architecture_worked_numeric_example` in `contracts/amm_pool/tests/integration.rs`:

```bash
cargo test -p amm_pool --test integration test_architecture_worked_numeric_example --locked
```

Assume a newly initialized pool with the default `30` bps (`0.30%`) swap fee (`BPS_DENOMINATOR = 10_000`, `MINIMUM_LIQUIDITY = 1_000`).

#### Step 1: First deposit (LP1)

LP1 calls `add_liquidity(lp1, amount_a = 10_000, amount_b = 40_000, 0, 0, u32::MAX)`:

1. `liquidity = floor(sqrt(10_000 * 40_000)) = floor(sqrt(400_000_000)) = 20_000`
2. `lp_tokens = 20_000 - MINIMUM_LIQUIDITY (1_000) = 19_000` credited to LP1
3. `lp_token_supply = 20_000` (`1_000` shares are permanently locked)

- **Rounding**: `integer_sqrt` rounds **down** (`floor`), favoring the pool so initial supply is never overestimated.
- **State after Step 1**: `reserve_a = 10_000`, `reserve_b = 40_000`, `lp_token_supply = 20_000`, `k = 400_000_000`.

#### Step 2: Second deposit, ratio-matched (LP2)

LP2 offers `amount_a = 5_000` and `amount_b = 25_000` (more token B than the current `1:4` reserve ratio requires):

1. `optimal_b = ceil(5_000 * 40_000 / 10_000) = 20_000`
2. Because `optimal_b (20_000) <= amount_b (25_000)`, the pool transfers `used_a = 5_000` and `used_b = 20_000` (the extra `5_000` of token B remains in LP2's wallet).
3. `ratio_a = floor(5_000 * 20_000 / 10_000) = 10_000`
4. `ratio_b = floor(20_000 * 20_000 / 40_000) = 10_000`
5. `lp_tokens = min(10_000, 10_000) = 10_000`

- **Rounding**: `compute_optimal_amounts` uses `div_ceil` (rounds **up**) for the counterpart token so a depositor cannot underpay due to integer truncation; LP share minting uses integer division (rounds **down**) and takes `min` so existing LPs are never diluted.
- **State after Step 2**: `reserve_a = 15_000`, `reserve_b = 60_000`, `lp_token_supply = 30_000` (LP1: `19_000`, LP2: `10_000`, locked: `1_000`), `k = 900_000_000`.

#### Step 3: Swap with 30 bps fee (Trader)

Trader swaps `amount_in = 1_000` of token A for token B via `swap_exact_tokens_for_tokens`. Applying `quote_swap_output(15_000, 60_000, 1_000, 30)` step by step:

1. `fee_multiplier = 10_000 - 30 = 9_970`
2. `amount_in_with_fee = 1_000 * 9_970 = 9_970_000`
3. `numerator = 60_000 * 9_970_000 = 598_200_000_000`
4. `scaled_reserve = 15_000 * 10_000 = 150_000_000`
5. `denominator = 150_000_000 + 9_970_000 = 159_970_000`
6. `amount_out = floor(598_200_000_000 / 159_970_000) = floor(3_739.451...) = 3_739`

- **Rounding**: integer division rounds **down** (`floor`), favoring the pool and ensuring the constant-product invariant `k` never decreases.
- **State after Step 3**: `reserve_a = 15_000 + 1_000 = 16_000` (gross input stays in the pool so fees accrue to LPs), `reserve_b = 60_000 - 3_739 = 56_261`, `lp_token_supply = 30_000`, `k = 900_176_000` (up from `900_000_000`).

#### Step 4: Partial withdrawal (LP2)

LP2 burns half of their shares (`lp_token_amount = 5_000` out of `10_000`) via `remove_liquidity`:

1. `amount_a = floor(16_000 * 5_000 / 30_000) = floor(2_666.666...) = 2_666`
2. `amount_b = floor(56_261 * 5_000 / 30_000) = floor(9_376.833...) = 9_376`

- **Rounding**: both withdrawal amounts round **down** (`floor`), favoring the pool so burning shares never extracts more than their exact pro-rata claim on reserves.
- **State after Step 4**: `reserve_a = 13_334`, `reserve_b = 46_885`, `lp_token_supply = 25_000` (LP1: `19_000`, LP2: `5_000`, locked: `1_000`).

| Step | Action | Token A Δ (pool) | Token B Δ (pool) | LP shares Δ | `reserve_a` | `reserve_b` | `lp_token_supply` |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | LP1 initial deposit | `+10_000` | `+40_000` | `+19_000` (+`1_000` locked) | `10_000` | `40_000` | `20_000` |
| 2 | LP2 ratio-matched deposit | `+5_000` | `+20_000` | `+10_000` | `15_000` | `60_000` | `30_000` |
| 3 | Trader swap A → B (30 bps) | `+1_000` | `-3_739` | `0` | `16_000` | `56_261` | `30_000` |
| 4 | LP2 partial withdrawal | `-2_666` | `-9_376` | `-5_000` | `13_334` | `46_885` | `25_000` |

### Deposit-basis accounting

`PoolInfo` and `LiquidityPosition` hold three quantities that are easy to confuse. They are tracked separately, change for different reasons, and only one of them is redeemable.

| Quantity | Fields | What it counts | Units |
| --- | --- | --- | --- |
| Nominal deposit basis | `PoolInfo::total_liquidity`, `LiquidityPosition::amount` | Token units providers deposited, net of the basis retired when shares are burned | Raw units of token A and token B summed together |
| Current reserves | `PoolInfo::reserve_a`, `PoolInfo::reserve_b` | Tokens the pool holds for each asset, fees included | Raw units of that one token |
| LP share supply | `PoolInfo::lp_token_supply`, `LiquidityPosition::lp_token_balance` | Ownership claims on the reserves | Share units |

#### Lifecycle of the deposit basis

- `initialize` writes `total_liquidity = 0`, and no `LiquidityProvider` entry exists until the first `add_liquidity`.
- `add_liquidity` adds the matched deposit `used_a + used_b` to `total_liquidity` and to the depositor's `amount`. On the initial deposit the full amount is recorded as basis even though the provider is credited only `floor(sqrt(amount_a * amount_b)) - MINIMUM_LIQUIDITY` of the `floor(sqrt(amount_a * amount_b))` minted shares.
- A partial `remove_liquidity` subtracts `floor(total_liquidity * lp_token_amount / lp_token_supply)` from the pool and `floor(amount * lp_token_amount / position.lp_token_balance)` from the provider, then writes both with checked arithmetic. A full exit retires the provider's whole basis and `write_or_prune_position` deletes the entry, so `get_liquidity_position` returns a zero position afterwards.
- `swap_exact_tokens_for_tokens` writes only `reserve_a` and `reserve_b`. The basis records what providers put in, not what the pool currently holds, and a trade must not fabricate deposits. Fees stay inside the reserves, so the redeemable value of a share rises while the recorded basis stays flat.

#### Example: basis versus reserves

The [worked numeric example](#worked-numeric-example-add-swap-remove) above, with the basis fields added:

| Step | Action | `total_liquidity` | LP1 `amount` | LP2 `amount` | `reserve_a` | `reserve_b` | `lp_token_supply` |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | LP1 initial deposit | `50_000` | `50_000` | `0` | `10_000` | `40_000` | `20_000` |
| 2 | LP2 ratio-matched deposit (`5_000` / `20_000` used) | `75_000` | `50_000` | `25_000` | `15_000` | `60_000` | `30_000` |
| 3 | Trader swap A → B, `3_739` out | `75_000` | `50_000` | `25_000` | `16_000` | `56_261` | `30_000` |
| 4 | LP2 partial withdrawal, `5_000` shares | `62_500` | `50_000` | `12_500` | `13_334` | `46_885` | `25_000` |

Step 3 is the important row. The swap moved the reserves to `16_000 + 56_261 = 72_261` while the basis stayed at `75_000`: the `3_739` tokens paid out and the fee left in the pool never appear in any `amount`. After step 4 the provider amounts sum to `50_000 + 12_500 = 62_500`, equal to `total_liquidity` here but not to the reserves, which sum to `13_334 + 46_885 = 60_219`. None of those three figures is a redeemable value: LP1 holds `19_000` of `25_000` shares and would receive `floor(13_334 * 19_000 / 25_000) = 10_133` token A plus `floor(46_885 * 19_000 / 25_000) = 35_632` token B, well below its `50_000` nominal basis.

#### Why the numbers diverge

- **Swaps and fees leave the basis alone.** Trades move reserves only, so summed provider amounts stop matching reserves as soon as the pool earns a fee or a price moves.
- **Basis is not divided in proportion to supply.** The initial depositor's `amount` is the whole deposit (`50_000` above) while it holds `19_000` of the `20_000` minted shares; the locked `MINIMUM_LIQUIDITY` `1_000` shares carry basis that no position records. After every provider has exited, the pool still reports `total_liquidity = 2_500`, the locked shares' share of the original `50_000` basis, while the reserves fall back to `534` / `1_876`, the claim those locked shares can never redeem.
- **Partial withdrawals round twice, independently.** The pool retires basis over `lp_token_supply` and the provider over its own share balance, each with a floor division. Once providers hold different basis per share, a partial exit can reduce a provider's `amount` by more than it reduces `total_liquidity`, and the summed positions drift below the pool figure by more than rounding dust.

#### Limitations

- No entrypoint reads `total_liquidity` or `position.amount`. Payouts come from `quote_withdrawal` over `reserve_a`, `reserve_b`, and the caller's share balance, so neither field affects settlement, limits, fees, or authorization.
- `total_liquidity` adds two assets with independent decimals into a single integer. It is not a token balance, not comparable across pools, and not a TVL figure.
- The redeemable value of a position is `floor(reserve_a * lp_token_balance / lp_token_supply)` and `floor(reserve_b * lp_token_balance / lp_token_supply)`, evaluated when the withdrawal executes.
- Integrators that need deposit history should use `LiquidityEvent` emissions rather than these fields.
- Both fields are serialized inside `PoolInfo` and `LiquidityPosition`. Their meaning is fixed by this section; reinterpreting or removing them would be a storage-layout and compatibility change and needs its own issue.

## 4. Administration and upgradeability

The current administrator controls the capped fee, pause state, and proposal of a successor; the successor must authorize `accept_admin`. Pausing blocks only swaps and deposits, not withdrawals. The contract contains no in-contract Wasm-upgrade entrypoint or admin-controlled upgrade mechanism. Deployment-level upgrade authority is not established by this source and must be confirmed for a deployed instance (`TODO`). See the [Testnet verification procedure](docs/UPGRADE_VERIFICATION.md).

## 5. Execution Flow & Safety Pattern

```mermaid
sequenceDiagram
    participant Caller
    participant AMMPool
    participant Storage
    participant TokenA
    participant TokenB

    Caller->>AMMPool: swap_exact_tokens_for_tokens(...)
    AMMPool->>AMMPool: trader.require_auth() & validate inputs
    AMMPool->>Storage: enter_non_reentrant() [Temporary]
    AMMPool->>Storage: read_pool_info(), read_fee_rate()
    AMMPool->>AMMPool: quote_swap_output() & slippage check
    AMMPool->>Storage: write_pool_info() & extend_instance_ttl()
    AMMPool->>TokenA: transfer(trader -> pool, amount_in)
    AMMPool->>TokenB: transfer(pool -> trader, amount_out)
    AMMPool->>AMMPool: emit SwapEvent
    AMMPool->>Storage: exit_non_reentrant()
```

### `add_liquidity`

Follows the same checks-effects-interactions pattern as the swap path above, with a deposit quote, LP share accounting, and a per-provider position write before either transfer. Error names refer to `ContractError` in `contracts/amm_pool/src/errors.rs`; the quote errors come from `math::quote_deposit`.

```mermaid
sequenceDiagram
    participant Provider
    participant AMMPool
    participant Storage
    participant TokenA
    participant TokenB

    Provider->>AMMPool: add_liquidity(provider, amount_a, amount_b, amount_a_min, amount_b_min, deadline)
    AMMPool->>AMMPool: provider.require_auth()
    AMMPool->>AMMPool: validate_positive_amount(amount_a), validate_positive_amount(amount_b)
    Note over AMMPool: ContractError::InvalidAmount
    AMMPool->>AMMPool: validate_minimum_amount(amount_a_min), validate_minimum_amount(amount_b_min)
    Note over AMMPool: ContractError::InvalidAmount
    AMMPool->>AMMPool: check_deadline(deadline)
    Note over AMMPool: ContractError::DeadlineExpired
    AMMPool->>Storage: is_paused()
    Note over AMMPool: ContractError::Paused
    AMMPool->>Storage: enter_non_reentrant() [Temporary]
    Note over AMMPool: ContractError::Reentrancy
    AMMPool->>Storage: read_pool_info()
    Note over AMMPool: ContractError::NotInitialized
    AMMPool->>AMMPool: quote_deposit(pool_info, amount_a, amount_b)
    Note over AMMPool: ContractError::InvalidReserve, InvalidPoolRatio,<br/>InsufficientLiquidity, ArithmeticOverflow
    AMMPool->>AMMPool: slippage check used_a >= amount_a_min, used_b >= amount_b_min
    Note over AMMPool: ContractError::SlippageExceeded
    AMMPool->>AMMPool: checked_add deposit_sum, reserves, total_liquidity, lp_token_supply
    Note over AMMPool: ContractError::ArithmeticOverflow
    AMMPool->>Storage: write_pool_info()
    AMMPool->>Storage: read_position_or_default(), checked_add amount and lp_token_balance, write_or_prune_position()
    Note over AMMPool: ContractError::ArithmeticOverflow
    AMMPool->>Storage: extend_instance_ttl()
    AMMPool->>TokenA: transfer(provider -> pool, used_a)
    AMMPool->>TokenB: transfer(provider -> pool, used_b)
    AMMPool->>AMMPool: emit_liquidity(provider, used_a, used_b, lp_tokens, added = true)
    AMMPool->>Storage: exit_non_reentrant()
    AMMPool-->>Provider: Ok(lp_tokens)
```

### `remove_liquidity`

Burns LP shares, so the quote and the basis accounting run in reverse: reserves and `total_liquidity` decrease, the position shrinks, and tokens move pool to provider. Note that `remove_liquidity` deliberately has no pause check, matching section 4. Errors come from `ContractError` and from `math::quote_withdrawal`.

```mermaid
sequenceDiagram
    participant Provider
    participant AMMPool
    participant Storage
    participant TokenA
    participant TokenB

    Provider->>AMMPool: remove_liquidity(provider, lp_token_amount, amount_a_min, amount_b_min, deadline)
    AMMPool->>AMMPool: provider.require_auth()
    AMMPool->>AMMPool: validate_positive_amount(lp_token_amount)
    Note over AMMPool: ContractError::InvalidAmount
    AMMPool->>AMMPool: validate_minimum_amount(amount_a_min), validate_minimum_amount(amount_b_min)
    Note over AMMPool: ContractError::InvalidAmount
    AMMPool->>AMMPool: check_deadline(deadline)
    Note over AMMPool: ContractError::DeadlineExpired
    AMMPool->>Storage: enter_non_reentrant() [Temporary]
    Note over AMMPool: ContractError::Reentrancy
    AMMPool->>Storage: read_pool_info()
    Note over AMMPool: ContractError::NotInitialized
    AMMPool->>Storage: read_position(provider)
    Note over AMMPool: ContractError::NoLiquidityPosition
    AMMPool->>AMMPool: position.lp_token_balance >= lp_token_amount?
    Note over AMMPool: ContractError::InsufficientLpBalance
    AMMPool->>AMMPool: quote_withdrawal(reserve_a, reserve_b, lp_token_supply, lp_token_amount)
    Note over AMMPool: ContractError::InvalidReserve, AmountOutTooSmall,<br/>ArithmeticOverflow
    AMMPool->>AMMPool: slippage check amount_a >= amount_a_min, amount_b >= amount_b_min
    Note over AMMPool: ContractError::SlippageExceeded
    AMMPool->>AMMPool: burned_pool_basis, burned_position_basis (checked_mul, checked_div)
    Note over AMMPool: ContractError::ArithmeticOverflow
    AMMPool->>AMMPool: reduce reserves, total_liquidity, lp_token_supply
    Note over AMMPool: ContractError::ArithmeticOverflow
    AMMPool->>Storage: write_pool_info()
    AMMPool->>Storage: shrink position, write_or_prune_position()
    Note over AMMPool: ContractError::ArithmeticOverflow
    AMMPool->>Storage: extend_instance_ttl()
    AMMPool->>TokenA: transfer(pool -> provider, amount_a)
    AMMPool->>TokenB: transfer(pool -> provider, amount_b)
    AMMPool->>AMMPool: emit_liquidity(provider, amount_a, amount_b, lp_token_amount, added = false)
    AMMPool->>Storage: exit_non_reentrant()
    AMMPool-->>Provider: Ok((amount_a, amount_b))
```
