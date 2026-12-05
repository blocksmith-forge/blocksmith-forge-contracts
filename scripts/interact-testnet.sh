#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

STELLAR_NETWORK="${STELLAR_NETWORK:-testnet}"
STELLAR_ACCOUNT="${STELLAR_ACCOUNT:-deployer}"
POOL_CONTRACT_ID="${POOL_CONTRACT_ID:?Export POOL_CONTRACT_ID.}"
TOKEN_A_ADDRESS="${TOKEN_A_ADDRESS:?Export TOKEN_A_ADDRESS.}"
LEDGER_DEADLINE="${LEDGER_DEADLINE:?Export a near-term LEDGER_DEADLINE.}"

fail() {
  printf 'Error: %s\n' "$1" >&2
  exit 1
}

command -v stellar >/dev/null 2>&1 || fail "'stellar' CLI not found; install stellar-cli first."
CALLER_ADDRESS="${CALLER_ADDRESS:-$(stellar keys address "$STELLAR_ACCOUNT")}"
[[ "$POOL_CONTRACT_ID" != TODO_* && "$TOKEN_A_ADDRESS" != TODO_* ]] ||
  fail "Replace TODO placeholders before running the demo."
[[ "$LEDGER_DEADLINE" =~ ^[0-9]+$ ]] || fail "LEDGER_DEADLINE must be a ledger sequence number."

pool_key="$(printf '%s:%s' "$STELLAR_NETWORK" "$POOL_CONTRACT_ID" | sha256sum | cut -d ' ' -f1)"
mkdir -p target
done_file="target/testnet-interact-${pool_key}.done"
started_file="target/testnet-interact-${pool_key}.started"
[[ ! -f "$done_file" ]] || { printf 'Demo already completed for this pool; skipping.\n'; exit 0; }
[[ ! -f "$started_file" ]] || fail "A prior demo attempt stopped partway through. Inspect the ledger and remove $started_file only when safe to retry."
: > "$started_file"
trap 'printf "Demo stopped before completion; inspect the ledger before retrying.\\n" >&2' ERR

printf '==> Querying pool info\n'
stellar contract invoke \
  --id "$POOL_CONTRACT_ID" \
  --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK" \
  -- \
  get_pool_info

printf '==> Adding liquidity\n'
LP_MINTED="$(stellar contract invoke \
  --id "$POOL_CONTRACT_ID" \
  --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK" \
  -- \
  add_liquidity \
  --provider "$CALLER_ADDRESS" \
  --amount_a 100000 \
  --amount_b 100000 \
  --amount_a_min 99000 \
  --amount_b_min 99000 \
  --deadline "$LEDGER_DEADLINE")"
[[ "$LP_MINTED" =~ ^[0-9]+$ ]] || fail "Could not parse minted LP shares returned by stellar-cli."

printf '==> Swapping token A for token B\n'
stellar contract invoke \
  --id "$POOL_CONTRACT_ID" \
  --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK" \
  -- \
  swap_exact_tokens_for_tokens \
  --trader "$CALLER_ADDRESS" \
  --token_in "$TOKEN_A_ADDRESS" \
  --amount_in 1000 \
  --amount_out_min 1 \
  --deadline "$LEDGER_DEADLINE"

printf '==> Removing demo liquidity\n'
stellar contract invoke \
  --id "$POOL_CONTRACT_ID" \
  --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK" \
  -- \
  remove_liquidity \
  --provider "$CALLER_ADDRESS" \
  --lp_token_amount "$LP_MINTED" \
  --amount_a_min 1 \
  --amount_b_min 1 \
  --deadline "$LEDGER_DEADLINE"

mv "$started_file" "$done_file"
trap - ERR
printf 'Demo completed; repeat runs will not submit duplicate transactions.\n'
