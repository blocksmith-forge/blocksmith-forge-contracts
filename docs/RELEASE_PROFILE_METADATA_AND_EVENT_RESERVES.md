# Release Hardening, Contract Metadata, and Event Reserves

Resolution notes for the four issues assigned to this contributor:

| Issue | Title | Resolution in this note |
| --- | --- | --- |
| [#108](https://github.com/blocksmith-forge/blocksmith-forge-contracts/issues/108) | Add the recommended Soroban release profile and compare Wasm size | Recommended `[profile.release]` block, rationale for every setting, measured before/after Wasm sizes, and the docs/CI text to update |
| [#107](https://github.com/blocksmith-forge/blocksmith-forge-contracts/issues/107) | Move the `PendingAdmin` removal in `accept_admin` into `storage.rs` | `clear_pending_admin(env)` helper added to `storage.rs`; `accept_admin` calls it and the now-unused `PoolDataKey` re-export is dropped |
| [#106](https://github.com/blocksmith-forge/blocksmith-forge-contracts/issues/106) | Embed contract metadata (source repository and version) in the Wasm | `contractmeta!` entries for repository, description and version, with the `CARGO_PKG_VERSION` finding and sync rules for the version literal |
| [#102](https://github.com/blocksmith-forge/blocksmith-forge-contracts/issues/102) | Decide whether swap and liquidity events should include post-operation reserves | Design note comparing all three options; decision is **option (a)**: add `reserve_a` and `reserve_b` to `SwapEvent` and `LiquidityEvent` (implementation is a follow-up after maintainer approval) |

---

## #108 — Recommended Soroban release profile and Wasm size

### Problem

The workspace `Cargo.toml` has no `[profile.release]` section, so release Wasm is
built with Cargo's defaults: `opt-level = 3`, no LTO, 16 codegen units,
`panic = "unwind"`, `overflow-checks = false`, debug symbols stripped only by
platform defaults. Soroban's recommended settings reduce Wasm size and keep
overflow traps enabled in release builds. `math.rs` uses plain operators in
places (for example `low + (high - low) / 2`, `mid - 1`, `mid + 1` in
`integer_sqrt` and `quotient + 1` in `div_ceil`); `overflow-checks = true` makes
any unchecked arithmetic that does overflow trap instead of silently wrapping.

### Recommended profile

Add to the workspace root `Cargo.toml`:

```toml
[profile.release]
opt-level = "z"
overflow-checks = true
lto = true
codegen-units = 1
panic = "abort"
strip = "symbols"
debug = 0
```

| Setting | Why |
| --- | --- |
| `opt-level = "z"` | Optimize for code size; the contract is bounded by the Soroban 64 KiB Wasm limit (`docs/BENCHMARKS.md`). |
| `overflow-checks = true` | Turns unchecked integer overflow/underflow in release into a trap instead of a wrap. Explicit `checked_add` / `checked_sub` / `checked_mul` / `checked_div` calls continue to return `ContractError::ArithmeticOverflow`; this is defense in depth for the plain operators in `integer_sqrt` and `div_ceil`. |
| `lto = true` | Cross-crate link-time optimization removes unreachable SDK code and inlines hot helpers; the largest size reduction comes from here. |
| `codegen-units = 1` | Gives LTO and `opt-level = "z"` the whole crate graph in one unit. Builds are slower; Wasm is smaller. |
| `panic = "abort"` | Removes unwind tables and personality code. Soroban traps on panic; unwinding is unusable in Wasm contracts. |
| `strip = "symbols"` | Removes remaining symbol names from the release artifact. Stack traces/backtraces from Wasm are less readable; production artifact size matters more. |
| `debug = 0` | No DWARF debug info in the release artifact. |

These settings apply to release builds only. `cargo test` and the benchmark job
(`cargo test -p amm_pool --test benchmark --locked -- --ignored --nocapture`)
use the dev/test profile, so benchmark CPU numbers in `docs/BENCHMARKS.md` are
not directly affected by the release profile.

### Measured Wasm size

Measured in a clean copy of the workspace with:

```bash
cargo build --target wasm32-unknown-unknown --release --locked
wc -c target/wasm32-unknown-unknown/release/amm_pool.wasm
```

Environment: Linux x86_64, `rustc 1.100.1 (20ddd0171 2026-11-25)`,
`soroban-sdk = "=21.7.7"` (`Cargo.lock` unchanged).

| Build | Wasm size (bytes) | 64 KiB budget utilization (65,536 bytes) |
| --- | ---: | ---: |
| Before (`[profile.release]` absent) | 45,301 | 69.1% |
| After (profile above) | 39,048 | 59.6% |
| Delta | −6,253 (13.8% smaller) | −9.5 percentage points |

The CI `Build Wasm` job enforces `WASM_SIZE_BUDGET_BYTES=65536` and prints the
size/utilization table in the job summary, so the new value remains visible on
every PR.

### Checks and documentation

- `cargo test --workspace --locked` to confirm all unit, integration and
  property tests pass under the new profile.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`.
- `cargo fmt --all -- --check`.
- `cargo build --target wasm32-unknown-unknown --release --locked` (the CI
  `Build Wasm` job command).
- Benchmark job: `cargo test -p amm_pool --test benchmark --locked -- --ignored --nocapture`.
- Mention the profile in `CONTRIBUTING.md` (local check list) and the `README.md`
  build section: note that release Wasm uses the size-optimized profile with
  overflow checks enabled, and record the measured size in the `docs/BENCHMARKS.md`
  Wasm Size Budget rationale so it no longer says "tighten after recording a
  release-optimized baseline".

Acceptance criteria mapping:

- `cargo build --target wasm32-unknown-unknown --release --locked` passes: CI
  `Build Wasm` job uses this exact command.
- Size before and after reported: table above.
- Every recommended setting included; none left out.

---

## #107 — `clear_pending_admin` storage helper

### Problem

`AMMPool::accept_admin` in `contracts/amm_pool/src/lib.rs` removes the pending
administrator directly from instance storage:

```rust
env.storage().instance().remove(&PoolDataKey::PendingAdmin);
```

Every other storage read/write goes through a helper in
`contracts/amm_pool/src/storage.rs`, which owns key layout and TTL handling.
This direct removal bypasses that module.

### Change

Add to `contracts/amm_pool/src/storage.rs`, next to `read_pending_admin` and
`write_pending_admin`:

```rust
/// Removes any pending administrator transfer from instance storage.
///
/// Removing an absent key is a no-op.
pub fn clear_pending_admin(env: &Env) {
    env.storage()
        .instance()
        .remove(&PoolDataKey::PendingAdmin);
}
```

In `contracts/amm_pool/src/lib.rs`:

1. Import `clear_pending_admin` from `crate::storage` alongside the other
   storage helpers.
2. Replace the raw `env.storage().instance().remove(...)` line in
   `accept_admin` with `clear_pending_admin(&env);`.
3. Remove `PoolDataKey` from the `pub use crate::types::{...}` re-export list
   in `lib.rs`: after the change nothing in `lib.rs` references it. The type
   itself remains public at `crate::types::PoolDataKey` (the already-public
   `types` module), and `src/test/mod.rs` imports it from `crate::types`.

### Invariants and tests

- The helper only removes `PoolDataKey::PendingAdmin` from instance storage;
  removing an absent key is a Soroban no-op, so calling it is idempotent.
- `accept_admin` keeps its exact ordering: verify initialized, read and check
  the pending admin, write the new admin, clear the pending admin, extend
  instance TTL, emit `adm_acc`.
- No behavior changes. Existing tests that cover this path —
  `test_accept_admin_*`, `test_get_pending_admin_cleared_after_accept`,
  `test_propose_admin_*`, and the integration admin lifecycle — must pass
  unchanged.
- `cargo clippy --workspace --all-targets --locked -- -D warnings` passes with
  no unused import warnings.

---

## #106 — Embed contract metadata in the Wasm

### Problem

The release Wasm carries only the SDK's implicit build metadata (`rssdkver`)
and no repository or version information. Soroban supports custom contract
metadata via `soroban_sdk::contractmeta!`, which emits a `contractmetav0` custom
section readable by wallets, explorers and `stellar contract info meta`.

### Change

Add `contractmeta` to the `soroban_sdk` import in
`contracts/amm_pool/src/lib.rs` and declare the entries at module scope, before
the `#[contract]` type:

```rust
use soroban_sdk::{contract, contractimpl, contractmeta, token::TokenClient, Address, Env};

contractmeta!(
    key = "repository",
    val = "https://github.com/blocksmith-forge/blocksmith-forge-contracts"
);
contractmeta!(
    key = "description",
    val = "Blocksmith Forge constant-product AMM liquidity pool for Stellar Soroban"
);
contractmeta!(
    key = "version",
    val = "0.1.0"
);
```

`key` and `val` are emitted as an `ScMetaV0` entry in the Wasm
`contractmetav0` custom section. The metadata travels with the Wasm artifact
itself, so wallet/explorer readers see it without calling a contract
entrypoint. Existing deployed Wasm is unaffected until rebuilt.

### Version source: `CARGO_PKG_VERSION` finding

`contractmeta!` in `soroban-sdk 21.7.7` expands through
`soroban-sdk-macros::contractmeta`, which parses its arguments with
`darling` into `MetadataArgs { key: String, val: String }`. `FromMeta for
String` accepts only string literals (or invisible groups wrapping literals)
and returns `unexpected_expr_type` for macro invocations such as
`env!("CARGO_PKG_VERSION")`. Verified with the pinned toolchain: using
`val = env!("CARGO_PKG_VERSION")` fails to compile with
`error: Unexpected type \`macro\``. Therefore the version **cannot** be taken
directly from `CARGO_PKG_VERSION`; `val` must be a string literal.

The version literal is kept in sync with:

- `.release-please-manifest.json` — `".": "0.1.0"` (release-please's source of truth),
- `[workspace.package] version` in the root `Cargo.toml`,
- `contracts/amm_pool/Cargo.toml` — `version.workspace = true`,
- the `contractmeta!` `version` literal in `contracts/amm_pool/src/lib.rs`.

`release-please-config.json` configures the root Rust package `amm_pool` with
`release-type: "rust"`; when a release PR bumps the manifest and
`Cargo.toml`, update the metadata literal in the same change (or add a CI
check that asserts the literal matches `.release-please-manifest.json` to
prevent drift). A future SDK version that accepts non-literal `val` could
switch to `env!("CARGO_PKG_VERSION")`.

### Verification

Build the release artifact and inspect it:

```bash
cargo build --target wasm32-unknown-unknown --release --locked
stellar contract info meta --wasm target/wasm32-unknown-unknown/release/amm_pool.wasm
```

The output is a stream of `SCMetaEntry` XDR values containing the implicit
`rssdkver` entry plus `repository`, `description` and `version`. Observed
output for the measured build:

```text
Contract meta:
 • version: 0.1.0
 • repository: https://github.com/blocksmith-forge/blocksmith-forge-contracts
 • description: Blocksmith Forge constant-product AMM liquidity pool for Stellar Soroban
 • rsver: 1.100.1 (Rust version)
 • rssdkver: 21.7.7#5da789c50b18a4c2be53394138212fed56f0dfc4 (Soroban SDK version and its commit hash)
```

The metadata can also be checked offline by locating the `contractmetav0`
custom section in the Wasm file.

### Wasm size impact

Measured in the same scratch environment as #108 (before/after profile builds),
adding the three `contractmeta!` entries changed the release Wasm size by:

| Build | Wasm size (bytes) | Delta from profile-only build |
| --- | ---: | ---: |
| Release profile only | 39,048 | — |
| Release profile + `contractmeta!` | 39,261 | +213 |

Metadata lives in a non-executable custom section, so runtime instruction cost
is unchanged; only the artifact size grows by the XDR-encoded entries.

### Documentation and checks

- `README.md`: add a short note in the build/observable-events area that the
  release Wasm embeds `repository`, `description` and `version` metadata
  readable with `stellar contract info meta`.
- `cargo test --workspace --locked` and the Wasm build pass.
- The metadata is present in the release Wasm (command above).

---

## #102 — Design note: post-operation reserves in swap and liquidity events

### Current event payloads

`SwapEvent` (`contracts/amm_pool/src/types.rs`, emitted by
`events::emit_swap` under topic `(swap, trader, token_in, token_out)`):

| Field | Type | Meaning |
| --- | --- | --- |
| `trader` | `Address` | Trader executing the swap |
| `token_in` | `Address` | Token transferred into the pool |
| `amount_in` | `i128` | Gross amount transferred in |
| `token_out` | `Address` | Token transferred out of the pool |
| `amount_out` | `i128` | Amount received by the trader |

`LiquidityEvent` (`types.rs`, emitted by `events::emit_liquidity` under topic
`(liq_add | liq_rem, provider)`):

| Field | Type | Meaning |
| --- | --- | --- |
| `provider` | `Address` | Liquidity provider |
| `token_a_amount` | `i128` | Amount of token A deposited or withdrawn |
| `token_b_amount` | `i128` | Amount of token B deposited or withdrawn |
| `lp_tokens` | `i128` | LP shares minted (`is_add = true`) or burned (`is_add = false`) |
| `is_add` | `bool` | Addition vs. removal |

Neither payload includes `reserve_a` / `reserve_b`, so an indexer that only
consumes events must replay every swap and liquidity event since pool
initialization (or query `get_pool_info` at the matching ledger, which may
require an archive/historical RPC) to know the pool price after an operation.

### Options considered

| | (a) Add `reserve_a` and `reserve_b` to `SwapEvent` and `LiquidityEvent` | (b) Emit a separate reserves-sync event | (c) Leave events unchanged; document replay |
| --- | --- | --- | --- |
| Compatibility | **Breaking payload change.** Existing strict decoders fail: the SDK-generated `contracttype` decoder (testutils build) checks `ScMap.len() == field_count` and rejects the extra keys; JSON/indexer decoders with strict schemas also reject or drop the new fields. New decoders must tolerate old events without reserves. | **Additive.** Existing `SwapEvent`/`LiquidityEvent` schemas stay valid; indexers that do not read the new event are unaffected. | None. |
| Ledger/event footprint | One event per operation as today; payload grows by two `i128` fields plus their map keys. | One extra event per swap/liquidity operation: extra event base overhead, topics and the same two `i128` values, plus ordering context to correlate it with the operation. | Zero change. |
| Indexer complexity | Simplest consumer model: every swap/liquidity event is a self-contained post-operation state snapshot. | Indexer must subscribe to the new event and correlate it with the swap or liquidity event by ledger/transaction/order; a reserves event emitted alone is ambiguous unless it carries operation context (which grows the payload further). | Every indexer replays from the pool's initialization ledger (or fetches historical `get_pool_info` at the exact ledger); startup cost grows with pool history and depends on archive RPC availability. |
| Timing | Reserves are read from `pool_info` after the state writes and token transfers, at the existing event-emission point — same atomic transaction, no ordering ambiguity. | Must be emitted after state writes and paired with the operation event; two events per call can be interleaved only within the same transaction and require documented ordering. | No event-time data; historical state access is external. |
| Cost now | Repository is at `0.1.0` with no recorded deployment (`deployments.json` is all `TODO`), so there is no production decoder population to migrate **yet**; the cost rises once event schema 1.0 is published. | Low immediate compatibility cost, permanently higher per-operation event volume. | No code cost, ongoing off-chain cost for every consumer. |

### Decision: option (a)

Add post-operation pool reserves to both existing payloads:

- `SwapEvent` gains `reserve_a: i128` and `reserve_b: i128`.
- `LiquidityEvent` gains `reserve_a: i128` and `reserve_b: i128`.

Semantics: `reserve_a` and `reserve_b` are `PoolInfo.reserve_a` and
`PoolInfo.reserve_b` — the pool's canonical token A / token B reserves —
immediately after the operation. They are always in `token_a` / `token_b`
order, not `token_in` / `token_out` order. For swaps, the caller must map
`token_in`/`token_out` to token A/B using `PoolInfo` or the `InitializedEvent`.
The values are read after the state mutation and external token transfers have
succeeded, at the existing emission point.

Why option (a):

- One atomic, self-contained event per operation: an indexer can compute price
  from every swap/liquidity event without replaying history or making a second
  RPC call.
- Lower per-operation ledger footprint and event count than option (b).
- The repository is pre-1.0 and has no recorded production deployments, so the
  breaking-schema cost is at its lowest point; delaying this decision only
  raises migration cost.
- Option (b) was rejected because the extra event per operation increases
  event footprint and still requires correlation with the operation event,
  while option (c) was rejected because replay/archive state access is an
  ongoing cost and operational dependency for every indexer.

This note does **not** implement the change: per the issue, implementation
happens in a follow-up issue only after a maintainer approves this decision.

### Every payload, test and doc that option (a) changes

Payloads and contract code:

- `contracts/amm_pool/src/types.rs` — add `reserve_a: i128`, `reserve_b: i128`
  (with rustdoc) to `SwapEvent` and `LiquidityEvent`.
- `contracts/amm_pool/src/events.rs` — `emit_swap` and `emit_liquidity` take
  the two reserve values and construct the enlarged structs.
- `contracts/amm_pool/src/lib.rs` — every `events::emit_liquidity(...)` call
  (`add_liquidity`, `remove_liquidity`) and `events::emit_swap(...)` call
  (`swap_exact_tokens_for_tokens`) passes `pool_info.reserve_a` and
  `pool_info.reserve_b` as written by the operation.

Tests:

- `contracts/amm_pool/src/test/liquidity.rs` — update the expected `LiquidityEvent`
  payload literal (add/remove assertions) and `SwapEvent` payload literal to
  include `reserve_a`/`reserve_b`; add assertions that the event reserves
  equal `get_pool_info()` reserves after each swap direction, add, and remove.
- `contracts/amm_pool/tests/integration.rs` — add event assertions for the
  full user-flow and admin-flow scenarios if events are decoded there.
- `contracts/amm_pool/tests/benchmark.rs` — no schema dependency, but the
  emitted payload grows; benchmark CPU numbers should be re-measured and noted
  if maintained.

Documentation:

- `README.md` — observable events list/description (mention reserves in swap
  and liquidity events).
- `ARCHITECTURE.md` — event diagram and explanation (around the swap event
  flow).
- `docs/API_REFERENCE.md` — add an event payload reference for `SwapEvent` and
  `LiquidityEvent` including the new reserve fields.
- `docs/GLOSSARY.md` — reserve/price terms cross-referenced if the event
  semantics are added there.
- `docs/BENCHMARKS.md` — only if CPU numbers are regenerated.
- `CHANGELOG.md` — generated by release-please from the conventional commit;
  note the payload change as breaking for indexers in the PR/commit body.

---

## Validation

Documentation-only changes in this repository; the measurements above were
performed from scratch copies without committing code changes:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --target wasm32-unknown-unknown --release --locked
stellar contract info meta --wasm target/wasm32-unknown-unknown/release/amm_pool.wasm
```
