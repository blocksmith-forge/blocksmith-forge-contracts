#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DEPLOY_SCRIPT="$REPO_ROOT/scripts/deploy-testnet.sh"
INTERACT_SCRIPT="$REPO_ROOT/scripts/interact-testnet.sh"
VERIFY_SCRIPT="$REPO_ROOT/scripts/verify-deployment.sh"
TMP_ROOT="$(mktemp -d)"
trap 'rm -rf "$TMP_ROOT"' EXIT

PASS_COUNT=0
FAIL_COUNT=0
POOL_ID="C$(printf 'A%.0s' {1..55})"
TOKEN_A="C$(printf 'B%.0s' {1..55})"
TOKEN_B="C$(printf 'D%.0s' {1..55})"
ADMIN="G$(printf 'E%.0s' {1..55})"
POOL_KEY="$(printf 'testnet:%s' "$POOL_ID" | sha256sum | cut -c1-16)"
INIT_MARKER="$REPO_ROOT/target/testnet-pool-$POOL_KEY.initialized"

setup_mock() {
  local dir="$TMP_ROOT/$1"
  mkdir -p "$dir/bin" "$dir/repo"
  cat > "$dir/bin/stellar" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "$MOCK_STELLAR_LOG"
if [[ "${MOCK_FAIL_ON:-}" != "" && "$*" == *"$MOCK_FAIL_ON"* ]]; then
  exit 31
fi
if [[ "${1:-} ${2:-}" == "keys address" ]]; then
  echo "$MOCK_ACCOUNT_ADDRESS"
elif [[ "${1:-} ${2:-}" == "contract invoke" && "$*" == *"get_pool_info"* ]]; then
  if [[ "${MOCK_POOL_INITIALIZED:-true}" == true ]]; then
    echo '{"token_a":"mock","token_b":"mock"}'
  elif [[ "${MOCK_POOL_INITIALIZED}" == unknown ]]; then
    echo 'RPC unavailable' >&2; exit 1
  else
    echo 'ContractError(2): NotInitialized' >&2; exit 1
  fi
elif [[ "${1:-} ${2:-}" == "contract invoke" && "$*" == *"add_liquidity"* ]]; then
  echo '9000'
else
  echo 'mock-ok'
fi
MOCK
  chmod +x "$dir/bin/stellar"
  : > "$dir/stellar.log"
  printf '%s' "$dir"
}

run_test() {
  local name="$1"; shift
  if "$@"; then
    printf 'PASS: %s\n' "$name"
    PASS_COUNT=$((PASS_COUNT + 1))
  else
    printf 'FAIL: %s\n' "$name" >&2
    FAIL_COUNT=$((FAIL_COUNT + 1))
  fi
}

test_deploy_missing_configuration() {
  local sb; sb="$(setup_mock missing-config)"
  if PATH="$sb/bin:$PATH" MOCK_STELLAR_LOG="$sb/stellar.log" MOCK_ACCOUNT_ADDRESS="$ADMIN" \
    STELLAR_ACCOUNT=deployer STELLAR_NETWORK=testnet ALLOW_UNINITIALIZED=false \
    bash "$DEPLOY_SCRIPT" >"$sb/out" 2>&1; then return 1; fi
  ! grep -q 'contract ' "$sb/stellar.log"
}

test_existing_initialized_pool_is_not_initialized_again() {
  local sb; sb="$(setup_mock initialized)"
  rm -f "$INIT_MARKER"
  if ! PATH="$sb/bin:$PATH" MOCK_STELLAR_LOG="$sb/stellar.log" MOCK_ACCOUNT_ADDRESS="$ADMIN" \
    POOL_CONTRACT_ID="$POOL_ID" INITIALIZE_POOL=true TOKEN_A_ADDRESS="$TOKEN_A" TOKEN_B_ADDRESS="$TOKEN_B" ADMIN_ADDRESS="$ADMIN" \
    STELLAR_ACCOUNT=deployer STELLAR_NETWORK=testnet bash "$DEPLOY_SCRIPT" >"$sb/out" 2>&1; then return 1; fi
  local result=0
  grep -q 'get_pool_info' "$sb/stellar.log" || result=$?
  if grep -q ' initialize ' "$sb/stellar.log"; then result=1; fi
  rm -f "$INIT_MARKER"
  return "$result"
}

test_existing_uninitialized_pool_is_initialized() {
  local sb; sb="$(setup_mock uninitialized)"
  rm -f "$INIT_MARKER"
  if PATH="$sb/bin:$PATH" MOCK_STELLAR_LOG="$sb/stellar.log" MOCK_ACCOUNT_ADDRESS="$ADMIN" MOCK_POOL_INITIALIZED=false \
    POOL_CONTRACT_ID="$POOL_ID" INITIALIZE_POOL=true TOKEN_A_ADDRESS="$TOKEN_A" TOKEN_B_ADDRESS="$TOKEN_B" ADMIN_ADDRESS="$ADMIN" \
    STELLAR_ACCOUNT=deployer STELLAR_NETWORK=testnet bash "$DEPLOY_SCRIPT" >"$sb/out" 2>&1; then :; else cat "$sb/out" >&2; cat "$sb/stellar.log" >&2; return 1; fi
  local result=0
  grep -q 'initialize ' "$sb/stellar.log" || result=$?
  rm -f "$INIT_MARKER"
  return "$result"
}

test_unknown_initialization_state_fails_closed() {
  local sb; sb="$(setup_mock unknown-state)"
  rm -f "$INIT_MARKER"
  if PATH="$sb/bin:$PATH" MOCK_STELLAR_LOG="$sb/stellar.log" MOCK_ACCOUNT_ADDRESS="$ADMIN" MOCK_POOL_INITIALIZED=unknown \
    POOL_CONTRACT_ID="$POOL_ID" INITIALIZE_POOL=true TOKEN_A_ADDRESS="$TOKEN_A" TOKEN_B_ADDRESS="$TOKEN_B" ADMIN_ADDRESS="$ADMIN" \
    STELLAR_ACCOUNT=deployer STELLAR_NETWORK=testnet bash "$DEPLOY_SCRIPT" >"$sb/out" 2>&1; then return 1; fi
  local result=0
  grep -q 'get_pool_info' "$sb/stellar.log" || result=$?
  if grep -q ' initialize ' "$sb/stellar.log"; then result=1; fi
  rm -f "$INIT_MARKER"
  return "$result"
}

test_interact_missing_configuration() {
  local sb; sb="$(setup_mock interact-missing)"
  if PATH="$sb/bin:$PATH" MOCK_STELLAR_LOG="$sb/stellar.log" MOCK_ACCOUNT_ADDRESS="$ADMIN" \
    STELLAR_ACCOUNT=deployer POOL_CONTRACT_ID="$POOL_ID" TOKEN_A_ADDRESS="$TOKEN_A" LEDGER_DEADLINE=123 \
    bash "$INTERACT_SCRIPT" >"$sb/out" 2>&1; then return 1; fi
  [[ ! -s "$sb/stellar.log" ]]
}

test_partial_interaction_leaves_started_marker() {
  local sb; sb="$(setup_mock partial)"
  if PATH="$sb/bin:$PATH" MOCK_STELLAR_LOG="$sb/stellar.log" MOCK_ACCOUNT_ADDRESS="$ADMIN" MOCK_FAIL_ON=swap_exact_tokens_for_tokens \
    STELLAR_ACCOUNT=deployer STELLAR_NETWORK=testnet POOL_CONTRACT_ID="$POOL_ID" TOKEN_A_ADDRESS="$TOKEN_A" TOKEN_B_ADDRESS="$TOKEN_B" \
    LEDGER_DEADLINE=123 CALLER_ADDRESS="$ADMIN" bash "$INTERACT_SCRIPT" >"$sb/out" 2>&1; then return 1; fi
  local key; key="$(printf 'testnet:%s' "$POOL_ID" | sha256sum | cut -c1-16)"
  local started="$REPO_ROOT/target/testnet-interact-$key.started" done="$REPO_ROOT/target/testnet-interact-$key.done"
  [[ -f "$started" && ! -f "$done" ]]
  rm -f "$started" "$done"
}

setup_verify_mock() {
  local dir="$TMP_ROOT/verify-$1"
  mkdir -p "$dir/bin"
  cat > "$dir/bin/curl" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail
case "$*" in
  *"$(printf 'a%.0s' {1..64})"*) status="${MOCK_DEPLOY_STATUS:-SUCCESS}" ;;
  *"$(printf 'b%.0s' {1..64})"*) status="${MOCK_INIT_STATUS:-SUCCESS}" ;;
  *) exit 2 ;;
esac
printf '{"jsonrpc":"2.0","result":{"status":"%s"}}\n' "$status"
MOCK
  cat > "$dir/bin/stellar" <<'MOCK'
#!/usr/bin/env bash
case "$*" in
  *get_admin*) printf 'G%s\n' "$(printf 'E%.0s' {1..55})" ;;
  *get_fee_rate*) echo 30 ;;
  *get_paused*) echo false ;;
  *get_pool_info*) printf '{"token_a":"C%s","token_b":"C%s"}\n' "$(printf 'B%.0s' {1..55})" "$(printf 'D%.0s' {1..55})" ;;
  *) exit 2 ;;
esac
MOCK
  chmod +x "$dir/bin/curl" "$dir/bin/stellar"
  python3 - "$dir/deployments.json" <<'PY'
import json, sys
data = {
 "network":"testnet", "rpc_url":"https://soroban-testnet.stellar.org", "status":"deployed_unverified",
 "contract":{"address":"C"+"A"*55,"deployment_transaction_hash":"a"*64,"initialization_transaction_hash":"b"*64},
 "tokens":{"token_a":"C"+"B"*55,"token_b":"C"+"D"*55},
 "deployer":"G"+"E"*55,"admin":"G"+"E"*55
}
json.dump(data, open(sys.argv[1], "w"))
PY
  printf '%s' "$dir"
}

test_verify_successful_transactions() {
  local sb; sb="$(setup_verify_mock success)"
  PATH="$sb/bin:$PATH" bash "$VERIFY_SCRIPT" "$sb/deployments.json" >"$sb/out" 2>&1 &&
    grep -q 'deployment transaction .*SUCCESS' "$sb/out" &&
    grep -q 'initialization transaction .*SUCCESS' "$sb/out" &&
    grep -q 'RESULT: PASS' "$sb/out"
}

test_verify_failed_transaction() {
  local sb; sb="$(setup_verify_mock failed)"
  if PATH="$sb/bin:$PATH" MOCK_DEPLOY_STATUS=FAILED bash "$VERIFY_SCRIPT" "$sb/deployments.json" >"$sb/out" 2>&1; then return 1; fi
  grep -q 'deployment transaction .*FAILED' "$sb/out" && grep -q 'RESULT: FAIL' "$sb/out"
}

test_verify_missing_transaction() {
  local sb; sb="$(setup_verify_mock missing)"
  if PATH="$sb/bin:$PATH" MOCK_INIT_STATUS=NOT_FOUND bash "$VERIFY_SCRIPT" "$sb/deployments.json" >"$sb/out" 2>&1; then return 1; fi
  grep -q 'initialization transaction .*NOT_FOUND' "$sb/out" && grep -q 'RESULT: FAIL' "$sb/out"
}

run_test 'deployment refuses missing configuration before CLI calls' test_deploy_missing_configuration
run_test 'already initialized pool is never initialized again' test_existing_initialized_pool_is_not_initialized_again
run_test 'existing uninitialized pool can be initialized once' test_existing_uninitialized_pool_is_initialized
run_test 'unknown initialization state fails closed without a transaction' test_unknown_initialization_state_fails_closed
run_test 'interaction refuses missing token configuration before CLI calls' test_interact_missing_configuration
run_test 'partial interaction preserves started marker and blocks completion' test_partial_interaction_leaves_started_marker
run_test 'deployment and initialization transactions must both succeed' test_verify_successful_transactions
run_test 'failed transaction is rejected' test_verify_failed_transaction
run_test 'missing transaction is rejected' test_verify_missing_transaction

printf 'Summary: %d passed, %d failed\n' "$PASS_COUNT" "$FAIL_COUNT"
[[ "$FAIL_COUNT" -eq 0 ]]
