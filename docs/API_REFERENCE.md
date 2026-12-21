# Contract API Reference

Crate: `amm_pool` (`contracts/amm_pool`)  
SDK: `soroban-sdk = "=21.7.7"`

## Amount Units & Decimal Convention

All `i128` amount arguments and return values across `amm_pool` represent **raw token units** (each token's smallest indivisible base unit, transferred directly via Soroban `TokenClient`). The contract does **not** read, store, verify, or normalize token decimals, nor does it perform oracle pricing. Callers must scale human-readable values by each token's decimal convention off-chain before calling entrypoints and when formatting returned amounts.

For example, if a token uses `7` decimals ($1 \text{ token} = 10^7 \text{ raw units}$), `100.5` tokens is represented off-chain as `1_005_000_000` raw units (`100.5 * 10^7`). If a paired token uses `6` decimals ($1 \text{ token} = 10^6 \text{ raw units}$), `100.5` tokens is represented off-chain as `100_500_000` raw units (`100.5 * 10^6`).

## Entrypoints

All mutation methods require authorization from the supplied actor/admin address. Deadlines are inclusive: a call is valid when the current ledger sequence is equal to the supplied deadline and expires when the current sequence is greater.

### Initialization and administration

- `initialize(token_a, token_b, admin)` — initialize the distinct token pair; sets the fee to 30 bps. Requires `admin` auth and can be called once.
- `set_fee_rate(admin, fee_rate)` — update fee from 0 through 1,000 bps; requires current admin auth.
- `propose_admin(admin, new_admin)` — store a pending admin; current admin auth required.
- `accept_admin(new_admin)` — accept the pending transfer; pending address auth required. The prior admin cannot accept it on the new address's behalf.
- `pause(admin)` / `unpause(admin)` — admin-only. Pausing rejects swaps and deposits but does not prevent withdrawals.
- `get_admin()`, `get_pending_admin()`, `get_fee_rate()`, and `get_paused()` — query administrative state. `get_admin` returns `AdminNotSet` and `get_pending_admin` returns `PendingAdminNotSet` when the corresponding address is not stored.

### `add_liquidity`

```text


Deposits up to `(amount_a, amount_b)` from `provider` into the pool and mints LP shares. Returns the number of LP shares minted.

- **Initial deposit**: both amounts are deposited in full; `MINIMUM_LIQUIDITY` (1,000) shares are permanently locked.
- **Subsequent deposits**: the contract computes optimal matched amounts preserving the current reserve ratio and transfers only those matched amounts.
- `amount_a_min` / `amount_b_min` are slippage guards on the matched amounts (must be ≥ 0).
- `deadline` is an inclusive ledger sequence number; the transaction is rejected if `ledger > deadline`.

### `remove_liquidity`

```text
remove_liquidity(provider, lp_token_amount, amount_a_min, amount_b_min, deadline) -> Result<(i128, i128), ContractError>
```

Burns `lp_token_amount` LP shares from `provider` and returns proportional `(amount_a, amount_b)`.

- Parameters & units:
    - `provider: Address` - LP share owner (requires auth).
    - `lp_token_amount: i128` - LP shares to burn in raw share units (`> 0`).
    - `amount_a_min: i128` - minimum token_a payout in raw token units (`>= 0`).
    - `amount_b_min: i128` - minimum token_b payout in raw token units (`>= 0`).
    - `deadline: u32` - inclusive ledger sequence number.
- Returns: `(amount_a, amount_b)` in raw token units (both rounded down via `quote_withdrawal`).
- Check order:
    1. `provider.require_auth()`
    2. `lp_token_amount > 0` (`InvalidAmount`)
    3. `amount_a_min >= 0` and `amount_b_min >= 0` (`InvalidAmount`)
    4. `ledger <= deadline` (`DeadlineExpired`)
    5. Reentrancy guard entry (`Reentrancy`)
    6. Load `PoolInfo` (`NotInitialized`)
    7. Load provider `LiquidityPosition` (`NoLiquidityPosition`)
    8. `position.lp_token_balance >= lp_token_amount` (`InsufficientLpBalance`)
    9. `quote_withdrawal` (`InvalidReserve`, `ArithmeticOverflow`, `DivisionByZero`, `AmountOutTooSmall`)
    10. `amount_a >= amount_a_min && amount_b >= amount_b_min` (`SlippageExceeded`)
    11. Proportional basis calculations (`ArithmeticOverflow`, `DivisionByZero`), storage updates, TTL extension, token transfers, event emission, reentrancy guard exit.
- Errors: `InvalidAmount`, `DeadlineExpired`, `Reentrancy`, `NotInitialized`, `NoLiquidityPosition`, `InsufficientLpBalance`, `InvalidReserve`, `ArithmeticOverflow`, `DivisionByZero`, `AmountOutTooSmall`, `SlippageExceeded`.
- Events: `LiquidityEvent` on topic (`symbol_short!("liq_rem"), provider`) with `provider`, `token_a_amount`, `token_b_amount`, `lp_tokens`, `is_add: false`.
- Worked example: Pool initialized with `(100_000, 100_000)` (`lp_token_supply = 100_000`, `lp1` holds `99_000` shares after `MINIMUM_LIQUIDITY = 1_000` lock). Burning `49_500` shares with `min = (0, 0)` returns `(49_500, 49_500)` and leaves `lp1` with `49_500` shares (`pool.lp_token_supply = 50_500`).

### `swap_exact_tokens_for_tokens`

```text
swap_exact_tokens_for_tokens(trader, token_in, amount_in, amount_out_min, deadline) -> Result<i128, ContractError>
```

Swaps an exact `amount_in` of `token_in` for at least `amount_out_min` of the paired token. Returns the `amount_out`.

- Parameters & units:
    - `trader: Address` - swapper (requires auth).
    - `token_in: Address` - must match either `token_a` or `token_b`.
    - `amount_in: i128` - exact input in raw token units (`> 0`).
    - `amount_out_min: i128` - minimum output in raw token units (`>= 0`).
    - `deadline: u32` - inclusive ledger sequence number.
- Returns: `amount_out` in raw token units (rounded down via `quote_swap_output`).
- Check order:
    1. `trader.require_auth()`
    2. `amount_in > 0` (`InvalidAmount`)
    3. `amount_out_min >= 0` (`InvalidAmount`)
    4. `ledger <= deadline` (`DeadlineExpired`)
    5. Pool not paused (`Paused`)
    6. Reentrancy guard entry (`Reentrancy`)
    7. Load `PoolInfo` (`NotInitialized`)
    8. Match `token_in` against `token_a` / `token_b` (`InvalidToken`)
    9. `quote_swap_output` (`InvalidReserve`, `InvalidFeeRate`, `ArithmeticOverflow`, `DivisionByZero`, `InvalidAmount`, `InvalidOutput`)
    10. `amount_out >= amount_out_min` (`SlippageExceeded`)
    11. Reserve updates (`ArithmeticOverflow`), storage write, TTL extension, token transfers, event emission, reentrancy guard exit.
- Errors: `InvalidAmount`, `DeadlineExpired`, `Paused`, `Reentrancy`, `NotInitialized`, `InvalidToken`, `InvalidReserve`, `InvalidFeeRate`, `ArithmeticOverflow`, `DivisionByZero`, `InvalidOutput`, `SlippageExceeded`.
- Events: `SwapEvent` on topic `(symbol_short!("swap"), trader, token_in, token_out)` with `trader`, `token_in`, `amount_in`, `token_out`, `amount_out`.
- Worked example: Reserves `1_000_000` / `1_000_000`, `amount_in = 10_000`, fee `30` bps (`9_970 / 10_000` retained):
    - `amount_in_with_fee = 10_000 * 9_970 = 99_700_000`
    - `amount_out = floor((1_000_000 * 99_700_000) / (1_000_000 * 10_000 + 99_700_000)) = 9_871`
    - Post-swap reserves: `1_010_000` / `990_129`.

### Read-only queries

- `get_pool_info()` — returns `PoolInfo` (token addresses, reserves, LP supply).
- `get_liquidity_position(provider)` — returns `LiquidityPosition` (zero if no position).
- `get_admin()` — returns the current admin address or `AdminNotSet`.
- `get_fee_rate()` — returns the current fee in bps (default: 30).
- `get_paused()` — returns `true` if the pool is paused.

---

### `get_swap_quote`

- `get_swap_quote(token_in, amount_in)` — read-only quote of the output a swap would return at the current reserves and fee rate. Requires no auth, writes no storage and does not extend TTLs. Errors: `InvalidAmount`, `NotInitialized`, `InvalidToken`, `InvalidReserve`, `InvalidFeeRate`, `InvalidOutput`, `ArithmeticOverflow`.

## Errors

The numeric codes below are **stable public interface values**. Off-chain clients and indexers decode errors by number. These codes must not be reordered or renumbered without a semver-major release. The discriminant-stability test in `contracts/amm_pool/src/errors.rs` will catch any accidental change.

| Code | Variant | Meaning |
|------|---------|---------|
| 1 | `AlreadyInitialized` | `initialize` was called on an already-initialized pool. |
| 2 | `NotInitialized` | The pool has not been initialized yet; most entrypoints require initialization. |
| 3 | `NotAuthorized` | The caller is not the configured admin (or pending admin for `accept_admin`). |
| 4 | `AdminNotSet` | No administrator address is stored in instance storage. |
| 5 | `InvalidFeeRate` | The supplied `fee_rate` exceeds `MAX_FEE_BPS` (1,000 = 10.00%). |
| 6 | `InvalidAmount` | A token amount, LP amount, or minimum is ≤ 0 (or < 0 where 0 is disallowed). |
| 7 | `InvalidTokenPair` | `token_a` and `token_b` must be distinct addresses. |
| 8 | `InvalidToken` | The supplied `token_in` is not one of the pool's two tokens. |
| 9 | `InsufficientLpBalance` | The provider holds fewer LP shares than the requested burn amount. |
| 10 | `NoLiquidityPosition` | The provider has no active liquidity position in this pool. |
| 11 | `SlippageExceeded` | A matched deposit amount or swap output is below the caller's minimum. |
| 12 | `ArithmeticOverflow` | A checked `i128` operation overflowed or underflowed. |
| 13 | `DivisionByZero` | A checked division attempted to divide by zero. |
| 14 | `InvalidReserve` | Pool reserves are inconsistent or insufficient for the requested operation. |
| 15 | `InvalidPoolRatio` | Deposit amounts are too small to match the pool ratio with positive tokens for both sides. |
| 16 | `InsufficientLiquidity` | Computed LP shares or effective swap input is below the minimum threshold. |
| 17 | `InvalidOutput` | The computed swap output is non-positive (micro-swap rounds to zero). |
| 18 | `AmountOutTooSmall` | Burning LP shares would yield zero of at least one underlying token. |
| 19 | `Reentrancy` | A reentrant call into the pool was detected during an external token transfer. |
| 20 | `DeadlineExpired` | The current ledger sequence exceeds the supplied `deadline`. |
| 21 | `Paused` | Liquidity additions and swaps are disabled while the pool is paused. |
| 22 | `PendingAdminNotSet` | No pending administrator transfer has been proposed (`accept_admin` was called with nothing pending). |

---

## Two-Step Admin Transfer

`propose_admin` and `accept_admin` implement a two-step ownership transfer to prevent accidental transfer to an uncontrolled address.

1. The current admin calls `propose_admin(admin, new_admin)` to store `new_admin` as the pending admin.
2. `new_admin` calls `accept_admin(new_admin)` to atomically become the admin and clear the pending slot.

**Replacement behavior**: calling `propose_admin` again before `accept_admin` atomically replaces the pending proposal. The originally-proposed address is then locked out and cannot call `accept_admin` successfully.

**Recovery/cancellation sequence**: proposing the current admin's own address as `new_admin` overwrites any stale pending proposal. The admin then calls `accept_admin` with its own address to confirm, leaving the admin key unchanged and the pending slot cleared. This is a safe recovery path. A dedicated `cancel_admin_transfer` entrypoint is not provided; see the design note in `contracts/amm_pool/src/test/admin.rs` (`test::admin::test_two_step_admin_transfer_and_authentication`) for the rationale.

---

## Deadline Semantics

The `deadline` parameter accepted by `add_liquidity`, `remove_liquidity`, and `swap_exact_tokens_for_tokens` is a **ledger sequence number**, not a wall-clock timestamp. Ledger sequence numbers increment by 1 per closed ledger; on Testnet a ledger closes approximately every 5–6 seconds, but this rate is not guaranteed.

`check_deadline` in `lib.rs` uses the condition `ledger > deadline` to reject the transaction. Equality (`ledger == deadline`) is treated as valid — the call is accepted if the current sequence equals the deadline exactly.

> **Ledger sequence ≠ wall-clock time.** A deadline of `current_sequence + 120` is approximately 10–12 minutes in the future on Testnet, but callers must not rely on a fixed conversion ratio. Use a small, near-term ledger number for time-sensitive operations and query the current sequence immediately before submitting.

See the [README — Querying the current ledger sequence](../README.md#querying-the-current-ledger-sequence-for-deadlines) for a copyable CLI example.

---

## Choosing slippage limits and deadlines

Minimum amounts and deadlines are the integrator's only protection against price movement between quoting and execution — including movement caused by the pool admin (fee changes, pauses) or by other traders ordering transactions around yours. Set them deliberately; never leave them at `0`.

### Swaps: quote first, then apply a tolerance

1. Call `get_swap_quote(token_in, amount_in)` immediately before submitting. It is read-only and reflects current reserves and the current fee — but it is **not a binding price**: reserves and the fee can both change before your swap executes.
2. Set `amount_out_min = floor(quote × (10_000 − tolerance_bps) / 10_000)`. A 0.5% tolerance is `tolerance_bps = 50`. Tighter tolerances revert more often in volatile pools; looser tolerances accept worse fills.
3. Never pass `amount_out_min = 0`. Zero is accepted by the contract and disables slippage protection entirely — the swap executes at whatever output the reserves and fee produce at execution time.

### Deposits and withdrawals: derive minimums from the current ratio

`amount_a_min` / `amount_b_min` on `add_liquidity` are checked against the **matched** amounts (`used_a` / `used_b` from the optimal-ratio calculation), not the amounts you offered. One side is always the limiting side and is used in full, so set both minimums from the pool's current reserve ratio (via `get_pool_info()`) with your tolerance applied — not from round numbers. The same applies to the payout minimums on `remove_liquidity`. Zero minimums are accepted and mean no protection.

### Deadlines: short and near-term

Use a near-term ledger sequence — roughly `current_sequence + 10` to `+ 20` for interactive use. The deadline is inclusive (`ledger > deadline` rejects) and bounds how long your transaction may sit before executing at a stale price. It does **not** control ordering inside that window: another transaction can still execute immediately before yours.

### Worked example

Reserves are 1,000,000 / 1,000,000 and you swap `amount_in = 10,000`. Output follows `quote_swap_output` (rounds down):

```text
amount_out = floor(output_reserve × amount_in × (10_000 − fee)
                   / (input_reserve × 10_000 + amount_in × (10_000 − fee)))
```

- At the default 30 bps fee, `get_swap_quote` returns **9,871**. With a 0.5% tolerance, `amount_out_min = floor(9,871 × 9,950 / 10,000) = 9,821`.
- **Admin fee raise:** if the admin raises the fee to the 1,000 bps cap before your swap executes, output drops to **8,919**, below 9,821 — the swap reverts with `SlippageExceeded` instead of filling ~9.6% worse. With `amount_out_min = 0` it would have executed at 8,919.
- **Sandwich:** an attacker front-runs with a 50,000 swap (receiving 47,482; reserves become 1,050,000 / 952,518). Your 10,000 swap now quotes **8,959**, below 9,821 — it reverts rather than filling at the manipulated price.
- **Deposit:** reserves are 1,000,000 / 2,000,000 and you intend to deposit 10,000 / 20,000, so 0.5% minimums are 9,950 / 19,900. If trades move the ratio to 1,000,000 / 1,900,000 before execution, the matched `used_b` is 19,000, below 19,900 — the deposit reverts.

### Limits of these protections

- Minimums prevent a bad fill, not the attempt: a reverted transaction still costs its fee, and you must resubmit at the new price.
- Movement inside your tolerance band still executes. A smaller front-run, or a fee increase that keeps output above `amount_out_min`, fills at the worse rate.
- A quote is not a reservation. Nothing locks reserves or the fee between `get_swap_quote` and execution.
- There is no integrator-side protection against `pause`: swaps and deposits revert with `Paused` until the admin unpauses. Withdrawals via `remove_liquidity` remain available while paused.
