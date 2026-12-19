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
add_liquidity(provider, amount_a, amount_b, amount_a_min, amount_b_min, deadline)

