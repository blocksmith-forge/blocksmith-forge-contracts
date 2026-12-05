#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

STELLAR_NETWORK="${STELLAR_NETWORK:-testnet}"
STELLAR_ACCOUNT="${STELLAR_ACCOUNT:-deployer}"
WASM_PATH="target/wasm32-unknown-unknown/release/amm_pool.wasm"
deploy_key="$(printf '%s:%s' "$STELLAR_NETWORK" "$STELLAR_ACCOUNT" | sha256sum | cut -d ' ' -f1)"
POOL_ID_FILE="target/pool-${deploy_key}.id"

fail() {
  printf 'Error: %s\n' "$1" >&2
  exit 1
}

command -v stellar >/dev/null 2>&1 || fail "'stellar' CLI not found; install stellar-cli first."

if [[ -n "${POOL_CONTRACT_ID:-}" ]]; then
  pool_id="$POOL_CONTRACT_ID"
  created=false
elif [[ -f "$POOL_ID_FILE" ]]; then
  IFS= read -r pool_id < "$POOL_ID_FILE"
  [[ -n "$pool_id" ]] || fail "Saved pool ID file is empty: $POOL_ID_FILE"
  created=false
else
  cargo build --target wasm32-unknown-unknown --release --locked
  [[ -f "$WASM_PATH" ]] || fail "Wasm artifact not found at $WASM_PATH"

  pool_id="$(stellar contract deploy \
    --wasm "$WASM_PATH" \
    --source "$STELLAR_ACCOUNT" \
    --network "$STELLAR_NETWORK")" || fail "Contract deployment failed."
  [[ -n "$pool_id" ]] || fail "Deployment returned an empty contract ID."
  mkdir -p "$(dirname "$POOL_ID_FILE")"
  printf '%s\n' "$pool_id" > "$POOL_ID_FILE"
  created=true
fi

printf 'Pool contract ID: %s\n' "$pool_id"

mkdir -p target
pool_key="$(printf '%s:%s' "$STELLAR_NETWORK" "$pool_id" | sha256sum | cut -d ' ' -f1)"
INITIALIZED_FILE="target/testnet-pool-${pool_key}.initialized"
if [[ "$created" == true || "${INITIALIZE_POOL:-false}" == true ]]; then
  if [[ -f "$INITIALIZED_FILE" ]]; then
    printf 'Pool initialization already recorded; skipping.\n'
  elif [[ -n "${TOKEN_A_ADDRESS:-}" && -n "${TOKEN_B_ADDRESS:-}" && -n "${ADMIN_ADDRESS:-}" ]]; then
    [[ "$TOKEN_A_ADDRESS" != TODO_* && "$TOKEN_B_ADDRESS" != TODO_* && "$ADMIN_ADDRESS" != TODO_* ]] ||
      fail "Replace token/admin TODO placeholders before initializing."
    stellar contract invoke \
      --id "$pool_id" \
      --source "$STELLAR_ACCOUNT" \
      --network "$STELLAR_NETWORK" \
      -- \
      initialize \
      --token_a "$TOKEN_A_ADDRESS" \
      --token_b "$TOKEN_B_ADDRESS" \
      --admin "$ADMIN_ADDRESS"
    : > "$INITIALIZED_FILE"
    printf 'Pool initialized.\n'
  else
    printf 'Pool deployed but not initialized. Export TOKEN_A_ADDRESS, TOKEN_B_ADDRESS, ADMIN_ADDRESS, then rerun with INITIALIZE_POOL=true.\n'
  fi
elif [[ ! -f "$INITIALIZED_FILE" ]]; then
  printf 'Existing pool was not initialized by this script. Set INITIALIZE_POOL=true to initialize it explicitly.\n'
fi
