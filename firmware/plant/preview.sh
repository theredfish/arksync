#!/usr/bin/env bash
# Build an offline page. Embedding the module also works with file:// URLs.
set -euo pipefail
cd "$(dirname "$0")/../.."
cargo build --locked --release -p arksync-plant --example plant-preview --target wasm32-unknown-unknown
target="${CARGO_TARGET_DIR:-target}"
wasm="$target/wasm32-unknown-unknown/release/examples/plant_preview.wasm"
{
  sed '/<!-- WASM -->/,$d' firmware/plant/preview.html
  printf 'const bytes = Uint8Array.from(atob("'
  base64 < "$wasm" | tr -d '\r\n'
  printf '"), c => c.charCodeAt(0));\n'
  sed '1,/<!-- WASM -->/d' firmware/plant/preview.html
} > "$target/plant-preview.html"
echo "Open $target/plant-preview.html"
