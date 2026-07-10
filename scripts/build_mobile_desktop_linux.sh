#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

cargo build --release --manifest-path apps/mobile/rust/Cargo.toml
(
  cd apps/mobile
  flutter build linux
)
