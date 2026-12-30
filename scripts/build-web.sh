#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(wasm-bindgen --version 2>/dev/null || true)" != 'wasm-bindgen 0.2.108' ]]; then
  echo 'Expected wasm-bindgen 0.2.108. Install with cargo install wasm-bindgen-cli --version 0.2.108 --locked' >&2
  exit 1
fi
cargo build --locked --release -p xd-lab --lib --target wasm32-unknown-unknown
wasm-bindgen "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/xd_lab.wasm" --target web --out-dir web/pkg --no-typescript
