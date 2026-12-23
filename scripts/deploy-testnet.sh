#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: ./scripts/deploy-testnet.sh [--help | -h]

Purpose:
  Build and deploy the amm_pool contract to Stellar Testnet (or reuse an existing
  contract ID) and optionally initialize the pool on-chain.

Required Environment Variables:
  None (uses defaults unless initializing a pool).

Optional Environment Variables (with defaults):
  STELLAR_NETWORK     Target Stellar network name (default: testnet; allowed without override: testnet, futurenet, local)
  ALLOW_NON_TESTNET   Set to "true" to allow networks other than testnet, futurenet, or local (default: false; see SECURITY.md)
  STELLAR_ACCOUNT     Stellar CLI identity / source account alias (default: deployer)
  POOL_CONTRACT_ID    Existing pool contract ID to reuse instead of deploying a new one
  INITIALIZE_POOL     Set to "true" to explicitly initialize an existing pool (default: false)
  TOKEN_A_ADDRESS     Contract address of token_a (required for new pool deployment/initialization)
  TOKEN_B_ADDRESS     Contract address of token_b (required for new pool deployment/initialization)
  ADMIN_ADDRESS       Pool administrator address (required for new pool deployment/initialization)
  ALLOW_UNINITIALIZED Set to "true" to deploy a new pool without initializing it (unsafe; default: false)

Make / Just Target:
  make deploy-testnet   (or: just deploy-testnet)
EOF
}

for arg in "$@"; do
  case "$arg" in
    -h|--help)
      usage
      exit 0
      ;;
  esac
done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib.sh
source "$SCRIPT_DIR/lib.sh"
cd "$ROOT_DIR"

STELLAR_NETWORK="${STELLAR_NETWORK:-testnet}"
require_safe_network "$STELLAR_NETWORK"

STELLAR_ACCOUNT="${STELLAR_ACCOUNT:-deployer}"
WASM_PATH="target/wasm32-unknown-unknown/release/amm_pool.wasm"
BUILD_COMMAND="cargo build --target wasm32-unknown-unknown --release --locked"



json_escape() {
  local value="$1"
  value="${value//\\/\\\\}"
  value="${value//\"/\\\"}"
  printf '%s' "$value"
}

deploy_key="$(pool_storage_key "$STELLAR_NETWORK" "$STELLAR_ACCOUNT")"
POOL_ID_FILE="target/pool-${deploy_key}.id"
PROVENANCE_FILE="target/pool-${deploy_key}.provenance.json"

require_stellar_cli

validate_network_name() {
  local net="$1"
  [[ -n "$net" ]] || fail "STELLAR_NETWORK must not be empty."
  [[ "$net" =~ ^[A-Za-z0-9._-]+$ ]] || fail "STELLAR_NETWORK contains invalid characters."
}

validate_account_alias() {
  local alias="$1"
  [[ -n "$alias" ]] || fail "STELLAR_ACCOUNT must not be empty."
  [[ "$alias" =~ ^[A-Za-z0-9._-]+$ ]] || fail "STELLAR_ACCOUNT alias contains invalid characters."
  if stellar keys address "$alias" >/dev/null 2>&1; then
    :
  else
    fail "STELLAR_ACCOUNT alias '$alias' is not configured in stellar keys."
  fi
}

validate_strkey_address() {
  local label="$1"
  local value="$2"
  local expected_prefix="$3"
  local upper

  [[ -n "$value" ]] || fail "$label is required."
  upper="$(printf '%s' "$value" | tr '[:lower:]' '[:upper:]')"
  case "$upper" in
    TODO*|CHANGEME*|"C..."|"G...")
      fail "$label contains a placeholder value; set a valid ${expected_prefix}... Stellar address."
      ;;
  esac
  if [[ "$expected_prefix" == "C" ]]; then
    [[ "$value" =~ ^C[A-Z2-7]{55}$ ]] || fail "$label must be a valid C... Soroban contract address."
  elif [[ "$expected_prefix" == "G" ]]; then
    [[ "$value" =~ ^G[A-Z2-7]{55}$ ]] || fail "$label must be a valid G... Stellar account address."
  else
    fail "Unsupported expected address prefix: $expected_prefix"
  fi
}

validate_pool_config() {
  local context="$1"
  local norm_a norm_b

  [[ -n "${TOKEN_A_ADDRESS:-}" && -n "${TOKEN_B_ADDRESS:-}" && -n "${ADMIN_ADDRESS:-}" ]] ||
    fail "TOKEN_A_ADDRESS, TOKEN_B_ADDRESS, and ADMIN_ADDRESS must be set before ${context}."
  validate_strkey_address "TOKEN_A_ADDRESS" "$TOKEN_A_ADDRESS" "C"
  validate_strkey_address "TOKEN_B_ADDRESS" "$TOKEN_B_ADDRESS" "C"
  validate_strkey_address "ADMIN_ADDRESS" "$ADMIN_ADDRESS" "G"

  norm_a="$(printf '%s' "$TOKEN_A_ADDRESS" | tr '[:lower:]' '[:upper:]')"
  norm_b="$(printf '%s' "$TOKEN_B_ADDRESS" | tr '[:lower:]' '[:upper:]')"
  if [[ "$norm_a" == "$norm_b" ]]; then
    fail "TOKEN_A_ADDRESS and TOKEN_B_ADDRESS must be distinct before ${context}."
  fi
}
validate_network_name "$STELLAR_NETWORK"
validate_account_alias "$STELLAR_ACCOUNT"


ALLOW_UNINITIALIZED="${ALLOW_UNINITIALIZED:-false}"

if [[ -n "${POOL_CONTRACT_ID:-}" ]]; then
  pool_id="$POOL_CONTRACT_ID"
  created=false
elif [[ -f "$POOL_ID_FILE" ]]; then
  IFS= read -r pool_id < "$POOL_ID_FILE"
  [[ -n "$pool_id" ]] || fail "Saved pool ID file is empty: $POOL_ID_FILE"
  created=false
else
  if [[ "$ALLOW_UNINITIALIZED" == "true" ]]; then
    printf 'Warning: ALLOW_UNINITIALIZED=true; deploying a new pool without initialization. An uninitialized pool can be front-run by anyone who learns the contract ID. Initialize before sharing it.\n' >&2
  else
    validate_pool_config "deployment"
  fi

  cargo build --target wasm32-unknown-unknown --release --locked
  [[ -f "$WASM_PATH" ]] || fail "Wasm artifact not found at $WASM_PATH"

  wasm_sha256="$(sha256_file "$WASM_PATH")"
  [[ -n "$wasm_sha256" ]] || fail "Failed to compute SHA-256 hash of $WASM_PATH"

  if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    source_commit="$(git rev-parse HEAD)"
    if [[ -n "$(git status --porcelain)" ]]; then
      source_commit="${source_commit}-dirty"
      printf 'Warning: working tree has uncommitted changes; build is not reproducible from commit alone.\n' >&2
    fi
  else
    source_commit="unknown"
  fi

  if command -v rustc >/dev/null 2>&1; then
    rust_toolchain="$(rustc --version)"
  else
    rust_toolchain="unknown"
  fi

  pool_id="$(stellar contract deploy \
    --wasm "$WASM_PATH" \
    --source "$STELLAR_ACCOUNT" \
    --network "$STELLAR_NETWORK")" || fail "Contract deployment failed."
  [[ -n "$pool_id" ]] || fail "Deployment returned an empty contract ID."
  mkdir -p "$(dirname "$POOL_ID_FILE")"
  printf '%s\n' "$pool_id" > "$POOL_ID_FILE"

  pool_key="$(pool_storage_key "$STELLAR_NETWORK" "$pool_id")"
  INITIALIZED_FILE="target/testnet-pool-${pool_key}.initialized"
  if [[ "$ALLOW_UNINITIALIZED" != "true" ]]; then
    stellar contract invoke \
      --id "$pool_id" \
      --source "$STELLAR_ACCOUNT" \
      --network "$STELLAR_NETWORK" \
      -- \
      initialize \
      --token_a "$TOKEN_A_ADDRESS" \
      --token_b "$TOKEN_B_ADDRESS" \
      --admin "$ADMIN_ADDRESS"
    touch_marker_file "$INITIALIZED_FILE"
    printf 'Pool initialized.\n'
  else
    printf 'Pool deployed but not initialized (ALLOW_UNINITIALIZED=true). Export TOKEN_A_ADDRESS, TOKEN_B_ADDRESS, ADMIN_ADDRESS, then rerun with INITIALIZE_POOL=true before sharing the contract ID.\n' >&2
  fi

  cat > "$PROVENANCE_FILE" <<EOF
{
  "network": "$(json_escape "$STELLAR_NETWORK")",
  "contract_address": "$(json_escape "$pool_id")",
  "provenance": {
    "source_commit": "$(json_escape "$source_commit")",
    "rust_toolchain": "$(json_escape "$rust_toolchain")",
    "build_command": "$(json_escape "$BUILD_COMMAND")",
    "wasm_artifact": "$(json_escape "$WASM_PATH")",
    "wasm_sha256": "$(json_escape "$wasm_sha256")"
  }
}
EOF
  created=true
fi

printf 'Pool contract ID: %s\n' "$pool_id"
if [[ "$created" == true ]]; then
  printf 'Provenance source commit: %s\n' "$source_commit"
  printf 'Provenance Rust toolchain: %s\n' "$rust_toolchain"
  printf 'Provenance build command: %s\n' "$BUILD_COMMAND"
  printf 'Provenance Wasm artifact: %s\n' "$WASM_PATH"
  printf 'Provenance Wasm SHA-256: %s\n' "$wasm_sha256"
  printf 'Provenance record written to: %s\n' "$PROVENANCE_FILE"
fi

mkdir -p target
pool_key="$(pool_storage_key "$STELLAR_NETWORK" "$pool_id")"
INITIALIZED_FILE="target/testnet-pool-${pool_key}.initialized"
if [[ "$created" != true && "${INITIALIZE_POOL:-false}" == true ]]; then
  validate_pool_config "initialization"
  if [[ -f "$INITIALIZED_FILE" ]]; then
    printf 'Pool initialization already recorded; skipping.\n'
  elif stellar contract invoke --id "$pool_id" --source "$STELLAR_ACCOUNT" --network "$STELLAR_NETWORK" --send=no -- get_pool_info >/dev/null 2>&1; then
    touch_marker_file "$INITIALIZED_FILE"
    printf 'Pool is already initialized on-chain; skipping.\n'
  else
    stellar contract invoke \
      --id "$pool_id" \
      --source "$STELLAR_ACCOUNT" \
      --network "$STELLAR_NETWORK" \
      -- \
      initialize \
      --token_a "$TOKEN_A_ADDRESS" \
      --token_b "$TOKEN_B_ADDRESS" \
      --admin "$ADMIN_ADDRESS"
    touch_marker_file "$INITIALIZED_FILE"
    printf 'Pool initialized.\n'
  fi
elif [[ "$created" != true && ! -f "$INITIALIZED_FILE" ]]; then
  printf 'Existing pool initialization was not checked. Set INITIALIZE_POOL=true with token and admin addresses to reconcile on-chain state.\n'
fi
