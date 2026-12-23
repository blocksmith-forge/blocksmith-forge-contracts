#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: ./scripts/deploy-testnet.sh [--help | -h]

Build and deploy the AMM to the selected Stellar network. By default a new
contract is initialized immediately. Set ALLOW_UNINITIALIZED=true only when
you intentionally need a separate initialization step.

Environment:
  STELLAR_NETWORK       Default: testnet
  STELLAR_ACCOUNT       Existing Stellar CLI identity; default: deployer
  POOL_CONTRACT_ID      Existing pool to inspect/reuse instead of deploying
  TOKEN_A_ADDRESS       Token A contract address
  TOKEN_B_ADDRESS       Token B contract address
  ADMIN_ADDRESS         Pool administrator account address
  INITIALIZE_POOL       Initialize an existing uninitialized pool when true
  ALLOW_UNINITIALIZED   Deploy without initialization when true (unsafe)
EOF
}

for arg in "$@"; do
  case "$arg" in -h|--help) usage; exit 0 ;; esac
done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib.sh
source "$SCRIPT_DIR/lib.sh"
cd "$ROOT_DIR"

STELLAR_NETWORK="${STELLAR_NETWORK:-testnet}"
STELLAR_ACCOUNT="${STELLAR_ACCOUNT:-deployer}"
ALLOW_UNINITIALIZED="${ALLOW_UNINITIALIZED:-false}"
INITIALIZE_POOL="${INITIALIZE_POOL:-false}"
WASM_PATH="target/wasm32-unknown-unknown/release/amm_pool.wasm"
BUILD_COMMAND="cargo build --target wasm32-unknown-unknown --release --locked"

require_safe_network "$STELLAR_NETWORK"
require_stellar_cli
[[ ! ("$ALLOW_UNINITIALIZED" == "true" && "$INITIALIZE_POOL" == "true") ]] ||
  fail "Do not combine ALLOW_UNINITIALIZED=true with INITIALIZE_POOL=true. Deploy first, then initialize the existing pool in a separate verified step."

validate_address() {
  local label="$1" value="$2" prefix="$3"
  [[ "$value" =~ ^${prefix}[A-Z2-7]{55}$ ]] ||
    fail "$label must be a valid ${prefix}-prefixed Stellar StrKey address."
}

validate_pool_config() {
  : "${TOKEN_A_ADDRESS:?Export TOKEN_A_ADDRESS.}"
  : "${TOKEN_B_ADDRESS:?Export TOKEN_B_ADDRESS.}"
  : "${ADMIN_ADDRESS:?Export ADMIN_ADDRESS.}"
  reject_todo_placeholders "Replace token/admin placeholders." "$TOKEN_A_ADDRESS" "$TOKEN_B_ADDRESS" "$ADMIN_ADDRESS"
  validate_address TOKEN_A_ADDRESS "$TOKEN_A_ADDRESS" C
  validate_address TOKEN_B_ADDRESS "$TOKEN_B_ADDRESS" C
  validate_address ADMIN_ADDRESS "$ADMIN_ADDRESS" G
  [[ "$TOKEN_A_ADDRESS" != "$TOKEN_B_ADDRESS" ]] ||
    fail "TOKEN_A_ADDRESS and TOKEN_B_ADDRESS must be different."
}

if stellar keys address "$STELLAR_ACCOUNT" >/dev/null 2>&1; then
  :
else
  fail "Stellar CLI identity '$STELLAR_ACCOUNT' is not configured."
fi

deploy_key="$(pool_storage_key "$STELLAR_NETWORK" "$STELLAR_ACCOUNT")"
POOL_ID_FILE="target/pool-${deploy_key}.id"
PROVENANCE_FILE="target/pool-${deploy_key}.provenance.json"
mkdir -p target

created=false
if [[ -n "${POOL_CONTRACT_ID:-}" ]]; then
  pool_id="$POOL_CONTRACT_ID"
elif [[ -f "$POOL_ID_FILE" ]]; then
  IFS= read -r pool_id < "$POOL_ID_FILE"
  [[ -n "$pool_id" ]] || fail "Saved pool ID file is empty: $POOL_ID_FILE"
else
  if [[ "$ALLOW_UNINITIALIZED" == "true" ]]; then
    printf 'Warning: ALLOW_UNINITIALIZED=true; deploying a new pool without initialization. An uninitialized pool can be front-run by anyone who learns the contract ID. Initialize before sharing it.\n' >&2
  else
    validate_pool_config "deployment"
  fi

  cargo build --target wasm32-unknown-unknown --release --locked
  [[ -s "$WASM_PATH" ]] || fail "WASM artifact missing or empty: $WASM_PATH"
  wasm_sha256="$(sha256_file "$WASM_PATH")"
  source_commit="$(git rev-parse HEAD 2>/dev/null || printf unknown)"
  if git rev-parse --is-inside-work-tree >/dev/null 2>&1 && [[ -n "$(git status --porcelain)" ]]; then
    source_commit="${source_commit}-dirty"
    printf 'Warning: working tree has uncommitted changes; build is not reproducible from commit alone.\n' >&2
  fi
  rust_toolchain="$(rustc --version 2>/dev/null || printf unknown)"

  pool_id="$(stellar contract deploy --wasm "$WASM_PATH" --source "$STELLAR_ACCOUNT" --network "$STELLAR_NETWORK")"
  reject_todo_placeholders "Stellar CLI returned an empty/placeholder contract ID." "$pool_id"
  validate_address "deployed contract ID" "$pool_id" C
  printf '%s\n' "$pool_id" > "$POOL_ID_FILE"
  created=true
  if [[ "$ALLOW_UNINITIALIZED" != "true" ]]; then
    stellar contract invoke --id "$pool_id" --source "$STELLAR_ACCOUNT" --network "$STELLAR_NETWORK" -- initialize \
      --token_a "$TOKEN_A_ADDRESS" --token_b "$TOKEN_B_ADDRESS" --admin "$ADMIN_ADDRESS"
    touch_marker_file "target/testnet-pool-$(pool_storage_key "$STELLAR_NETWORK" "$pool_id").initialized"
    printf 'Pool initialized successfully.\n'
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
fi

reject_todo_placeholders "Replace the pool contract placeholder." "$pool_id"
validate_address "POOL_CONTRACT_ID" "$pool_id" C
printf 'Pool contract ID: %s\n' "$pool_id"
if [[ "$created" == true ]]; then
  printf 'Provenance record: %s\n' "$PROVENANCE_FILE"
  printf 'Provenance source commit: %s\n' "$source_commit"
  printf 'Provenance Rust toolchain: %s\n' "$rust_toolchain"
  printf 'Provenance build command: %s\n' "$BUILD_COMMAND"
  printf 'Provenance Wasm artifact: %s\n' "$WASM_PATH"
  printf 'Provenance Wasm SHA-256: %s\n' "$wasm_sha256"
fi

mkdir -p target
pool_key="$(pool_storage_key "$STELLAR_NETWORK" "$pool_id")"
INITIALIZED_FILE="target/testnet-pool-${pool_key}.initialized"
if [[ "$created" != true && "${INITIALIZE_POOL:-false}" == true ]]; then
  validate_pool_config
  if [[ -f "$INITIALIZED_FILE" ]]; then
    printf 'Pool initialization already recorded; skipping.\n'
  elif stellar contract invoke --id "$pool_id" --source "$STELLAR_ACCOUNT" --network "$STELLAR_NETWORK" --send=no -- get_pool_info >/dev/null 2>&1; then
    touch_marker_file "$INITIALIZED_FILE"
    printf 'Pool is already initialized on-chain; skipping.\n'
  else
    set +e
    pool_info="$(stellar contract invoke --id "$pool_id" --source "$STELLAR_ACCOUNT" --network "$STELLAR_NETWORK" --send=no -- get_pool_info 2>&1)"
    query_rc=$?
    set -e
    if [[ "$query_rc" -eq 0 ]]; then
      touch_marker_file "$INITIALIZED_FILE"
      printf 'Pool is already initialized on-chain; initialize was not submitted.\n'
    elif grep -Eqi 'NotInitialized|ContractError\(2\)|error[^0-9]*2([^0-9]|$)' <<< "$pool_info"; then
      stellar contract invoke --id "$pool_id" --source "$STELLAR_ACCOUNT" --network "$STELLAR_NETWORK" -- initialize \
        --token_a "$TOKEN_A_ADDRESS" --token_b "$TOKEN_B_ADDRESS" --admin "$ADMIN_ADDRESS"
      touch_marker_file "$INITIALIZED_FILE"
      printf 'Pool initialized successfully.\n'
    else
      printf '%s\n' "$pool_info" >&2
      fail "Could not safely establish whether the existing pool is initialized. No initialize transaction was submitted."
    fi
  fi
elif [[ "$created" != true && ! -f "$INITIALIZED_FILE" ]]; then
  printf 'Existing pool initialization was not checked. Set INITIALIZE_POOL=true with token and admin addresses to reconcile on-chain state.\n'
fi
