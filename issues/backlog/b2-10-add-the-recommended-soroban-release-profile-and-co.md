---
id: b2-10
title: "Add the recommended Soroban release profile and compare Wasm size"
labels: enhancement, help wanted
wave: 3
---

**Complexity:** Medium · **Estimated effort:** 2-3 h

## Context
The workspace `Cargo.toml` has no `[profile.release]` section. Soroban's recommended settings (`opt-level = "z"`, `overflow-checks = true`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`, `debug = 0`) reduce Wasm size, and `overflow-checks = true` turns any unchecked integer operation into a trap instead of a silent wrap. `math.rs` does use plain operators in places (for example in `integer_sqrt` and `div_ceil`).

## Work
1. Add the profile to the workspace `Cargo.toml`.
2. Build the Wasm before and after and record both sizes in the PR.
3. Run the full test suite and the benchmark job to confirm no regressions.
4. Mention the profile in `CONTRIBUTING.md` or the README build section.

## Acceptance criteria
- `cargo build --target wasm32-unknown-unknown --release --locked` passes in CI.
- Size before and after is reported.
- If any setting is left out, the PR says why.
