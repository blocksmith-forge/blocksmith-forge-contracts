#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: ./scripts/interact-testnet.sh [--help | -h]

Runs read/query, add-liquidity, token-A-to-token-B swap, and remove-liquidity
against an already initialized pool. A partial run is deliberately blocked
until its on-chain state has been inspected by an operator.
EOF
}
for arg in "$@"; do case "$arg" in -h|--help) usage; exit 0 ;; esac; done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib.sh
source "$SCRIPT_DIR/lib.sh"
cd "$ROOT_DIR"

STELLAR_NETWORK="${STELLAR_NETWORK:-testnet}"
STELLAR_ACCOUNT="${STELLAR_ACCOUNT:-deployer}"
POOL_CONTRACT_ID="${POOL_CONTRACT_ID:?Export POOL_CONTRACT_ID.}"
TOKEN_A_ADDRESS="${TOKEN_A_ADDRESS:?Export TOKEN_A_ADDRESS.}"
TOKEN_B_ADDRESS="${TOKEN_B_ADDRESS:?Export TOKEN_B_ADDRESS.}"
LEDGER_DEADLINE="${LEDGER_DEADLINE:?Export a near-term LEDGER_DEADLINE.}"
CALLER_ADDRESS="${CALLER_ADDRESS:-}"

require_safe_network "$STELLAR_NETWORK"
require_stellar_cli
CALLER_ADDRESS="${CALLER_ADDRESS:-$(stellar keys address "$STELLAR_ACCOUNT")}"
reject_todo_placeholders "Replace all TODO/placeholder values before interaction." \
  "$POOL_CONTRACT_ID" "$TOKEN_A_ADDRESS" "$TOKEN_B_ADDRESS" "$CALLER_ADDRESS"
[[ "$POOL_CONTRACT_ID" =~ ^C[A-Z2-7]{55}$ ]] || fail "POOL_CONTRACT_ID is not a valid contract address."
[[ "$TOKEN_A_ADDRESS" =~ ^C[A-Z2-7]{55}$ ]] || fail "TOKEN_A_ADDRESS is not a valid contract address."
[[ "$TOKEN_B_ADDRESS" =~ ^C[A-Z2-7]{55}$ ]] || fail "TOKEN_B_ADDRESS is not a valid contract address."
[[ "$CALLER_ADDRESS" =~ ^G[A-Z2-7]{55}$ ]] || fail "CALLER_ADDRESS is not a valid account address."
[[ "$TOKEN_A_ADDRESS" != "$TOKEN_B_ADDRESS" ]] || fail "Token addresses must be distinct."
[[ "$LEDGER_DEADLINE" =~ ^[0-9]+$ ]] || fail "LEDGER_DEADLINE must be a ledger sequence number."
stellar keys address "$STELLAR_ACCOUNT" >/dev/null 2>&1 ||
  fail "Stellar CLI identity '$STELLAR_ACCOUNT' is not configured."

pool_key="$(pool_storage_key "$STELLAR_NETWORK" "$POOL_CONTRACT_ID")"
mkdir -p target
done_file="target/testnet-interact-${pool_key}.done"
started_file="target/testnet-interact-${pool_key}.started"
[[ ! -f "$done_file" ]] || { printf 'Demo already completed for this pool; skipping.\n'; exit 0; }
[[ ! -f "$started_file" ]] ||
  fail "A previous interaction stopped partway through. Inspect the Testnet ledger and pool state before manually clearing $started_file."

touch_marker_file "$started_file"
trap 'printf "Interaction stopped before completion. Inspect the ledger before retrying.\n" >&2' ERR

printf '==> Checking initialized pool state\n'
stellar contract invoke --id "$POOL_CONTRACT_ID" --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK" --send=no -- get_pool_info

printf '==> Adding liquidity\n'
LP_MINTED="$(stellar contract invoke --id "$POOL_CONTRACT_ID" --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK" -- add_liquidity \
  --provider "$CALLER_ADDRESS" --amount_a "${AMOUNT_A:-100000}" \
  --amount_b "${AMOUNT_B:-100000}" --amount_a_min "${AMOUNT_A_MIN:-99000}" \
  --amount_b_min "${AMOUNT_B_MIN:-99000}" --deadline "$LEDGER_DEADLINE")"
LP_MINTED_CLEAN="$(printf '%s' "$LP_MINTED" | tr -d '"[:space:]')"
if [[ ! "$LP_MINTED_CLEAN" =~ ^[0-9]+$ ]]; then
  matches="$(grep -oE '[0-9]+' <<< "$LP_MINTED" || true)"
  count="$(grep -c . <<< "$matches" || true)"
  [[ "$count" -eq 1 ]] || fail "Could not unambiguously parse minted LP shares. Raw CLI output: $LP_MINTED"
  LP_MINTED_CLEAN="$matches"
fi
[[ "$LP_MINTED_CLEAN" =~ ^[0-9]+$ ]] || fail "Invalid LP shares result."
printf 'LP shares minted: %s\n' "$LP_MINTED_CLEAN"

printf '==> Swapping token A for token B\n'
stellar contract invoke --id "$POOL_CONTRACT_ID" --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK" -- swap_exact_tokens_for_tokens \
  --trader "$CALLER_ADDRESS" --token_in "$TOKEN_A_ADDRESS" \
  --amount_in "${SWAP_AMOUNT_IN:-1000}" --amount_out_min "${SWAP_AMOUNT_OUT_MIN:-1}" \
  --deadline "$LEDGER_DEADLINE"

printf '==> Removing demo liquidity\n'
stellar contract invoke --id "$POOL_CONTRACT_ID" --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK" -- remove_liquidity \
  --provider "$CALLER_ADDRESS" --lp_token_amount "$LP_MINTED_CLEAN" \
  --amount_a_min "${REMOVE_AMOUNT_A_MIN:-1}" --amount_b_min "${REMOVE_AMOUNT_B_MIN:-1}" \
  --deadline "$LEDGER_DEADLINE"

mv "$started_file" "$done_file"
trap - ERR
printf 'Interaction flow completed. Preserve CLI output and verify each transaction independently.\n'
