#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

: "${TOKEN_A_ADDRESS:?Export TOKEN_A_ADDRESS.}"
: "${TOKEN_B_ADDRESS:?Export TOKEN_B_ADDRESS.}"
: "${ADMIN_ADDRESS:?Export ADMIN_ADDRESS.}"
: "${LEDGER_DEADLINE:?Export a near-term LEDGER_DEADLINE.}"

deploy_output="$(./scripts/deploy-testnet.sh)"
printf '%s\n' "$deploy_output"
POOL_CONTRACT_ID="$(sed -n 's/^Pool contract ID: //p' <<< "$deploy_output" | tail -n 1)"
[[ -n "$POOL_CONTRACT_ID" ]] || {
  printf 'Error: deployment script did not report a pool contract ID.\n' >&2
  exit 1
}

POOL_CONTRACT_ID="$POOL_CONTRACT_ID" INITIALIZE_POOL=true \
  ./scripts/deploy-testnet.sh
POOL_CONTRACT_ID="$POOL_CONTRACT_ID" ./scripts/interact-testnet.sh
