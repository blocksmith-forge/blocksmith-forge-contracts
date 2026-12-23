#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: ./scripts/demo-testnet.sh [--help | -h]

Purpose:
  Deploy, initialize, and run the end-to-end Testnet demo against the amm_pool
  contract by invoking deploy-testnet.sh and interact-testnet.sh.

Required Environment Variables:
  TOKEN_A_ADDRESS     Contract address of token_a
  TOKEN_B_ADDRESS     Contract address of token_b
  ADMIN_ADDRESS       Pool administrator address
  LEDGER_DEADLINE     Near-term ledger sequence number deadline

Optional Environment Variables (with defaults):
  STELLAR_NETWORK     Target Stellar network name (default: testnet; allowed without override: testnet, futurenet, local)
  ALLOW_NON_TESTNET   Set to "true" to allow networks other than testnet, futurenet, or local (default: false; see SECURITY.md)
  STELLAR_ACCOUNT     Stellar CLI identity / source account alias (default: deployer)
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

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

# shellcheck source=scripts/lib.sh
source "$ROOT_DIR/scripts/lib.sh"

STELLAR_NETWORK="${STELLAR_NETWORK:-testnet}"
require_safe_network "$STELLAR_NETWORK"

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
