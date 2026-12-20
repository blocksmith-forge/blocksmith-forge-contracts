---
id: b2-08
title: "Embed contract metadata (source repository and version) in the Wasm"
labels: enhancement, good first issue
wave: 3
---

**Complexity:** Low · **Estimated effort:** 1-2 h

## Context
The built Wasm carries no information about which repository or release it came from. Soroban supports custom contract metadata through `soroban_sdk::contractmeta!`, which wallets and explorers can read.

## Work
1. Add `contractmeta!` entries in `lib.rs` for at least the source repository URL and a short description.
2. Check whether the version can be taken from `CARGO_PKG_VERSION`. If the macro requires a literal, document how the value is kept in sync with `.release-please-manifest.json`.
3. Rebuild and confirm the metadata is present in the Wasm (for example with `stellar contract info meta`, or by inspecting the custom section).
4. Mention it in `README.md`.

## Acceptance criteria
- Metadata appears in the release Wasm.
- `cargo test --workspace --locked` and the Wasm build pass.
- The Wasm size increase is reported in the PR.
