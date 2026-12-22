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
runner=$(mktemp "$ROOT_DIR/.zepa-artifact-rebuild.XXXXXX.zp")
runner_rel=$(basename "$runner")
out=$(mktemp)
expected=$(mktemp)
trap 'rm -f "$runner" "$out" "$expected"' EXIT
cat > "$runner" <<'EOF'
import "bootstrap/b4/rebuild.zp"
let plan = rebuild_plan("platform-seed-0", [])
let first = rebuild_compiler_artifact(plan, "typed_ir", "bytecode", "ZEPA-ARTIFACT-v1", "digest-1")
let second = rebuild_compiler_artifact(plan, "typed_ir", "bytecode", "ZEPA-ARTIFACT-v1", "digest-1")
let changed = rebuild_compiler_artifact(plan, "typed_ir", "bytecode", "ZEPA-ARTIFACT-v2", "digest-2")
let equal = rebuild_two_pass(first, second)
let unequal = rebuild_two_pass(first, changed)
say equal["status"]
say equal["byte_equal"]
say len(equal["first_bytes"])
say equal["first_bytes"] == equal["second_bytes"]
say unequal["status"]
say unequal["byte_equal"]
say unequal["first_bytes"] == unequal["second_bytes"]
EOF
cat > "$expected" <<'EOF'
reproducible
true
127
true
mismatch
false
false
EOF
ZEPA_BIN="${ZEPA_BIN_OVERRIDE:-${ZAP_BIN_OVERRIDE:-${ZEPA_BIN:-${ZAP_BIN:-native/target/release/zepa}}}}"
if [ -x "$ZEPA_BIN" ]; then
  "$ZEPA_BIN" "$runner_rel"
else
  run_zepa "$runner_rel"
fi > "$out"
cmp "$out" "$expected"
printf 'B4 compiler-artifact rebuild gate passed: 8 two-pass byte-equality and mismatch cases\n'
