# Review Checklist

## Contract logic changes

- [x] Add per-token minimum amounts and inclusive ledger deadlines to add, remove, and swap.
- [x] Round reserve-matched deposit inputs up, while minting shares and returning swap/withdrawal amounts down.
- [x] Keep `MINIMUM_LIQUIDITY` in total LP supply after the initial mint.
- [x] Add two-step admin transfer and a 10% fee cap.
- [x] Add admin pause/unpause; pauses swaps and additions only, never withdrawals.
- [x] Add tests for deadline/minimum failures, new admin flows, pause boundaries, and add-then-remove behavior.
- [x] Run deterministic randomized invariant tests locally with `cargo test --workspace --locked`.

## Refactors and operational changes

- [x] Align CI Rust toolchain, Linux test command, Wasm target, coverage artifact, cargo-audit, and cargo-deny.
- [x] Add `.gitattributes`, Dependabot configuration, and a dependency policy.
- [x] Make Testnet scripts environment-configured, avoid sourcing `.env`, and prevent ordinary repeated demo submissions.
- [x] Keep deployment IDs and initialization/demo markers under ignored `target/`.
- [ ] Verify `stellar-cli` behavior with a real Testnet account before using the scripts.

## Documentation and repository quality

- [x] Update README quick start, commands, limitations, roadmap, architecture diagram, and TODO deployment data.
- [x] Add a threat model with source-level test mappings and responsible disclosure contact.
- [x] Rename the status description to “internal review”; this is not an independent audit.
- [x] Prepare the `v0.1.0` changelog entry without claiming release completion.
- [x] Add branch-protection recommendations and repository topic suggestions.

Suggested repository topics: `soroban`, `stellar`, `amm`, `defi`, `rust`.

## Validation and items still TODO

- [x] `cargo fmt --all -- --check` (local pass).
- [x] `cargo clippy --workspace --all-targets --locked -- -D warnings` (local pass).
- [x] `cargo test --workspace --locked` (local pass: 27 unit and 3 integration tests; benchmark is run separately).
- [x] `cargo build --target wasm32-unknown-unknown --release --locked` (local pass).
- [x] Run local coverage (96.59% regions, 98.72% lines); keep the README coverage value TODO until the exact CI output is available.
- [x] Scoped `cargo audit` and `cargo deny` pass for the production Wasm graph. CI ignores only RUSTSEC-2026-0387 with the testutils-only graph justification in `SECURITY.md`; full-lock native testutils findings remain documented. Audit still reports unmaintained `adler`, `chrono`, and `paste`; deny warns about duplicate transitive versions.
- [x] Record one native CPU-budget measurement per AMM entrypoint in `docs/BENCHMARKS.md`.
- [ ] Measure Wasm ledger reads/writes via Soroban simulation; native SDK 21 testutils do not expose per-invocation footprint counts (`TODO`).
- [ ] Testnet contract IDs, transaction hashes, and demo transcript (`TODO`).
- [ ] Confirm deployed-instance upgrade authority and decide whether a separate upgrade mechanism is needed (`TODO`).
- [ ] Configure branch protection to require CI and one review; repository settings are outside this checkout.
- [x] Scan repository files and available Git history for Stellar secret/key patterns and non-template `.env` files; no matches found.

The local native coverage and CPU-budget measurements are not CI coverage, Wasm instruction counts, deployment data, or external audit results.
