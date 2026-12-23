#!/usr/bin/env bash
# Shared, side-effect-light helpers for repository scripts.
# shellcheck shell=bash

# shellcheck disable=SC2034 # Exported to every script that sources this library.
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

fail() {
  printf 'Error: %s\n' "$1" >&2
  exit 1
}

require_safe_network() {
  local network="${1:-}"
  [[ -n "$network" ]] || fail "STELLAR_NETWORK must not be empty."
  case "$network" in
    testnet|futurenet|local) ;;
    *)
      [[ "${ALLOW_NON_TESTNET:-false}" == "true" ]] ||
        fail "Refusing network '$network'. Set ALLOW_NON_TESTNET=true only when you explicitly intend to use it."
      ;;
  esac
}

require_stellar_cli() {
  command -v stellar >/dev/null 2>&1 ||
    fail "'stellar' CLI not found. Install Stellar CLI before continuing."
}

pool_storage_key() {
  local input="${1:-}:${2:-}"
  if command -v sha256sum >/dev/null 2>&1; then
    printf '%s' "$input" | sha256sum | awk '{print substr($1,1,16)}'
  elif command -v shasum >/dev/null 2>&1; then
    printf '%s' "$input" | shasum -a 256 | awk '{print substr($1,1,16)}'
  else
    fail "sha256sum or shasum is required to derive a state-file key."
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

touch_marker_file() {
  local marker="${1:?Marker path required}"
  mkdir -p "$(dirname "$marker")"
  : > "$marker"
}

reject_todo_placeholders() {
  local message="${1:-Replace placeholder values before continuing.}"
  shift || true
  local value
  for value in "$@"; do
    case "$value" in
      ""|TODO|TODO_*|CHANGEME*|C...|G...)
        fail "$message"
        ;;
    esac
  done
}

json_escape() {
  local value="${1-}"
  value="${value//\\/\\\\}"
  value="${value//\"/\\\"}"
  value="${value//$'\n'/\\n}"
  value="${value//$'\r'/\\r}"
  value="${value//$'\t'/\\t}"
  printf '%s' "$value"
}
