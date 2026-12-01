#!/usr/bin/env bash
set -euo pipefail

# Build and deploy the AMMPool contract to Stellar Testnet, then optionally initialize it.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

if [[ -f ".env" ]]; then
  set -a
  # shellcheck disable=SC1091
  source ".env"
  set +a
fi

STELLAR_NETWORK="${STELLAR_NETWORK:-testnet}"
STELLAR_ACCOUNT="${STELLAR_ACCOUNT:-deployer}"
WASM_PATH="target/wasm32-unknown-unknown/release/amm_pool.wasm"

if ! command -v stellar >/dev/null 2>&1; then
  echo "Error: 'stellar' CLI not found. Install via: cargo install --locked stellar-cli" >&2
  exit 1
fi

echo "==> Building release Wasm artifact..."
cargo build --target wasm32-unknown-unknown --release --locked

if [[ ! -f "$WASM_PATH" ]]; then
  echo "Error: compiled Wasm not found at $WASM_PATH" >&2
  exit 1
fi

echo "==> Deploying AMMPool to network '$STELLAR_NETWORK' as '$STELLAR_ACCOUNT'..."
CONTRACT_ID="$(stellar contract deploy \
  --wasm "$WASM_PATH" \
  --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK")"

echo "Deployed POOL_CONTRACT_ID=$CONTRACT_ID"

if [[ -n "${TOKEN_A_ADDRESS:-}" && "${TOKEN_A_ADDRESS}" != TODO_* && \
      -n "${TOKEN_B_ADDRESS:-}" && "${TOKEN_B_ADDRESS}" != TODO_* && \
      -n "${ADMIN_ADDRESS:-}" && "${ADMIN_ADDRESS}" != TODO_* ]]; then
  echo "==> Initializing pool..."
  stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source "$STELLAR_ACCOUNT" \
    --network "$STELLAR_NETWORK" \
    -- \
    initialize \
    --token_a "$TOKEN_A_ADDRESS" \
    --token_b "$TOKEN_B_ADDRESS" \
    --admin "$ADMIN_ADDRESS"
  echo "Pool initialized successfully."
else
  echo "Skipping initialize: set TOKEN_A_ADDRESS, TOKEN_B_ADDRESS, and ADMIN_ADDRESS in .env to auto-initialize."
fi
