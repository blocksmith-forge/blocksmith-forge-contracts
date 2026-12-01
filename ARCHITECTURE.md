# Architecture Overview

## 1. Crate & Module Structure

The workspace (`Cargo.toml`) contains one Soroban smart contract crate: `contracts/amm_pool`.

```text
contracts/amm_pool/
├── Cargo.toml
├── src/
│   ├── lib.rs        # Public AMMPool contract entrypoints & CEI orchestration
│   ├── errors.rs     # Typed ContractError enum (codes 1..=19)
│   ├── types.rs      # Storage keys, PoolInfo, LiquidityPosition, event structs
│   ├── math.rs       # Checked i128 arithmetic, sqrt, deposit/withdraw/swap quotes
│   ├── storage.rs    # Instance/persistent/temporary storage & TTL lifecycle helpers
│   ├── events.rs     # Soroban event publishing helpers
│   └── test.rs       # Unit, auth, event, TTL, and reentrancy tests
└── tests/
    └── integration.rs # Full lifecycle integration & randomized invariant tests
```

## 2. State & Soroban Storage Layout

| Key (`PoolDataKey`) | Storage Tier | Value Type | TTL Policy |
| --- | --- | --- | --- |
| `PoolInfo` | `Instance` | `PoolInfo` | Extended on every state-mutating call (`threshold = 172_800`, `extend_to = 3_888_000`) |
| `Admin` | `Instance` | `Address` | Shares instance TTL |
| `FeeRate` | `Instance` | `u32` (bps) | Shares instance TTL |
| `LiquidityProvider(Address)` | `Persistent` | `LiquidityPosition` | Extended on write; entry pruned when `lp_token_balance == 0` |
| `ReentrancyLock` | `Temporary` | `bool` | Set on entry, removed on exit of mutating external-call entrypoints |

Separating `LiquidityProvider(Address)` into `Persistent` storage ensures the contract's `Instance` entry remains constant-sized regardless of how many liquidity providers participate.

## 3. Core AMM Mathematics (`src/math.rs`)

### Initial Liquidity (`lp_token_supply == 0`)

- `liquidity = floor(sqrt(amount_a * amount_b))`
- Requires `liquidity > MINIMUM_LIQUIDITY` (`1_000`).
- `lp_tokens = liquidity - MINIMUM_LIQUIDITY` are credited to the initial provider.
- `lp_token_supply = liquidity` permanently locks `MINIMUM_LIQUIDITY` shares in the pool so reserves cannot be fully drained back to zero supply.

### Subsequent Liquidity (`lp_token_supply > 0`)

- Computes `optimal_b = floor(amount_a * reserve_b / reserve_a)`.
- If `optimal_b <= amount_b`, transfers `(amount_a, optimal_b)`; otherwise computes `optimal_a = floor(amount_b * reserve_a / reserve_b)` and transfers `(optimal_a, amount_b)`.
- Mints `lp_tokens = min(floor(used_a * lp_token_supply / reserve_a), floor(used_b * lp_token_supply / reserve_b))`.

### Liquidity Removal

- `amount_a = floor(reserve_a * lp_token_amount / lp_token_supply)`
- `amount_b = floor(reserve_b * lp_token_amount / lp_token_supply)`
- Reduces `pool_info.total_liquidity` and `position.amount` proportionally to burned shares, guaranteeing no underflow when swaps alter reserve sums.

### Constant-Product Swaps

With `BPS_DENOMINATOR = 10_000` and `fee_rate <= 1_000`:

```text
amount_in_with_fee = amount_in * (10_000 - fee_rate)
amount_out = floor((output_reserve * amount_in_with_fee) / (input_reserve * 10_000 + amount_in_with_fee))
```

- Gross `amount_in` is added to the input reserve while `amount_out` is deducted from the output reserve, keeping fees inside the pool for LPs and preserving `reserve_a * reserve_b` monotonicity.

## 4. Execution Flow & Safety Pattern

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
