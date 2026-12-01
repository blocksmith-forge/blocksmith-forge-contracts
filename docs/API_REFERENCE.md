# Contract API Reference (`AMMPool`)

Crate: `amm_pool` (`contracts/amm_pool`)  
SDK: `soroban-sdk = "=21.7.7"`

## Constants

| Constant | Value | Description |
| --- | --- | --- |
| `DEFAULT_FEE_BPS` | `30` | Default swap fee (`0.30%`) |
| `MAX_FEE_BPS` | `1_000` | Maximum allowed swap fee (`10.00%`) |
| `BPS_DENOMINATOR` | `10_000` | Basis points denominator (`100.00%`) |
| `MINIMUM_LIQUIDITY` | `1_000` | LP shares permanently locked in `lp_token_supply` on first deposit |
| `INSTANCE_TTL_THRESHOLD` | `172_800` | Ledger threshold triggering instance TTL extension |
| `INSTANCE_TTL_EXTEND_TO` | `3_888_000` | Target instance storage TTL lifetime in ledgers |
| `PERSISTENT_TTL_THRESHOLD` | `172_800` | Ledger threshold triggering provider position TTL extension |
| `PERSISTENT_TTL_EXTEND_TO` | `3_888_000` | Target persistent storage TTL lifetime in ledgers |

---

## Entrypoints

### `initialize`

```rust
pub fn initialize(
    env: Env,
    token_a: Address,
    token_b: Address,
    admin: Address,
) -> Result<(), ContractError>
```

Initializes the pool for two distinct token addresses.

- **Auth**: `admin.require_auth()`
- **Effects**: Stores `PoolInfo`, `Admin`, and `FeeRate = 30`; extends instance TTL; emits `init` (`InitializedEvent`).
- **Errors**: `AlreadyInitialized`, `InvalidTokenPair`.

### `set_fee_rate`

```rust
pub fn set_fee_rate(
    env: Env,
    admin: Address,
    fee_rate: u32,
) -> Result<(), ContractError>
```

Updates the swap fee rate in basis points (`0..=1_000`).

- **Auth**: `admin.require_auth()` (must equal stored `Admin`).
- **Effects**: Updates `FeeRate`; extends instance TTL; emits `fee_upd` (`FeeRateUpdatedEvent`).
- **Errors**: `NotInitialized`, `AdminNotSet`, `NotAuthorized`, `InvalidFeeRate`.

### `add_liquidity`

```rust
pub fn add_liquidity(
    env: Env,
    provider: Address,
    amount_a: i128,
    amount_b: i128,
) -> Result<i128, ContractError>
```

Deposits tokens into the pool and mints LP shares to `provider`.

- **Auth**: `provider.require_auth()`
- **Behavior**:
  - First deposit transfers `(amount_a, amount_b)`, sets `lp_token_supply = floor(sqrt(amount_a * amount_b))`, and mints `lp_token_supply - 1_000` shares to `provider`.
  - Subsequent deposits compute optimal matched amounts `(used_a, used_b) <= (amount_a, amount_b)` preserving `reserve_a / reserve_b`, transfer only `(used_a, used_b)`, and mint proportional shares.
- **Effects**: Updates `PoolInfo` and persistent `LiquidityPosition`; extends TTLs; transfers tokens; emits `liq_add` (`LiquidityEvent`).
- **Errors**: `InvalidAmount`, `NotInitialized`, `InvalidReserve`, `InvalidPoolRatio`, `InsufficientLiquidity`, `ArithmeticOverflow`, `Reentrancy`.

### `remove_liquidity`

```rust
pub fn remove_liquidity(
    env: Env,
    provider: Address,
    lp_token_amount: i128,
) -> Result<(i128, i128), ContractError>
```

Burns `lp_token_amount` shares from `provider` and transfers proportional `token_a` and `token_b` reserves.

- **Auth**: `provider.require_auth()`
- **Effects**: Updates `PoolInfo`, decrements or prunes persistent `LiquidityPosition`, extends TTLs, transfers tokens, emits `liq_rem` (`LiquidityEvent`).
- **Errors**: `InvalidAmount`, `NotInitialized`, `NoLiquidityPosition`, `InsufficientLpBalance`, `AmountOutTooSmall`, `InvalidReserve`, `ArithmeticOverflow`, `Reentrancy`.

### `swap_exact_tokens_for_tokens`

```rust
pub fn swap_exact_tokens_for_tokens(
    env: Env,
    trader: Address,
    token_in: Address,
    amount_in: i128,
    amount_out_min: i128,
) -> Result<i128, ContractError>
```

Swaps an exact `amount_in` of `token_in` for at least `amount_out_min` of the paired token.

- **Auth**: `trader.require_auth()`
- **Effects**: Updates `PoolInfo` reserves, extends instance TTL, transfers `token_in` from `trader` and `token_out` to `trader`, emits `swap` (`SwapEvent`).
- **Errors**: `InvalidAmount`, `NotInitialized`, `InvalidToken`, `InvalidReserve`, `InvalidFeeRate`, `InvalidOutput`, `SlippageExceeded`, `ArithmeticOverflow`, `Reentrancy`.

### Read-Only Getters

- `get_fee_rate(env: Env) -> u32` — returns configured fee in bps (defaults to `30`).
- `get_admin(env: Env) -> Result<Address, ContractError>` — returns configured `Admin` or `AdminNotSet`.
- `get_pool_info(env: Env) -> Result<PoolInfo, ContractError>` — returns `PoolInfo` or `NotInitialized`.
- `get_liquidity_position(env: Env, provider: Address) -> LiquidityPosition` — returns provider's `LiquidityPosition` or `{ amount: 0, lp_token_balance: 0 }`.

---

## Events

| Topic `Symbol` | Indexed Topics | Payload Struct |
| --- | --- | --- |
| `init` | `(admin, token_a, token_b)` | `InitializedEvent { token_a, token_b, admin, fee_rate }` |
| `fee_upd` | `(admin)` | `FeeRateUpdatedEvent { admin, old_fee_rate, new_fee_rate }` |
| `liq_add` / `liq_rem` | `(provider)` | `LiquidityEvent { provider, token_a_amount, token_b_amount, lp_tokens, is_add }` |
| `swap` | `(trader, token_in, token_out)` | `SwapEvent { trader, token_in, amount_in, token_out, amount_out }` |

---

## Error Codes (`ContractError`)

| Code | Variant | Meaning |
| --- | --- | --- |
| `1` | `AlreadyInitialized` | Pool already initialized |
| `2` | `NotInitialized` | Pool not yet initialized |
| `3` | `NotAuthorized` | Caller is not configured admin |
| `4` | `AdminNotSet` | No admin configured in storage |
| `5` | `InvalidFeeRate` | Fee exceeds `MAX_FEE_BPS` (`1_000`) |
| `6` | `InvalidAmount` | Amount is `<= 0` (or `amount_out_min < 0`) |
| `7` | `InvalidTokenPair` | `token_a == token_b` |
| `8` | `InvalidToken` | `token_in` is not in pool |
| `9` | `InsufficientLpBalance` | Withdrawal exceeds provider LP balance |
| `10` | `NoLiquidityPosition` | Provider has no stored LP position |
| `11` | `SlippageExceeded` | Output `< amount_out_min` |
| `12` | `ArithmeticOverflow` | Checked `i128` overflow/underflow |
| `13` | `DivisionByZero` | Zero divisor |
| `14` | `InvalidReserve` | Reserve invariant violated or zero reserve |
| `15` | `InvalidPoolRatio` | Matched deposit amount rounds to zero |
| `16` | `InsufficientLiquidity` | Minted LP shares `<= 0` or initial `sqrt <= 1_000` |
| `17` | `InvalidOutput` | Swap output rounds to zero |
| `18` | `AmountOutTooSmall` | Withdrawal amount rounds to zero |
| `19` | `Reentrancy` | Reentrant call detected |
