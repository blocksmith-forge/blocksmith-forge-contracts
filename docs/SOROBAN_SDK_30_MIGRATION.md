# Evaluating Migration from `soroban-sdk` 21.7.7 to 30.x

## Summary

- **Current pin**: `soroban-sdk = "=21.7.7"` in `Cargo.toml`
- **Target**: `soroban-sdk` `30.x` (proposed by Dependabot on `dependabot/cargo/soroban-sdk-30.0.0`)
- **Report status**: Static code and changelog analysis complete. Live compilation, `cargo test`, `cargo audit`, `cargo deny`, Wasm size, and benchmark measurements on `soroban-sdk` 30.x remain `TODO` pending execution in a networked environment with `soroban-sdk` 30.x and matching `stellar-cli` 30.x.
- **Public interface impact**: None required. All `AMMPool` entrypoints, `ContractError` discriminants (`1..=22`), storage keys, and event topics/payloads can remain unchanged.

---

## Breaking Changes Affecting `amm_pool`

### 1. Wasm Build Target (`wasm32-unknown-unknown` to `wasm32v1-none`) and CLI Version

Between `soroban-sdk` 21.x and 30.x, Stellar moved Soroban contracts from `wasm32-unknown-unknown` to `wasm32v1-none` (Rust 1.84+) because newer Rust toolchains emit WebAssembly features (such as `reference-types` and `multi-value`) that are unsupported on Soroban when targeting `wasm32-unknown-unknown`. In addition, `stellar-cli` major versions track `soroban-sdk` major versions (SDK 30.x requires `stellar-cli` 30.x and `stellar contract build`).

**Affected repository files:**

| File | Current Reference | Required Update |
| --- | --- | --- |
| `rust-toolchain.toml` | `targets = ["wasm32-unknown-unknown"]` | Switch to `targets = ["wasm32v1-none"]` |
| `.github/workflows/ci.yml` (`build` job) | `target: wasm32-unknown-unknown` and `cargo build --target wasm32-unknown-unknown --release --locked` | Switch target to `wasm32v1-none` (or `stellar contract build`) and update artifact path to `target/wasm32v1-none/release/amm_pool.wasm` |
| `.github/workflows/ci.yml` (`deny` job) | `cargo deny --target wasm32-unknown-unknown --exclude-dev check` | Update `--target` to `wasm32v1-none` |
| `scripts/deploy-testnet.sh` | `WASM_PATH="target/wasm32-unknown-unknown/release/amm_pool.wasm"` and `cargo build --target wasm32-unknown-unknown --release --locked` | Update `WASM_PATH` and build target to `wasm32v1-none` |
| `Makefile` | `WASM_TARGET := wasm32-unknown-unknown` | Update to `wasm32v1-none` |
| `justfile` | `wasm_target := "wasm32-unknown-unknown"` | Update to `wasm32v1-none` |
| `README.md`, `CONTRIBUTING.md`, `docs/WINDOWS.md`, `.github/PULL_REQUEST_TEMPLATE.md` | `wasm32-unknown-unknown` build commands | Update documented build target to `wasm32v1-none` |

### 2. Test Contract Registration (`env.register_contract` to `env.register`)

`Env::register_contract(None, Contract)` was deprecated in v22+ and replaced by `Env::register(Contract, ())`.

**Affected call sites (8 total):**

- `contracts/amm_pool/src/test/` submodules: lines 48, 129, 801, 805
- `contracts/amm_pool/tests/benchmark.rs`: line 44
- `contracts/amm_pool/tests/integration.rs`: lines 30, 103, 146

**Resolution:** Replace `env.register_contract(None, AMMPool)` with `env.register(AMMPool, ())` (and `env.register(ReentrantToken, ())` in `test.rs:801`).

### 3. Event Publishing (`env.events().publish`) and Test Event Inspection

`contracts/amm_pool/src/events.rs` publishes six events via `env.events().publish((topic, ...), payload)`:

- `emit_initialized` (`init`)
- `emit_fee_rate_updated` (`fee_upd`)
- `emit_admin_event` (`adm_prop` / `adm_acc`)
- `emit_pause_event` (`pause`)
- `emit_liquidity` (`liq_add` / `liq_rem`)
- `emit_swap` (`swap`)

`contracts/amm_pool/src/test/` submodules asserts on emitted events via `ctx.env.events().all()` at lines 88, 198, 363, and 651.

**Resolution:**

- Newer `soroban-sdk` versions introduced `#[contractevent]` and deprecated untyped `env.events().publish(...)`. When compiling against 30.x, check whether `publish` emits deprecation warnings (which fail `cargo clippy -- -D warnings`) or was removed.
- If migrating to `#[contractevent]`, preserve the exact topic symbols (`init`, `fee_upd`, `adm_prop`, `adm_acc`, `pause`, `liq_add`, `liq_rem`, `swap`) and payload fields so the contract's public event interface remains unchanged, and update the `events().all()` assertions in `src/test/` submodules accordingly.

### 4. Macros, Types, Errors, and Muxed Addresses (Low Risk / Compatible)

- **`#[contracterror]`**: `contracts/amm_pool/src/errors.rs` already uses `#[contracterror]` with `#[repr(u32)]` on `ContractError` (`1..=22`), matching strict error-type requirements.
- **`#[contracttype]`**: `contracts/amm_pool/src/types.rs` uses plain `#[contracttype]` without removed legacy attributes (such as `export`) and has no duplicate type names across modules.
- **Muxed contract addresses (Protocol 30)**: `amm_pool` does not use `MuxedAddress`, so Protocol 30's `W...` muxed contract address support does not require code changes.

---

## Dependency Audit (`cargo audit` / `cargo deny`) and `RUSTSEC-2026-0387`

Currently, `.github/workflows/ci.yml` runs:

```bash
cargo audit --target-arch wasm32 --ignore RUSTSEC-2026-0387
cargo deny --target wasm32-unknown-unknown --exclude-dev check
```

As documented in `SECURITY.md`, `RUSTSEC-2026-0387` (`crypto-bigint 0.5.5`) and `RUSTSEC-2026-0620` (`curve25519-dalek 4.1.3`) are pulled in only by `soroban-sdk 21.7.7`'s native `testutils` dependency graph, not the Wasm build.

**Required verification on the upgrade branch (`TODO`):**

1. Update `Cargo.toml` to `soroban-sdk = "=30.0.0"` (or latest `30.x`) and regenerate `Cargo.lock`.
2. Run `cargo audit --target-arch wasm32` **without** `--ignore RUSTSEC-2026-0387`.
   - If it passes, remove `--ignore RUSTSEC-2026-0387` from `.github/workflows/ci.yml` and update `SECURITY.md`.
   - If any advisory remains in `Cargo.lock`, verify whether it is absent from `cargo tree --target wasm32v1-none -e normal -i <crate>` and document the exact finding in `SECURITY.md`.
3. Run `cargo deny --target wasm32v1-none --exclude-dev check` and verify `deny.toml` license/source policies still pass.

---

## Wasm Size and Benchmark Comparison

| Metric | `soroban-sdk` 21.7.7 (`wasm32-unknown-unknown`) | `soroban-sdk` 30.x (`wasm32v1-none`) | Delta |
| --- | --- | --- | --- |
| Release Wasm size (`amm_pool.wasm`) | `TODO` | `TODO` | `TODO` |
| Benchmark (`cargo test -p amm_pool --test benchmark --locked -- --ignored --nocapture`) | `TODO` | `TODO` | `TODO` |

---

## Recommended Migration Sequence

1. Create a branch from `main` (or check out `dependabot/cargo/soroban-sdk-30.0.0`).
2. Update `Cargo.toml` to `soroban-sdk = "=30.0.0"` (or latest `30.x`) and update `rust-toolchain.toml` to `wasm32v1-none`.
3. Migrate the 8 `env.register_contract` call sites to `env.register(..., ())`.
4. Resolve any `env.events().publish` deprecations/removals in `contracts/amm_pool/src/events.rs` while preserving existing event topics and payload layouts.
5. Update `wasm32-unknown-unknown` references in CI, `scripts/deploy-testnet.sh`, `Makefile`, `justfile`, and docs to `wasm32v1-none`.
6. Run the full verification suite:
   - `cargo fmt --all -- --check`
   - `cargo clippy --workspace --all-targets --locked -- -D warnings`
   - `cargo test --workspace --locked`
   - `cargo build --target wasm32v1-none --release --locked`
   - `cargo audit --target-arch wasm32`
   - `cargo deny --target wasm32v1-none --exclude-dev check`
   - `cargo test -p amm_pool --test benchmark --locked -- --ignored --nocapture`
7. Record the measured Wasm size, benchmark deltas, and `RUSTSEC-2026-0387` result in this report and in `SECURITY.md`.
