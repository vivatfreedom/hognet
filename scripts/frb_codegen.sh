#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../apps/mobile"

codegen="${FRB_CODEGEN:-flutter_rust_bridge_codegen}"
if ! command -v "$codegen" >/dev/null 2>&1; then
  local_codegen="../../target/frb-tools/bin/flutter_rust_bridge_codegen"
  if [ -x "$local_codegen" ]; then
    codegen="$local_codegen"
  fi
fi

"$codegen" generate
cargo fmt --manifest-path rust/Cargo.toml
dart format lib/src/rust
