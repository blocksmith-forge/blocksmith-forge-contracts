set dotenv-load := true

wasm_target := "wasm32-unknown-unknown"

# Run all local CI checks
check: fmt lint test build

# Compile release Soroban Wasm artifact
build:
    cargo build --target {{wasm_target}} --release --locked

# Run unit, integration, and property tests
test:
    cargo test --workspace --locked

# Verify code formatting
fmt:
    cargo fmt --all -- --check

# Apply rustfmt formatting
fmt-fix:
    cargo fmt --all

# Run clippy with warnings denied
lint:
    cargo clippy --workspace --all-targets --locked -- -D warnings

# Generate coverage report (requires cargo-llvm-cov)
coverage:
    cargo llvm-cov --workspace --locked --summary-only

# Audit dependencies against RustSec advisory DB
audit:
    cargo audit

# Deploy and optionally initialize on Stellar Testnet
deploy-testnet:
    ./scripts/deploy-testnet.sh

# Run example liquidity and swap calls against Testnet
interact-testnet:
    ./scripts/interact-testnet.sh
