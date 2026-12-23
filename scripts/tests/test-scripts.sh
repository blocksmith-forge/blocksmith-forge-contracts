#!/usr/bin/env bash
set -euo pipefail

SOURCE_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TMP_ROOT="$(mktemp -d)"
trap 'rm -rf "$TMP_ROOT"' EXIT
TEST_ROOT="$TMP_ROOT/repo"
mkdir -p "$TEST_ROOT/scripts" "$TMP_ROOT/bin"
cp "$SOURCE_ROOT"/scripts/*.sh "$TEST_ROOT/scripts/"

PASS=0
FAIL=0
POOL_ID="C$(printf '%055d' 0 | tr '0' 'A')"
UNINITIALIZED_POOL_ID="C$(printf '%055d' 0 | tr '0' 'E')"
UNKNOWN_POOL_ID="C$(printf '%055d' 0 | tr '0' 'F')"
TOKEN_A="C$(printf '%055d' 0 | tr '0' 'B')"
TOKEN_B="C$(printf '%055d' 0 | tr '0' 'C')"
CALLER="G$(printf '%055d' 0 | tr '0' 'D')"

cat > "$TMP_ROOT/bin/stellar" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "${MOCK_STELLAR_LOG:?}"
case "$*" in
  "keys address "*)
    printf '%s\n' "${MOCK_CALLER_ADDRESS}"
    ;;
  *"--send=no -- get_pool_info"*)
    if [[ "${MOCK_POOL_STATE:-initialized}" == "initialized" ]]; then
      printf 'pool-info token_a token_b\n'
    elif [[ "${MOCK_POOL_STATE}" == "uninitialized" ]]; then
      printf 'ContractError(2): NotInitialized\n' >&2
      exit 1
    else
      printf 'RPC unavailable\n' >&2
      exit 1
    fi
    ;;
  *" -- initialize "*)
    printf 'initialized\n'
    ;;
  *" -- add_liquidity "*)
    [[ "${MOCK_FAIL_ON:-}" != "add_liquidity" ]] || exit 41
    printf '123456\n'
    ;;
  *" -- swap_exact_tokens_for_tokens "*)
    [[ "${MOCK_FAIL_ON:-}" != "swap_exact_tokens_for_tokens" ]] || exit 42
    printf '987\n'
    ;;
  *" -- remove_liquidity "*)
    [[ "${MOCK_FAIL_ON:-}" != "remove_liquidity" ]] || exit 43
    printf 'removed\n'
    ;;
  *)
    printf 'mock-ok\n'
    ;;
esac
MOCK
chmod +x "$TMP_ROOT/bin/stellar"

run() {
  local name="$1"; shift
  if "$@"; then
    printf 'PASS: %s\n' "$name"
    PASS=$((PASS + 1))
  else
    printf 'FAIL: %s\n' "$name" >&2
    FAIL=$((FAIL + 1))
  fi
}
assert_no_initialize() {
  ! grep -q -- '-- initialize' "$1"
}
assert_has_initialize() {
  grep -q -- '-- initialize' "$1"
}

test_shared_helpers() {
  # shellcheck source=../lib.sh
  source "$TEST_ROOT/scripts/lib.sh"
  [[ "$ROOT_DIR" == "$TEST_ROOT" ]] &&
    [[ "$(pool_storage_key testnet "$POOL_ID")" =~ ^[a-f0-9]{16}$ ]] &&
    [[ "$(json_escape 'a"b') " == 'a\"b ' ]]
}

test_existing_initialized_pool_is_not_initialized_again() {
  local log="$TMP_ROOT/initialized.log"
  : > "$log"
  PATH="$TMP_ROOT/bin:$PATH" MOCK_STELLAR_LOG="$log" MOCK_CALLER_ADDRESS="$CALLER" \
    MOCK_POOL_STATE=initialized POOL_CONTRACT_ID="$POOL_ID" INITIALIZE_POOL=true \
    TOKEN_A_ADDRESS="$TOKEN_A" TOKEN_B_ADDRESS="$TOKEN_B" ADMIN_ADDRESS="$CALLER" \
    bash "$TEST_ROOT/scripts/deploy-testnet.sh" >/dev/null
  assert_no_initialize "$log"
}

test_uninitialized_pool_is_initialized_once() {
  local log="$TMP_ROOT/uninitialized.log"
  : > "$log"
  PATH="$TMP_ROOT/bin:$PATH" MOCK_STELLAR_LOG="$log" MOCK_CALLER_ADDRESS="$CALLER" \
    MOCK_POOL_STATE=uninitialized POOL_CONTRACT_ID="$UNINITIALIZED_POOL_ID" INITIALIZE_POOL=true \
    TOKEN_A_ADDRESS="$TOKEN_A" TOKEN_B_ADDRESS="$TOKEN_B" ADMIN_ADDRESS="$CALLER" \
    bash "$TEST_ROOT/scripts/deploy-testnet.sh" >/dev/null
  assert_has_initialize "$log"
}

test_missing_configuration_fails_before_invoke() {
  local log="$TMP_ROOT/missing-config.log"
  : > "$log"
  if PATH="$TMP_ROOT/bin:$PATH" MOCK_STELLAR_LOG="$log" MOCK_CALLER_ADDRESS="$CALLER" \
    POOL_CONTRACT_ID="$POOL_ID" INITIALIZE_POOL=true \
    bash "$TEST_ROOT/scripts/deploy-testnet.sh" >/dev/null 2>&1; then
    return 1
  fi
  ! grep -q 'contract invoke' "$log"
}

test_unknown_pool_query_fails_closed() {
  local log="$TMP_ROOT/unknown-state.log"
  : > "$log"
  if PATH="$TMP_ROOT/bin:$PATH" MOCK_STELLAR_LOG="$log" MOCK_CALLER_ADDRESS="$CALLER" \
    MOCK_POOL_STATE=unknown POOL_CONTRACT_ID="$UNKNOWN_POOL_ID" INITIALIZE_POOL=true \
    TOKEN_A_ADDRESS="$TOKEN_A" TOKEN_B_ADDRESS="$TOKEN_B" ADMIN_ADDRESS="$CALLER" \
    bash "$TEST_ROOT/scripts/deploy-testnet.sh" >/dev/null 2>&1; then
    return 1
  fi
  assert_no_initialize "$log"
}

test_partial_interaction_blocks_retry() {
  local log="$TMP_ROOT/partial.log" key started
  : > "$log"
  key="$(source "$TEST_ROOT/scripts/lib.sh"; pool_storage_key testnet "$POOL_ID")"
  started="$TEST_ROOT/target/testnet-interact-${key}.started"
  if PATH="$TMP_ROOT/bin:$PATH" MOCK_STELLAR_LOG="$log" MOCK_CALLER_ADDRESS="$CALLER" \
    MOCK_FAIL_ON=swap_exact_tokens_for_tokens POOL_CONTRACT_ID="$POOL_ID" \
    TOKEN_A_ADDRESS="$TOKEN_A" TOKEN_B_ADDRESS="$TOKEN_B" CALLER_ADDRESS="$CALLER" \
    LEDGER_DEADLINE=999999 bash "$TEST_ROOT/scripts/interact-testnet.sh" >/dev/null 2>&1; then
    return 1
  fi
  [[ -f "$started" ]] || return 1
  local calls_before
  calls_before="$(grep -c 'add_liquidity' "$log")"
  if PATH="$TMP_ROOT/bin:$PATH" MOCK_STELLAR_LOG="$log" MOCK_CALLER_ADDRESS="$CALLER" \
    POOL_CONTRACT_ID="$POOL_ID" TOKEN_A_ADDRESS="$TOKEN_A" TOKEN_B_ADDRESS="$TOKEN_B" \
    CALLER_ADDRESS="$CALLER" LEDGER_DEADLINE=999999 \
    bash "$TEST_ROOT/scripts/interact-testnet.sh" >/dev/null 2>&1; then
    return 1
  fi
  [[ "$(grep -c 'add_liquidity' "$log")" == "$calls_before" ]]
}

run "shared helper functions and ROOT_DIR" test_shared_helpers
run "initialized pool is never initialized again" test_existing_initialized_pool_is_not_initialized_again
run "known uninitialized pool is initialized" test_uninitialized_pool_is_initialized_once
run "missing configuration fails before contract invocation" test_missing_configuration_fails_before_invoke
run "ambiguous read-only pool query fails closed" test_unknown_pool_query_fails_closed
run "partial interaction blocks duplicate retry" test_partial_interaction_blocks_retry

printf 'Summary: %d passed, %d failed\n' "$PASS" "$FAIL"
[[ "$FAIL" -eq 0 ]]
