# Math Module Fuzzing

The `fuzz/` crate provides [`cargo-fuzz`](https://rust-fuzz.github.io/book/cargo-fuzz.html) targets for the pure arithmetic helpers in [`amm_pool::math`](../contracts/amm_pool/src/math.rs).

It is excluded from the root Cargo workspace (`exclude = ["fuzz"]` in [`Cargo.toml`](../Cargo.toml)) so `cargo test --workspace` and normal builds remain unaffected.

## Toolchain Requirement

Although [`rust-toolchain.toml`](../rust-toolchain.toml) pins a stable Rust toolchain for contract builds and tests, `cargo-fuzz` requires a **nightly** toolchain for libFuzzer sanitizer instrumentation.

Install the nightly toolchain and `cargo-fuzz` once:

```bash
rustup toolchain install nightly
cargo install cargo-fuzz
```

## Targets

| Target | Function | Properties Checked |
| --- | --- | --- |
| `integer_sqrt` | `amm_pool::math::integer_sqrt` | Returns `0` for `v <= 0`; otherwise `r >= 1`, `r * r <= v`, and `(r + 1)^2 > v` without overflowing `i128` |
| `quote_swap_output` | `amm_pool::math::quote_swap_output` | Never panics; returns `Ok` with `0 < amount_out < output_reserve` or a typed `ContractError` |
| `quote_deposit` | `amm_pool::math::quote_deposit` | Never panics; returns `Ok` or a typed `ContractError` |
| `quote_withdrawal` | `amm_pool::math::quote_withdrawal` | Never panics; returns `Ok` with `0 < amount <= reserve` or a typed `ContractError` |

## Running

From the repository root:

```bash
cargo +nightly fuzz run integer_sqrt
cargo +nightly fuzz run quote_swap_output
cargo +nightly fuzz run quote_deposit
cargo +nightly fuzz run quote_withdrawal
```

To bound a run by duration (for example, 60 seconds):

```bash
cargo +nightly fuzz run integer_sqrt -- -max_total_time=60
```
