#!/usr/bin/env bash
set -euo pipefail

# Example end-to-end interaction script against a deployed Testnet AMMPool contract.

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

if [[ -f ".env" ]]; then
  set -a
  # shellcheck disable=SC1091
  source ".env"
  set +a
fi

STELLAR_NETWORK="${STELLAR_NETWORK:-testnet}"
STELLAR_ACCOUNT="${STELLAR_ACCOUNT:-deployer}"
POOL_CONTRACT_ID="${POOL_CONTRACT_ID:?Set POOL_CONTRACT_ID in .env or environment}"
TOKEN_A_ADDRESS="${TOKEN_A_ADDRESS:?Set TOKEN_A_ADDRESS in .env or environment}"
CALLER_ADDRESS="${CALLER_ADDRESS:-$(stellar keys address "$STELLAR_ACCOUNT")}"

if [[ "$POOL_CONTRACT_ID" == TODO_* ]]; then
  echo "Error: POOL_CONTRACT_ID is still a TODO placeholder." >&2
  exit 1
fi

echo "==> Querying current pool info..."
stellar contract invoke \
  --id "$POOL_CONTRACT_ID" \
  --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK" \
  -- \
  get_pool_info

echo "==> Adding initial liquidity (100000 token A, 100000 token B)..."
LP_MINTED="$(stellar contract invoke \
  --id "$POOL_CONTRACT_ID" \
  --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK" \
  -- \
  add_liquidity \
  --provider "$CALLER_ADDRESS" \
  --amount_a 100000 \
  --amount_b 100000)"
echo "Minted LP shares: $LP_MINTED"

echo "==> Executing swap (1000 token A -> token B, min out 1)..."
AMOUNT_OUT="$(stellar contract invoke \
  --id "$POOL_CONTRACT_ID" \
  --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK" \
  -- \
  swap_exact_tokens_for_tokens \
  --trader "$CALLER_ADDRESS" \
  --token_in "$TOKEN_A_ADDRESS" \
  --amount_in 1000 \
  --amount_out_min 1)"
echo "Received token B: $AMOUNT_OUT"

echo "==> Querying updated pool info..."
stellar contract invoke \
  --id "$POOL_CONTRACT_ID" \
  --source "$STELLAR_ACCOUNT" \
  --network "$STELLAR_NETWORK" \
  -- \
  get_pool_info
