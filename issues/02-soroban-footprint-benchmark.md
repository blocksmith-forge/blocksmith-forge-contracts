# Draft: Measure Soroban ledger footprint for AMM entrypoints

**Labels:** `good first issue`, `help wanted`

## Context

The native benchmark writes real CPU budget measurements to
`docs/BENCHMARKS.md`, but the SDK test utilities do not expose per-invocation
ledger reads/writes. Those values must remain TODO until measured with Soroban
simulation.

## Work

Add a repeatable simulation procedure for the built Wasm and capture the read
and write footprint for initialization, liquidity changes, swaps, admin calls,
and read-only entrypoints.

## Acceptance criteria

- Document tool versions, network/simulation setup, and exact commands.
- Report measured footprint values with the corresponding entrypoint.
- Keep native CPU budget values clearly distinguished from Wasm/network costs.
- Do not replace TODOs with estimates.
