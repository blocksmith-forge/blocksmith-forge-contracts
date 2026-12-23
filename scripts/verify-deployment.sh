#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: ./scripts/verify-deployment.sh [--help | -h] [path/to/deployments.json]

Purpose:
  Perform read-only (--send=no) Soroban contract queries against the network
  recorded in deployments.json and verify admin, token addresses, pause state,
  pool info, and default fee rate (30) without submitting any transactions.

Arguments:
  deployments.json   Optional path to deployment metadata (default: deployments.json)

Optional Environment Variables:
  STELLAR_ACCOUNT    CLI identity used for read-only simulation (default: deployer)
  EXPECTED_FEE_RATE  Expected fee rate in bps (default: 30)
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
if [[ -f "$SCRIPT_DIR/lib.sh" ]]; then
  # shellcheck source=scripts/lib.sh
  source "$SCRIPT_DIR/lib.sh"
  cd "$ROOT_DIR"
else
  ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
  cd "$ROOT_DIR"
  fail() {
    printf 'Error: %s\n' "$1" >&2
    exit 1
  }
  require_stellar_cli() {
    command -v stellar >/dev/null 2>&1 || fail "'stellar' CLI not found; install stellar-cli first."
  }
fi

DEPLOYMENTS_FILE="${1:-deployments.json}"
STELLAR_ACCOUNT="${STELLAR_ACCOUNT:-deployer}"
EXPECTED_FEE_RATE="${EXPECTED_FEE_RATE:-30}"

[[ -f "$DEPLOYMENTS_FILE" ]] || fail "Deployments file not found: $DEPLOYMENTS_FILE"
PYTHON_BIN="$(command -v python3 || command -v python || true)"
[[ -n "$PYTHON_BIN" ]] || fail "python3 or python is required to parse $DEPLOYMENTS_FILE."

read_fields() {
  "$PYTHON_BIN" - "$DEPLOYMENTS_FILE" <<'PY'
import json, sys
data = json.load(open(sys.argv[1], encoding="utf-8"))
contract = data.get("contract", {})
tokens = data.get("tokens", {})
vals = [
    data.get("network", ""),
    contract.get("address", ""),
    contract.get("deployment_transaction_hash", ""),
    contract.get("initialization_transaction_hash", ""),
    data.get("rpc_url", ""),
    tokens.get("token_a", ""),
    tokens.get("token_b", ""),
    data.get("deployer", ""),
    data.get("admin", ""),
]
print("\t".join(str(v) for v in vals))
PY
}

IFS=$'\t' read -r NETWORK CONTRACT_ID DEPLOY_TX INIT_TX RPC_URL TOKEN_A TOKEN_B DEPLOYER ADMIN < <(read_fields)

is_todo() {
  local v="${1:-}"
  [[ -z "$v" || "$v" == "TODO" || "$v" == TODO_* ]]
}

if is_todo "$CONTRACT_ID" || is_todo "$DEPLOY_TX" || is_todo "$INIT_TX" || is_todo "$TOKEN_A" || is_todo "$TOKEN_B" || is_todo "$DEPLOYER" || is_todo "$ADMIN"; then
  printf 'STATUS: NOT_YET_DEPLOYED (%s contains TODO/placeholder values; no network calls made).\n' "$DEPLOYMENTS_FILE" >&2
  exit 2
fi

[[ "$CONTRACT_ID" =~ ^C[A-Z2-7]{55}$ ]] || fail "Deployment record has an invalid contract address."
[[ "$TOKEN_A" =~ ^C[A-Z2-7]{55}$ && "$TOKEN_B" =~ ^C[A-Z2-7]{55}$ ]] || fail "Deployment record has an invalid token contract address."
[[ "$ADMIN" =~ ^G[A-Z2-7]{55}$ && "$DEPLOYER" =~ ^G[A-Z2-7]{55}$ ]] || fail "Deployment record must contain valid, distinct-role G... admin and deployer addresses."
[[ "$DEPLOY_TX" =~ ^[[:xdigit:]]{64}$ && "$INIT_TX" =~ ^[[:xdigit:]]{64}$ ]] || fail "Deployment record must contain valid 64-character deployment and initialization transaction hashes."

require_stellar_cli

[[ -n "$RPC_URL" ]] || fail "Deployment record must include the authoritative Stellar RPC URL."
command -v curl >/dev/null 2>&1 || fail "curl is required to verify transactions against Stellar RPC."

verify_transaction() {
  local label="$1" hash="$2" response status
  response="$(curl --fail --silent --show-error "$RPC_URL" \
    -H 'Content-Type: application/json' \
    --data "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"getTransaction\",\"params\":{\"hash\":\"$hash\",\"xdrFormat\":\"json\"}}")" || {
    printf '[FAIL] %s transaction lookup failed at Stellar RPC\n' "$label" >&2
    failures=$((failures + 1))
    return
  }
  status="$(printf '%s' "$response" | "$PYTHON_BIN" -c 'import json,sys; print(json.load(sys.stdin).get("result", {}).get("status", "RPC_ERROR"))')" || status=RPC_ERROR
  case "$status" in
    SUCCESS) printf '[PASS] %s transaction %s: SUCCESS on Stellar RPC\n' "$label" "$hash" ;;
    FAILED) printf '[FAIL] %s transaction %s: FAILED on Stellar RPC\n' "$label" "$hash" >&2; failures=$((failures + 1)) ;;
    NOT_FOUND) printf '[FAIL] %s transaction %s: NOT_FOUND on Stellar RPC\n' "$label" "$hash" >&2; failures=$((failures + 1)) ;;
    *) printf '[FAIL] %s transaction lookup returned invalid status: %s\n' "$label" "$status" >&2; failures=$((failures + 1)) ;;
  esac
}

failures=0

invoke_ro() {
  local fn_name="$1"
  stellar contract invoke \
    --id "$CONTRACT_ID" \
    --source "$STELLAR_ACCOUNT" \
    --network "$NETWORK" \
    --send=no \
    -- \
    "$fn_name"
}

check_eq() {
  local label="$1"
  local expected="$2"
  local actual="$3"
  if [[ "$actual" == "$expected" ]]; then
    printf '[PASS] %s: %s\n' "$label" "$actual"
  else
    printf '[FAIL] %s: expected=%s actual=%s\n' "$label" "$expected" "$actual" >&2
    failures=$((failures + 1))
  fi
}

normalize_val() {
  printf '%s' "$1" | tr -d '"' | tr -d '[:space:]'
}

printf 'Verifying contract %s on %s (read-only, --send=no)...\n' "$CONTRACT_ID" "$NETWORK"

verify_transaction deployment "$DEPLOY_TX"
verify_transaction initialization "$INIT_TX"

if actual_admin="$(invoke_ro get_admin 2>/dev/null)"; then
  actual_admin="$(normalize_val "$actual_admin")"
  check_eq "pool admin" "$ADMIN" "$actual_admin"
else
  printf '[FAIL] get_admin query failed\n' >&2
  failures=$((failures + 1))
fi

if [[ "$DEPLOYER" =~ ^G[A-Z2-7]{55}$ ]]; then
  printf '[PASS] deployer account address is structurally valid\n'
else
  printf '[FAIL] deployer must be a G... account address\n' >&2
  failures=$((failures + 1))
fi

if actual_fee="$(invoke_ro get_fee_rate 2>/dev/null)"; then
  actual_fee="$(normalize_val "$actual_fee")"
  check_eq "fee_rate" "$EXPECTED_FEE_RATE" "$actual_fee"
else
  printf '[FAIL] get_fee_rate query failed\n' >&2
  failures=$((failures + 1))
fi

if actual_paused="$(invoke_ro get_paused 2>/dev/null)"; then
  actual_paused="$(normalize_val "$actual_paused")"
  printf '[INFO] paused: %s\n' "$actual_paused"
else
  printf '[FAIL] get_paused query failed\n' >&2
  failures=$((failures + 1))
fi

if actual_pool_info="$(invoke_ro get_pool_info 2>/dev/null)"; then
  printf '[INFO] pool_info: %s\n' "$actual_pool_info"
  if [[ "$actual_pool_info" == *"$TOKEN_A"* ]]; then
    printf '[PASS] token_a present in get_pool_info\n'
  else
    printf '[FAIL] token_a missing from get_pool_info (expected %s)\n' "$TOKEN_A" >&2
    failures=$((failures + 1))
  fi
  if [[ "$actual_pool_info" == *"$TOKEN_B"* ]]; then
    printf '[PASS] token_b present in get_pool_info\n'
  else
    printf '[FAIL] token_b missing from get_pool_info (expected %s)\n' "$TOKEN_B" >&2
    failures=$((failures + 1))
  fi
else
  printf '[FAIL] get_pool_info query failed\n' >&2
  failures=$((failures + 1))
fi

if (( failures > 0 )); then
  printf 'RESULT: FAIL (%d check(s) failed)\n' "$failures" >&2
  exit 1
fi

printf 'RESULT: PASS\n'
