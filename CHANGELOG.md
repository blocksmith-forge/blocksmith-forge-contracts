# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Modularized `amm_pool` into `errors.rs`, `events.rs`, `math.rs`, `storage.rs`, `types.rs`, and `lib.rs`.
- Full rustdoc documentation across all public entrypoints, structs, enums, fields, and events.
- 18 unit tests (`contracts/amm_pool/src/test.rs`) covering initialization, admin authorization, fee boundaries, deposits, withdrawals, swaps, events, storage placement/TTL, reentrancy, and math overflow/edge cases.
- Full-flow integration test and 200-step randomized property-invariant test (`contracts/amm_pool/tests/integration.rs`).
- GitHub Actions CI (`.github/workflows/ci.yml`), `rust-toolchain.toml`, `Makefile`, `justfile`, `.env.example`, `LICENSE` (MIT), `scripts/deploy-testnet.sh`, and `scripts/interact-testnet.sh`.
- Project documentation (`README.md`, `AUDIT.md`, `ARCHITECTURE.md`, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `docs/API_REFERENCE.md`) and GitHub issue/PR templates.

### Fixed
- Replaced invalid `soroban_sdk::event!` macro calls with `env.events().publish(...)` and added `init` / `fee_upd` administrative events.
- Fixed permanent funds-lock underflow in `remove_liquidity` after swaps by scaling tracked `total_liquidity` and `position.amount` proportionally.
- Fixed `MINIMUM_LIQUIDITY` accounting so locked shares are included in `lp_token_supply`.
- Moved `LiquidityProvider(Address)` positions from `Instance` to `Persistent` storage with automatic TTL extension and zero-balance pruning.
- Updated `add_liquidity` to compute optimal ratio-matched deposit amounts rather than failing on coprime post-swap reserves.
- Enforced Checks-Effects-Interactions ordering and added a `Temporary` storage reentrancy lock.
- Updated swap fee formula to standard basis-point scaling without micro-swap fee truncation.
- Cleaned workspace `Cargo.toml` warnings and pinned `Cargo.lock` dependencies.

## [0.1.0] - Initial Snapshot
- Initial `amm_pool` Soroban workspace crate.
