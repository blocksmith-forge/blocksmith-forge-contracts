# Rust Minimum Version Policy

This document defines the minimum supported Rust toolchain version (MSRV) for
the Blocksmith Forge contracts and the process for changing it.

## Current MSRV

The project pins its toolchain in [`rust-toolchain.toml`](./rust-toolchain.toml).
The pinned version is the minimum version that contributors and CI are required
to support.

## Policy

1. **CI must pass on the MSRV.** The `ci.yml` workflow runs
   `actions-rust-lang/setup-rust-toolchain@v1` without a version override, which
   uses the version declared in `rust-toolchain.toml`. Any change to
   `rust-toolchain.toml` must be accompanied by a successful CI run on the new
   version.

2. **No language features above the MSRV.** Code must not use Rust language
   features or standard-library APIs introduced after the MSRV unless the
   `rust-toolchain.toml` is updated first and CI passes.

3. **MSRV changes require a changeset.** Bumping the minimum Rust version is a
   breaking change for consumers who pin an older toolchain. Add a changeset
   (patch or minor, per the [release-please](./.github/workflows/release-please.yml)
   configuration) when updating `rust-toolchain.toml`.

4. **Dependencies must support the MSRV.** Before adding a new dependency or
   bumping an existing one, verify its own MSRV is `<=` the project's MSRV.

## Changing the MSRV

1. Update `rust-toolchain.toml` to the new version.
2. Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked`,
   and `cargo test --workspace --locked` locally with the new toolchain.
3. Open a PR with a changeset describing the MSRV bump.
4. Confirm CI passes (fmt, clippy, test, build, coverage, audit, deny, benchmark).

## Verification Command

```bash
# Install the pinned toolchain
rustup toolchain install $(cat rust-toolchain.toml | grep channel | cut -d'"' -f2)

# Run the full CI-equivalent check
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```
