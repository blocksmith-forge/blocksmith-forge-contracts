wasm_target := "wasm32-unknown-unknown"

# Run all local CI checks
check: fmt lint test build

# Exercise the full pool lifecycle locally without submitting network transactions.
demo:
    cargo test -p amm_pool --test integration test_full_user_flow_lifecycle_and_token_conservation --locked -- --nocapture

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
    cargo audit --target-arch wasm32 --ignore RUSTSEC-2026-0387

# Deploy and optionally initialize on Stellar Testnet
deploy-testnet:
    ./scripts/deploy-testnet.sh

# Run repeat-safe example liquidity, swap, and removal calls against Testnet
interact-testnet:
    ./scripts/interact-testnet.sh

# Deploy and initialize a pool, then add, swap, and remove liquidity on Testnet.
demo-testnet:
    ./scripts/demo-testnet.sh
