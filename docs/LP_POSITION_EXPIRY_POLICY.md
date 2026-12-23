# LP Position Expiry and Recovery Policy

## 1. Purpose and Scope

This document defines the policy for handling Soroban persistent-storage expiration (archival) and restoration of liquidity provider (`LiquidityProvider(Address)`) positions in `amm_pool`. It traces how archival and restoration affect pool accounting, evaluates design alternatives against Soroban ledger semantics, reviews security and authorization implications, and states the operational expectations for liquidity providers and integrators.

This policy reflects the verified behavior of the current contract (`contracts/amm_pool/src/storage.rs` and `contracts/amm_pool/src/lib.rs`) under `soroban-sdk 21.7.7`. No new in-contract recovery or admin-override entrypoint is introduced.

## 2. Storage Layout and TTL Behavior

`amm_pool` separates aggregate pool state from per-provider LP balances:

- **Instance storage (`PoolDataKey::PoolInfo`, `Admin`, `FeeRate`, `PendingAdmin`, `Paused`)**: Shares a single TTL with the contract instance. Every mutating entrypoint (`initialize`, `set_fee_rate`, `propose_admin`, `accept_admin`, `pause`, `unpause`, `add_liquidity`, `remove_liquidity`, `swap_exact_tokens_for_tokens`) calls `extend_instance_ttl`, extending the instance TTL to `INSTANCE_TTL_EXTEND_TO` (`3_888_000` ledgers, ~225 days at 5 s/ledger) whenever remaining TTL falls below `INSTANCE_TTL_THRESHOLD` (`172_800` ledgers, ~10 days).
- **Persistent storage (`PoolDataKey::LiquidityProvider(Address)`)**: Stores `LiquidityPosition { amount, lp_token_balance }` with an independent TTL per provider. `extend_provider_ttl` is called only by `write_or_prune_position` when `lp_token_balance > 0` (during `add_liquidity` and partial `remove_liquidity`), extending that provider's entry to `PERSISTENT_TTL_EXTEND_TO` (`3_888_000` ledgers, ~225 days) when below `PERSISTENT_TTL_THRESHOLD` (`172_800` ledgers, ~10 days). A full exit (`lp_token_balance == 0`) prunes the key via `remove`.
- **Read-only entrypoints**: `get_liquidity_position`, `get_pool_info`, `get_swap_quote`, and admin getters never extend TTLs.

Because swaps and other providers' actions keep the contract instance live without touching an inactive provider's persistent key, an inactive LP's `LiquidityProvider(Address)` entry can age independently and reach zero TTL while the pool itself remains active.

## 3. Lifecycle Trace: Expiry and Restoration Effects

Under Soroban state archival semantics, **persistent** entries are **archived** when their TTL reaches zero; they are not permanently deleted (unlike temporary entries).

| Dimension | While Live | When Archived (TTL = 0) | After `RestoreFootprintOp` |
| --- | --- | --- | --- |
| `PoolInfo.lp_token_supply` | Includes provider's `lp_token_balance` + `MINIMUM_LIQUIDITY` (`1_000`) | **Unchanged.** Archived shares remain counted in total supply; other LPs are neither diluted nor enriched. | **Unchanged.** Supply still matches the restored `lp_token_balance` with zero drift. |
| Provider `LiquidityPosition` (`amount`, `lp_token_balance`) | Readable and writable in live ledger state | **Frozen in archival state.** Exact pre-archival bytes are preserved off the live ledger. Not zeroed or pruned. | **Restored verbatim** to live ledger state at the network minimum persistent TTL. |
| Pool reserves (`reserve_a`, `reserve_b`) | Back all `lp_token_supply` shares pro-rata | **Unchanged.** Underlying tokens remain in contract custody and continue accruing swap fees for archived shares. | **Unchanged.** Provider's pro-rata claim includes all swap fees accrued while archived. |
| Withdrawal & interaction ability | `add_liquidity`, `remove_liquidity`, and `get_liquidity_position` succeed normally | **Blocked until restored.** Any transaction referencing the archived key without restoring it fails at the Soroban host/preflight layer before contract logic runs. `read_position_or_default` does **not** return zero for an unrestored archived entry, and `remove_liquidity` does **not** return `NoLiquidityPosition`. | **Fully restored.** `remove_liquidity` (even while paused), `add_liquidity`, and `get_liquidity_position` work normally. |

### Post-Restoration TTL Nuance

Protocol-level restoration (`RestoreFootprintOp`) brings an archived entry back at the **network minimum persistent TTL** — it does **not** apply `PERSISTENT_TTL_EXTEND_TO` (`3_888_000` ledgers).

- **Full withdrawal (`remove_liquidity` for full balance)**: Burns all shares and prunes the persistent key; no further TTL management is needed.
- **Partial withdrawal or deposit (`remove_liquidity` partial / `add_liquidity`)**: Writes the updated position and calls `extend_provider_ttl`, bumping remaining TTL back to `3_888_000` ledgers (subject to network max TTL clamping).
- **Read-only query (`get_liquidity_position`) only**: Does **not** extend TTL. Unless followed by a mutating call or `ExtendFootprintTTLOp`, the restored entry will re-archive once the network minimum TTL elapses.

## 4. Policy Decision

**Selected Policy: Rely on Soroban-native persistent archival, protocol-level restoration (`RestoreFootprintOp`), and off-chain TTL extension (`ExtendFootprintTTLOp`). Accept and communicate the operational restoration step; do not add an in-contract recovery or write-off mechanism.**

### Alternatives Evaluated

1. **Protocol-native archival, restoration, and off-chain TTL extension (Selected)**
   - Preserves exact LP accounting without extra contract complexity or storage overhead.
   - Uses Soroban's built-in `ExtendFootprintTTLOp` (proactive keep-alive) and `RestoreFootprintOp` (recovery after archival), both of which are native ledger operations that require no contract Wasm execution or provider signature.
   - Works even if the pool is paused, because `remove_liquidity` is unrestricted by `Paused`.
2. **In-contract keep-alive across all LPs (Rejected)**
   - Extending all providers' persistent keys during swaps or other operations requires unbounded ledger footprints and O(N) storage/CPU costs, defeating the scalability reason LP positions were placed in persistent storage.
   - Adding a dedicated permissionless `bump_position_ttl(provider)` contract entrypoint is redundant with Soroban's native `ExtendFootprintTTLOp`, which is cheaper and already permissionless.
3. **In-contract recovery, admin re-crediting, or supply write-off (Rejected)**
   - **Supply write-off / redistribution**: Unacceptable because archived persistent entries are not lost; writing off an inactive LP's shares would confiscate funds from a valid provider.
   - **Admin or contract re-minting / balance recovery**: Introduces a privileged minting attack surface and risks double-counting if the archived persistent entry is later restored via `RestoreFootprintOp`.

## 5. Threat and Accounting Review

- **Supply conservation**: Across archival and restoration, the invariant `lp_token_supply == MINIMUM_LIQUIDITY + sum(all live and archived LiquidityProvider.lp_token_balance)` is preserved without modification. No shares are created, destroyed, or reallocated by storage expiration.
- **Reserve and fee integrity**: Swaps and other LPs' deposits/withdrawals continue to price shares against `PoolInfo.lp_token_supply`. An archived LP's share of reserves cannot be drained by other participants, and swap fees continue to accrue to their shares while archived.
- **Authorization safety of permissionless restoration/extension**: Because `RestoreFootprintOp` and `ExtendFootprintTTLOp` are ledger-level operations that cannot modify stored bytes, mint shares, or invoke token transfers, allowing any account (the provider, a frontend, or a keeper) to pay rent to extend or restore a position introduces no authorization vulnerability.
- **No admin confiscation vector**: The pool administrator cannot expire, alter, or seize an LP's persistent position, and cannot block an LP from restoring and withdrawing (since `remove_liquidity` has no pause check).
- **Accepted operational risk**: An LP who remains inactive longer than `PERSISTENT_TTL_EXTEND_TO` (~225 days, or the network maximum TTL if lower) will have their position archived. A naive client that submits `remove_liquidity` without simulating and restoring the footprint will see the transaction rejected until restoration is performed and paid for.

## 6. Operational Guidance for LPs and Integrators

### Preventing Archival (Proactive Keep-Alive)

- Providers, wallets, or third-party keepers can keep a position live indefinitely without signing a contract call by submitting a Soroban `ExtendFootprintTTLOp` for `PoolDataKey::LiquidityProvider(<provider>)` before its TTL reaches zero.
- Any `add_liquidity` or partial `remove_liquidity` call by the provider also automatically extends the position's TTL to `3_888_000` ledgers when remaining TTL is below `172_800` ledgers.

### Recovering an Archived Position

1. **Simulate and restore**: Use Soroban RPC transaction simulation (which detects archived keys in the footprint) and submit `RestoreFootprintOp` for `PoolDataKey::LiquidityProvider(<provider>)` (and for the contract instance if the entire pool was also archived).
2. **Withdraw or re-extend**:
   - To exit completely, call `remove_liquidity` for the full `lp_token_balance`. This returns the pro-rata `token_a` and `token_b` (including accrued fees) and prunes the persistent key.
   - To remain in the pool, either submit `ExtendFootprintTTLOp` after restoration or perform a mutating position call (`add_liquidity` or partial `remove_liquidity`) so the entry does not re-archive after the network minimum TTL.
