#!/usr/bin/env bash

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

fail() {
  printf 'Error: %s\n' "$1" >&2
  exit 1
}

require_stellar_cli() {
  command -v stellar >/dev/null 2>&1 || fail "'stellar' CLI not found; install stellar-cli first."
}

require_safe_network() {
  local network="${1:-}"
  case "$network" in
    testnet|futurenet|local) ;;
    *)
      if [[ "${ALLOW_NON_TESTNET:-false}" != true ]]; then
        fail "Network '$network' is blocked. Use testnet, futurenet, or local; see SECURITY.md (ALLOW_NON_TESTNET=true overrides this guard)."
      fi
      [[ "$network" =~ ^[A-Za-z0-9._-]+$ ]] || fail "Invalid network name: $network"
      ;;
  esac
}

pool_storage_key() {
  local value="$1:$2"
  if command -v sha256sum >/dev/null 2>&1; then
    printf '%s' "$value" | sha256sum | cut -c1-16
  elif command -v shasum >/dev/null 2>&1; then
    printf '%s' "$value" | shasum -a 256 | cut -c1-16
  else
    fail "sha256sum or shasum is required to create a safe state-file key."
  fi
}

sha256_file() {
  local path="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$path" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$path" | awk '{print $1}'
  else
    fail "sha256sum or shasum is required to hash $path."
  fi
}

touch_marker_file() {
  mkdir -p "$(dirname "$1")"
  : > "$1"
}

reject_todo_placeholders() {
  local message="$1"
  shift
  local value upper
  for value in "$@"; do
    upper="$(printf '%s' "$value" | tr '[:lower:]' '[:upper:]')"
    case "$upper" in
      ''|TODO*|CHANGEME*|*PLACEHOLDER*|"C..."|"G...") fail "$message" ;;
    esac
  done
}
