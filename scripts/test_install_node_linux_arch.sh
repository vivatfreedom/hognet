#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

source scripts/install_node_linux.sh

assert_asset() {
  local system="$1"
  local machine="$2"
  local expected="$3"

  local actual
  actual="$(asset_name_for_platform "$system" "$machine")"
  if [[ "$actual" != "$expected" ]]; then
    printf 'expected %s:%s -> %s, got %s\n' "$system" "$machine" "$expected" "$actual" >&2
    exit 1
  fi
}

assert_unsupported() {
  local system="$1"
  local machine="$2"

  if asset_name_for_platform "$system" "$machine" >/tmp/hognet-install-asset.out 2>/tmp/hognet-install-asset.err; then
    printf 'expected %s:%s to be unsupported\n' "$system" "$machine" >&2
    cat /tmp/hognet-install-asset.out >&2
    exit 1
  fi
}

assert_asset Linux x86_64 hognet-relay-x86_64-unknown-linux-musl.tar.gz
assert_asset Linux amd64 hognet-relay-x86_64-unknown-linux-musl.tar.gz
assert_asset Linux aarch64 hognet-relay-aarch64-unknown-linux-musl.tar.gz
assert_asset Linux arm64 hognet-relay-aarch64-unknown-linux-musl.tar.gz
assert_unsupported Linux armv7l
assert_unsupported Darwin arm64

printf 'install_node_linux architecture mapping ok\n'
