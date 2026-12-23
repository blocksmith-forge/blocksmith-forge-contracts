#!/usr/bin/env bash
# Shared, side-effect-light helpers for repository scripts.
# shellcheck shell=bash
# shellcheck disable=SC2034 # Exported to every script that sources this library.
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

fail() { printf 'Error: %s\n' "$1" >&2; exit 1; }

require_stellar_cli() {
  command -v stellar >/dev/null 2>&1 || fail "'stellar' CLI not found; install stellar-cli first."
}

require_safe_network() {
  local network="${1:-}"
  [[ -n "$network" ]] || fail "STELLAR_NETWORK must not be empty."
  case "$network" in
    testnet|futurenet|local) ;;
    *)
      [[ "${ALLOW_NON_TESTNET:-false}" == true ]] ||
        fail "Network '$network' is blocked. Set ALLOW_NON_TESTNET=true only after review."
      [[ "$network" =~ ^[A-Za-z0-9._-]+$ ]] || fail "Invalid network name: $network"
      ;;
  esac
}

pool_storage_key() {
  local value="${1:-}:${2:-}"
  if command -v sha256sum >/dev/null 2>&1; then
    printf '%s' "$value" | sha256sum | cut -c1-16
  elif command -v shasum >/dev/null 2>&1; then
    printf '%s' "$value" | shasum -a 256 | cut -c1-16
  else
    fail "sha256sum or shasum is required to create a safe state-file key."
  fi
}

sha256_file() {
  local file="${1:?File path required}"
  [[ -f "$file" ]] || fail "Cannot hash missing file: $file"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{print $1}'
  else
    fail "sha256sum or shasum is required to hash artifacts."
  fi
}

touch_marker_file() { mkdir -p "$(dirname "${1:?Marker path required}")"; : > "$1"; }

reject_todo_placeholders() {
  local message="${1:-Replace placeholder values before continuing.}" value upper
  shift || true
  for value in "$@"; do
    upper="$(printf '%s' "$value" | tr '[:lower:]' '[:upper:]')"
    case "$upper" in ''|TODO*|CHANGEME*|*PLACEHOLDER*|"C..."|"G...") fail "$message" ;; esac
  done
}

json_escape() {
  local value="${1-}"
  value="${value//\\/\\\\}"; value="${value//\"/\\\"}"
  value="${value//$'\n'/\\n}"; value="${value//$'\r'/\\r}"; value="${value//$'\t'/\\t}"
  printf '%s' "$value"
}
