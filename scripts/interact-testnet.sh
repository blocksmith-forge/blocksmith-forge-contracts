#!/usr/bin/env bash
set -euo pipefail

if [[ "${1:-}" == "--help" || "${1:-}" == "-h" ]]; then
  cat <<'EOF'
Usage: ./scripts/interact-testnet.sh

Runs add-liquidity, token A to token B swap, and remove-liquidity on the
configured pool. Requires a funded Stellar CLI identity, pool/token addresses,
and a near-term LEDGER_DEADLINE. See SECURITY.md for network restrictions.

Environment: STELLAR_NETWORK, STELLAR_ACCOUNT, POOL_CONTRACT_ID,
TOKEN_A_ADDRESS, TOKEN_B_ADDRESS, CALLER_ADDRESS, LEDGER_DEADLINE.
ALLOW_NON_TESTNET=true permits a non-standard network after review.
EOF
  exit 0
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib.sh
source "$SCRIPT_DIR/lib.sh"
cd "$ROOT_DIR"

STELLAR_NETWORK="${STELLAR_NETWORK:-testnet}"
require_safe_network "$STELLAR_NETWORK"

STELLAR_ACCOUNT="${STELLAR_ACCOUNT:-deployer}"
POOL_CONTRACT_ID="${POOL_CONTRACT_ID:?Export POOL_CONTRACT_ID.}"
TOKEN_A_ADDRESS="${TOKEN_A_ADDRESS:?Export TOKEN_A_ADDRESS.}"
TOKEN_B_ADDRESS="${TOKEN_B_ADDRESS:?Export TOKEN_B_ADDRESS.}"
LEDGER_DEADLINE="${LEDGER_DEADLINE:?Export a near-term LEDGER_DEADLINE.}"

require_stellar_cli
CALLER_ADDRESS="${CALLER_ADDRESS:-$(stellar keys address "$STELLAR_ACCOUNT")}"
reject_todo_placeholders "Replace TODO placeholders before running the demo." "$POOL_CONTRACT_ID" "$TOKEN_A_ADDRESS" "$TOKEN_B_ADDRESS" "$CALLER_ADDRESS"
[[ "$POOL_CONTRACT_ID" =~ ^C[A-Z2-7]{55}$ ]] || fail "POOL_CONTRACT_ID must be a valid C... contract address."
[[ "$TOKEN_A_ADDRESS" =~ ^C[A-Z2-7]{55}$ ]] || fail "TOKEN_A_ADDRESS must be a valid C... contract address."
[[ "$TOKEN_B_ADDRESS" =~ ^C[A-Z2-7]{55}$ ]] || fail "TOKEN_B_ADDRESS must be a valid C... contract address."
[[ "$LEDGER_DEADLINE" =~ ^[0-9]+$ ]] || fail "LEDGER_DEADLINE must be a ledger sequence number."

pool_key="$(pool_storage_key "$STELLAR_NETWORK" "$POOL_CONTRACT_ID")"
mkdir -p target
done_file="target/testnet-interact-${pool_key}.done"
started_file="target/testnet-interact-${pool_key}.started"
[[ ! -f "$done_file" ]] || { printf 'Demo already completed for this pool; skipping.\n'; exit 0; }
[[ ! -f "$started_file" ]] || fail "A prior demo attempt stopped partway through. Inspect the ledger and remove $started_file only when safe to retry."
touch_marker_file "$started_file"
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
LP_MINTED_CLEAN="$(printf '%s' "$LP_MINTED" | tr -d '"' | tr -d '[:space:]')"
if [[ ! "$LP_MINTED_CLEAN" =~ ^[0-9]+$ ]]; then
  LP_MINTED_MATCHES="$(printf '%s\n' "$LP_MINTED" | grep -oE '[0-9]+' || true)"
  LP_MINTED_COUNT="$(printf '%s\n' "$LP_MINTED_MATCHES" | sed '/^$/d' | wc -l | tr -d '[:space:]')"
  if [[ "$LP_MINTED_COUNT" -eq 1 ]]; then
    LP_MINTED_CLEAN="$(printf '%s\n' "$LP_MINTED_MATCHES" | sed '/^$/d' | head -n 1)"
  fi
fi
if [[ ! "$LP_MINTED_CLEAN" =~ ^[0-9]+$ ]]; then
  fail "Could not parse minted LP shares returned by stellar-cli (raw: '${LP_MINTED}'). Liquidity may already have been added on-chain; inspect pool state with: stellar contract invoke --id '${POOL_CONTRACT_ID}' --source '${STELLAR_ACCOUNT}' --network '${STELLAR_NETWORK}' --send=no -- get_pool_info. The .started marker at '${started_file}' blocks duplicate retries; verify the ledger before removing it."
fi
LP_MINTED="$LP_MINTED_CLEAN"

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
