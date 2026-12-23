#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=scripts/lib.sh
source "$ROOT_DIR/scripts/lib.sh"

pass=0
assert_fails_with_security() {
  local label="$1"
  shift
  local out
  if out="$("$@" 2>&1)"; then
    printf 'FAIL [%s]: expected failure, got success\n' "$label" >&2
    exit 1
  fi
  if [[ "$out" != *"SECURITY.md"* ]]; then
    printf 'FAIL [%s]: expected SECURITY.md in output, got: %s\n' "$label" "$out" >&2
    exit 1
  fi
  pass=$((pass + 1))
}

assert_succeeds() {
  local label="$1"
  shift
  if ! "$@" >/dev/null 2>&1; then
    printf 'FAIL [%s]: expected success, got failure\n' "$label" >&2
    exit 1
  fi
  pass=$((pass + 1))
}

# 1. Helper unit checks
assert_succeeds "testnet allowed" require_safe_network testnet
assert_succeeds "futurenet allowed" require_safe_network futurenet
assert_succeeds "local allowed" require_safe_network local
assert_fails_with_security "mainnet refused" env -u ALLOW_NON_TESTNET bash -c "source '$ROOT_DIR/scripts/lib.sh' && require_safe_network mainnet"
assert_fails_with_security "public refused" env ALLOW_NON_TESTNET=false bash -c "source '$ROOT_DIR/scripts/lib.sh' && require_safe_network public"
assert_fails_with_security "typo refused" env -u ALLOW_NON_TESTNET bash -c "source '$ROOT_DIR/scripts/lib.sh' && require_safe_network testnett"
assert_succeeds "mainnet allowed with override" env ALLOW_NON_TESTNET=true bash -c "source '$ROOT_DIR/scripts/lib.sh' && require_safe_network mainnet"

# 2. Script-level checks: mainnet fails BEFORE any stellar CLI call
MOCK_DIR="$(mktemp -d)"
trap 'rm -rf "$MOCK_DIR"' EXIT
cat > "$MOCK_DIR/stellar" <<'EOF'
#!/usr/bin/env bash
echo "MOCK_STELLAR_CALLED" >&2
exit 99
EOF
chmod +x "$MOCK_DIR/stellar"

for script in deploy-testnet.sh interact-testnet.sh demo-testnet.sh; do
  # --help documents ALLOW_NON_TESTNET
  help_out="$(bash "$ROOT_DIR/scripts/$script" --help)"
  if [[ "$help_out" != *"ALLOW_NON_TESTNET"* ]]; then
    printf 'FAIL [%s --help]: missing ALLOW_NON_TESTNET\n' "$script" >&2
    exit 1
  fi
  pass=$((pass + 1))

  # mainnet fails before touching stellar CLI
  out="$(env -u ALLOW_NON_TESTNET PATH="$MOCK_DIR:$PATH" STELLAR_NETWORK=mainnet bash "$ROOT_DIR/scripts/$script" 2>&1 || true)"
  if [[ "$out" == *"MOCK_STELLAR_CALLED"* ]]; then
    printf 'FAIL [%s mainnet]: invoked stellar CLI before network guard!\n' "$script" >&2
    exit 1
  fi
  if [[ "$out" != *"SECURITY.md"* ]]; then
    printf 'FAIL [%s mainnet]: expected SECURITY.md message, got: %s\n' "$script" "$out" >&2
    exit 1
  fi
  pass=$((pass + 1))
done

printf 'All %d network guard checks passed!\n' "$pass"
