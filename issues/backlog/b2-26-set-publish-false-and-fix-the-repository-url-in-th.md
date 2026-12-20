---
id: b2-26
title: "Set publish = false and fix the repository URL in the Cargo manifests"
labels: enhancement, good first issue
wave: 3
---

**Complexity:** Low · **Estimated effort:** 30 min

## Context
The workspace `Cargo.toml` sets `repository = "https://github.com/blocksmith-forge/blocksmith-forge-Contracts"` (capital `C`), but the repository is `blocksmith-forge-contracts`. The `amm_pool` crate also does not set `publish = false`, so an accidental `cargo publish` would be accepted by Cargo.

## Work
1. Correct the URL.
2. Add `publish = false` to `contracts/amm_pool/Cargo.toml`.
3. Confirm `cargo build --locked` and `cargo test --workspace --locked` still pass and `Cargo.lock` is unchanged.

## Also
Add `rust-version = "1.100"` (matching `rust-toolchain.toml`) to the workspace package table and confirm the build still passes.
