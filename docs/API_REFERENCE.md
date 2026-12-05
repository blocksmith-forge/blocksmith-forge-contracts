# Contract API Reference

Crate: `amm_pool` (`contracts/amm_pool`)  
SDK: `soroban-sdk = "=21.7.7"`

## Entrypoints

All mutation methods require authorization from the supplied actor/admin address. Deadlines are inclusive: a call is valid when the current ledger sequence is equal to the supplied deadline and expires when the current sequence is greater.

### Initialization and administration

- `initialize(token_a, token_b, admin)` — initialize the distinct token pair; sets the fee to 30 bps. Requires `admin` auth and can be called once.
- `set_fee_rate(admin, fee_rate)` — update fee from 0 through 1,000 bps; requires current admin auth.
- `propose_admin(admin, new_admin)` — store a pending admin; current admin auth required.
- `accept_admin(new_admin)` — accept the pending transfer; pending address auth required. The prior admin cannot accept it on the new address's behalf.
- `pause(admin)` / `unpause(admin)` — admin-only. Pausing rejects swaps and deposits but does not prevent withdrawals.
- `get_admin()`, `get_fee_rate()`, and `get_paused()` — query administrative state.

### `add_liquidity`

```text
add_liquidity(provider, amount_a, amount_b, amount_a_min, amount_b_min, deadline)
```

Transfers no more than the requested amounts, using the current reserve ratio. The computed deposit must meet both minimums. On first deposit the supply is `floor(sqrt(amount_a * amount_b))`, of which 1,000 shares are permanently locked. Subsequent required counterpart input rounds up; minted LP shares round down.

### `remove_liquidity`

```text
remove_liquidity(provider, lp_token_amount, amount_a_min, amount_b_min, deadline)
```

Burns the specified LP shares and returns the proportional reserves rounded down. Both outputs must meet their minimums. Withdrawals remain enabled while paused.

### `swap_exact_tokens_for_tokens`

```text
swap_exact_tokens_for_tokens(trader, token_in, amount_in, amount_out_min, deadline)
```

Swaps exact input and requires the output to meet `amount_out_min`. Output rounds down. The fee is 30 bps by default and capped at 1,000 bps; fees remain in the reserves.

## Storage, events, and code upgrades

Pool configuration and reserves use instance storage. Each active LP position uses a persistent entry with TTL extension and is removed on full exit. Mutating entrypoints extend instance TTL. Successful state transitions emit Soroban events for initialization, fee updates, admin transfer, pause state, liquidity, and swaps.

The contract exposes no Wasm-upgrade entrypoint and contains no admin-controlled upgrade mechanism. Who controls any deployment-level upgrade authority is not established by this source and must be confirmed for a deployed instance (`TODO`).

## Errors

The contract returns `ContractError` values: `AlreadyInitialized`, `NotInitialized`, `NotAuthorized`, `AdminNotSet`, `InvalidFeeRate`, `InvalidAmount`, `InvalidTokenPair`, `InvalidToken`, `InsufficientLpBalance`, `NoLiquidityPosition`, `SlippageExceeded`, `ArithmeticOverflow`, `DivisionByZero`, `InvalidReserve`, `InvalidPoolRatio`, `InsufficientLiquidity`, `InvalidOutput`, `AmountOutTooSmall`, `Reentrancy`, `DeadlineExpired`, `Paused`, and `PendingAdminNotSet`.

Exact numeric values and error meanings are maintained in [`errors.rs`](../contracts/amm_pool/src/errors.rs).
