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
    cargo llvm-cov --workspace --locked --lcov --output-path lcov.info
    cargo llvm-cov report --summary-only --fail-under-lines 90

# Audit dependencies against RustSec advisory DB
audit:
    cargo audit --target-arch wasm32 --ignore RUSTSEC-2026-0387

# Check dependency licenses, bans, and sources (requires cargo-deny)
deny:
    cargo deny --target {{wasm_target}} --exclude-dev check

# Run the contract benchmarks
bench:
    BENCHMARK_REPORT_PATH="{{justfile_directory()}}/target/benchmark-report/benchmark-report.md" cargo test -p amm_pool --test benchmark --locked -- --ignored --nocapture

# Check the API reference against the contract source
api-docs:
    python3 scripts/check-api-reference.py

# Syntax-check and lint the shell scripts, validate deployments.json (requires shellcheck and pipx)
shell:
    git ls-files -z 'scripts/*.sh' | xargs -0 -n1 bash -n
    git ls-files -z 'scripts/*.sh' | xargs -0 shellcheck
    pipx run --spec 'check-jsonschema[format]' check-jsonschema --schemafile deployments.schema.json deployments.json

# Lint Markdown and check links (requires npx and lychee)
docs:
    npx markdownlint-cli2 '**/*.md' '!target/**'
    lychee --config lychee.toml --verbose --no-progress '**/*.md'

# Remove build artifacts
clean:
    cargo clean

# Deploy and optionally initialize on Stellar Testnet
deploy-testnet:
    ./scripts/deploy-testnet.sh

# Run repeat-safe example liquidity, swap, and removal calls against Testnet
interact-testnet:
    ./scripts/interact-testnet.sh

# Deploy and initialize a pool, then add, swap, and remove liquidity on Testnet.
demo-testnet:
    ./scripts/demo-testnet.sh
