#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cargo build --release --locked --manifest-path "$ROOT/native/Cargo.toml"
mkdir -p "$ROOT/bin"
cp "$ROOT/native/target/release/zepa" "$ROOT/bin/zepa"
chmod 0755 "$ROOT/bin/zepa"
echo "Built standalone binary: $ROOT/bin/zepa"
echo "Run: $ROOT/bin/zepa <file.zp>"
