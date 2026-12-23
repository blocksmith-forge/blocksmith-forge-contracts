#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: ./scripts/verify-deployment.sh [--help | -h] [path/to/deployments.json]

Read-only Soroban state checks (--send=no). The deployment record distinguishes
the account that deployed the contract from the administrator configured in it.
EOF
}
for arg in "$@"; do case "$arg" in -h|--help) usage; exit 0 ;; esac; done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib.sh
source "$SCRIPT_DIR/lib.sh"
cd "$ROOT_DIR"

DEPLOYMENTS_FILE="${1:-deployments.json}"
STELLAR_ACCOUNT="${STELLAR_ACCOUNT:-deployer}"
EXPECTED_FEE_RATE="${EXPECTED_FEE_RATE:-30}"
[[ -f "$DEPLOYMENTS_FILE" ]] || fail "Deployments file not found: $DEPLOYMENTS_FILE"
PYTHON_BIN="$(command -v python3 || command -v python || true)"
[[ -n "$PYTHON_BIN" ]] || fail "python3 or python is required to parse $DEPLOYMENTS_FILE."

read_fields() {
  "$PYTHON_BIN" - "$DEPLOYMENTS_FILE" <<'PY'
import json, sys
with open(sys.argv[1], encoding="utf-8") as stream:
    data = json.load(stream)
contract = data.get("contract") or {}
tokens = data.get("tokens") or {}
ops = data.get("operations") or {}
values = [
    data.get("network", ""),
    contract.get("address", ""),
    contract.get("deployment_transaction_hash", ""),
    contract.get("initialization_transaction_hash", ""),
    data.get("rpc_url", ""),
    tokens.get("token_a", ""),
    tokens.get("token_b", ""),
    data.get("deployer", ""),
    data.get("admin", ""),
    data.get("status", ""),
    (ops.get("add_liquidity") or {}).get("transaction_hash", ""),
    (ops.get("swap") or {}).get("transaction_hash", ""),
    (ops.get("remove_liquidity") or {}).get("transaction_hash", ""),
]
if any("\t" in str(value) or "\n" in str(value) for value in values):
    raise SystemExit("Deployment metadata contains an invalid tab/newline value.")
print("\t".join(str(value) for value in values))
PY
}

IFS=$'\t' read -r NETWORK CONTRACT_ID DEPLOY_TX INIT_TX RPC_URL TOKEN_A TOKEN_B DEPLOYER ADMIN STATUS ADD_TX SWAP_TX REMOVE_TX < <(read_fields)

if [[ "$STATUS" == "not_deployed" ]] || [[ "$CONTRACT_ID" == TODO || -z "$CONTRACT_ID" || "$DEPLOY_TX" == TODO || "$INIT_TX" == TODO ]]; then
  printf 'STATUS: NOT_YET_DEPLOYED (%s contains placeholder evidence; no network calls made).\n' "$DEPLOYMENTS_FILE" >&2
  exit 2
fi
[[ "$STATUS" == "deployed_unverified" || "$STATUS" == "verified" ]] || fail "Unrecognized deployment status: ${STATUS:-missing}"
reject_todo_placeholders "Deployment record is incomplete; refusing verification." \
  "$NETWORK" "$CONTRACT_ID" "$TOKEN_A" "$TOKEN_B" "$DEPLOYER" "$ADMIN" "$DEPLOY_TX" "$INIT_TX"
[[ "$CONTRACT_ID" =~ ^C[A-Z2-7]{55}$ ]] || fail "Invalid contract address in deployment record."
[[ "$TOKEN_A" =~ ^C[A-Z2-7]{55}$ && "$TOKEN_B" =~ ^C[A-Z2-7]{55}$ ]] || fail "Invalid token contract address in deployment record."
[[ "$DEPLOYER" =~ ^G[A-Z2-7]{55}$ && "$ADMIN" =~ ^G[A-Z2-7]{55}$ ]] || fail "Deployer and admin must be valid G-addresses."
[[ "$TOKEN_A" != "$TOKEN_B" ]] || fail "Deployment record uses the same address for both tokens."
[[ "$DEPLOY_TX" =~ ^[[:xdigit:]]{64}$ && "$INIT_TX" =~ ^[[:xdigit:]]{64}$ ]] || fail "Malformed deployment or initialization transaction hash."
require_safe_network "$NETWORK"
require_stellar_cli
[[ -n "$RPC_URL" ]] || fail "Deployment record must include the authoritative Stellar RPC URL."
command -v curl >/dev/null 2>&1 || fail "curl is required to verify transactions against Stellar RPC."

verify_transaction() {
  local label="$1" hash="$2" response status
  response="$(curl --fail --silent --show-error "$RPC_URL" -H 'Content-Type: application/json' \
    --data "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"getTransaction\",\"params\":{\"hash\":\"$hash\",\"xdrFormat\":\"json\"}}")" || {
    printf '[FAIL] %s transaction lookup failed at Stellar RPC\n' "$label" >&2; failures=$((failures + 1)); return;
  }
  status="$(printf '%s' "$response" | "$PYTHON_BIN" -c 'import json,sys; print(json.load(sys.stdin).get("result", {}).get("status", "RPC_ERROR"))')" || status=RPC_ERROR
  case "$status" in
    SUCCESS) printf '[PASS] %s transaction %s: SUCCESS on Stellar RPC\n' "$label" "$hash" ;;
    FAILED|NOT_FOUND) printf '[FAIL] %s transaction %s: %s on Stellar RPC\n' "$label" "$hash" "$status" >&2; failures=$((failures + 1)) ;;
    *) printf '[FAIL] %s transaction lookup returned invalid status: %s\n' "$label" "$status" >&2; failures=$((failures + 1)) ;;
  esac
}
failures=0

invoke_ro() {
  local function_name="$1"
  stellar contract invoke --id "$CONTRACT_ID" --source "$STELLAR_ACCOUNT" \
    --network "$NETWORK" --send=no -- "$function_name"
}
normalize_val() { printf '%s' "$1" | tr -d '"[:space:]'; }
check_eq() {
  local label="$1" expected="$2" actual="$3"
  if [[ "$actual" == "$expected" ]]; then
    printf '[PASS] %s: %s\n' "$label" "$actual"
  else
    printf '[FAIL] %s: expected=%s actual=%s\n' "$label" "$expected" "$actual" >&2
    failures=$((failures + 1))
  fi
}

printf 'Verifying %s on %s (read-only; no transactions will be submitted).\n' "$CONTRACT_ID" "$NETWORK"
printf '[INFO] deployment submitter: %s\n' "$DEPLOYER"
printf '[INFO] configured pool administrator: %s\n' "$ADMIN"

verify_transaction deployment "$DEPLOY_TX"
verify_transaction initialization "$INIT_TX"

if actual_admin="$(invoke_ro get_admin 2>/dev/null)"; then
  check_eq "pool administrator" "$ADMIN" "$(normalize_val "$actual_admin")"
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
  check_eq "fee_rate" "$EXPECTED_FEE_RATE" "$(normalize_val "$actual_fee")"
else
  printf '[FAIL] get_fee_rate query failed\n' >&2
  failures=$((failures + 1))
fi

if actual_paused="$(invoke_ro get_paused 2>/dev/null)"; then
  printf '[INFO] paused: %s\n' "$(normalize_val "$actual_paused")"
else
  printf '[FAIL] get_paused query failed\n' >&2
  failures=$((failures + 1))
fi

if actual_pool_info="$(invoke_ro get_pool_info 2>/dev/null)"; then
  for token in "$TOKEN_A" "$TOKEN_B"; do
    if [[ "$actual_pool_info" == *"$token"* ]]; then
      printf '[PASS] configured token present: %s\n' "$token"
    else
      printf '[FAIL] configured token missing from pool info: %s\n' "$token" >&2
      failures=$((failures + 1))
    fi
  done
else
  printf '[FAIL] get_pool_info query failed\n' >&2
  failures=$((failures + 1))
fi

if (( failures > 0 )); then
  printf 'RESULT: FAIL (%d read-only state check(s) failed)\n' "$failures" >&2
  exit 1
fi
printf 'RESULT: PASS (on-chain pool configuration matches the deployment record).\n'
printf 'NOTE: Transaction hashes are format-checked here; independently confirm each hash on the Testnet explorer.\n'
