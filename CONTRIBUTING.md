# Contributing to Blocksmith-Forge Contracts

Thank you for contributing! Please follow these guidelines to keep the contracts safe, deterministic, and easy to review.

## Development Workflow

1. Fork the repository and create a branch from `main` (e.g., `fix/swap-rounding`, `feat/factory`).
2. Ensure the pinned Rust toolchain from `rust-toolchain.toml` is installed:
   ```bash
   rustup show
   ```
3. Make focused, minimal changes and include unit + integration tests for any modified behavior.
4. Run all local checks before opening a PR:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked
   cargo build --target wasm32-unknown-unknown --release --locked
   ```
   (Or run `just check` / `make check`.)

## Repository protection recommendations

Configure branch protection (or a ruleset) for `main` to require the complete CI workflow to pass and at least one approving review before merge. Require branches to be up to date if that matches the repository's merge policy. These are recommendations; repository settings have not been inspected or changed here.

The GitHub Actions workflows also include nightly CI, CodeQL scanning,
release-please, stale-issue handling, and PR labeling. Confirm the required
checks and workflow permissions in repository settings before enabling merges.

## Commit Style

We use [Conventional Commits](https://www.conventionalcommits.org/):

- `feat(scope): ...` — new contract capability or tooling
- `fix(scope): ...` — bug or security fix
- `test(scope): ...` — new or updated tests
- `docs(scope): ...` — documentation updates
- `ci(scope): ...` / `chore(scope): ...` — CI, build, or maintenance

## Security Expectations

- All public entrypoints, types, fields, and errors must have rustdoc comments.
- Never use `unwrap()` or `panic!` on untrusted user inputs in contract code; return `ContractError`.
- Keep state mutations before external `TokenClient` calls (Checks-Effects-Interactions).
- Never commit `.env` files, secret keys, or build artifacts (`target/`, `*.wasm`).
