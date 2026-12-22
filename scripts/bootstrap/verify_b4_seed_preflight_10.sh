#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "${BASH_SOURCE[0]%/*}/../.." && pwd)"
cd "$ROOT_DIR"
run_zepa() {
  if [[ -x "$ROOT_DIR/bin/zepa.exe" ]]; then
    "$ROOT_DIR/bin/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/native/target/release/zepa.exe" ]]; then
    "$ROOT_DIR/native/target/release/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/native/target/debug/zepa.exe" ]]; then
    "$ROOT_DIR/native/target/debug/zepa.exe" "$@"
  elif [[ -x "$ROOT_DIR/bin/zepa" ]]; then
    "$ROOT_DIR/bin/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/release/zepa" ]]; then
    "$ROOT_DIR/native/target/release/zepa" "$@"
  elif [[ -x "$ROOT_DIR/native/target/debug/zepa" ]]; then
    "$ROOT_DIR/native/target/debug/zepa" "$@"
  else
    cargo run --quiet --release --locked --manifest-path native/Cargo.toml -- "$@"
  fi
}
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env" || true
runner=$(mktemp "$ROOT_DIR/.zepa-seed-preflight.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b3/package.zp"
import "bootstrap/b3/seed.zp"
let seed = platform_seed("0.0.1", "linux-x86_64", "B3")
let manifest_value = manifest("seed", "0.0.1", "main.zp", [])
let lock = lockfile(manifest_value, [])
let artifact = seed_artifact(seed, lock, 1)
let acceptance = seed_acceptance(seed, "B3", "linux-x86_64")
say seed["version"]
say seed["target"]
say seed["compiler_stage"]
say seed["schema_version"]
say artifact["lock_schema"]
say artifact["typed_ir_schema"]
say acceptance["accepted"]
say acceptance["stage"]
say acceptance["target"]
say seed_is_reproducible(seed, platform_seed("0.0.1", "linux-x86_64", "B3"))
EOF
cat > "$expected" <<'EOF'
0.0.1
linux-x86_64
B3
1
1
1
true
B3
linux-x86_64
true
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$out"
cmp "$out" "$expected"
printf 'B4 seed preflight gate passed: 10 deterministic seed cases\n'
