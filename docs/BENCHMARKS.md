# Contract benchmarks

CI runs the ignored native benchmark with:

```sh
cargo test -p amm_pool --test benchmark --locked -- --ignored --nocapture
```

It prints measured Soroban test-budget CPU instructions for each public entrypoint. Native Rust test execution is not equivalent to executing the Wasm artifact, so treat those CPU numbers as comparative measurements rather than network costs.

| Entrypoint | CPU instructions | Ledger reads | Ledger writes |
| --- | ---: | ---: | ---: |
| `initialize` | 62,321 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `set_fee_rate` | 104,179 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `propose_admin` | 103,256 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `accept_admin` | 114,801 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `pause` | 99,441 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `unpause` | 105,695 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `add_liquidity` | 480,996 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `remove_liquidity` | 460,263 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `swap_exact_tokens_for_tokens` | 441,409 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `get_pool_info` | 48,325 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `get_admin` | 42,038 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `get_fee_rate` | 43,437 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `get_paused` | 43,437 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |
| `get_liquidity_position` | 39,733 | `TODO: Soroban simulation` | `TODO: Soroban simulation` |

These are measurements from one native test run on Linux x86_64 with Rust 1.100.1 and Soroban SDK 21.7.7. They are not Wasm instruction counts or a statistically sampled benchmark. CI prints a fresh run; update this table from that output when desired.

Soroban SDK 21.7.7's native test utilities expose budget CPU measurements, but not a per-invocation ledger read/write footprint. Fill those columns only from simulation of the built Wasm against a Soroban RPC, and replace CPU placeholders only with output from the CI benchmark job. No benchmark results are claimed yet.
